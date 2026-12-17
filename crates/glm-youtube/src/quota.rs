//! Compteur local de quota YouTube et calcul des coûts officiels.
//!
//! Chaque appel réserve ses unités avant la requête HTTP. Les buckets séparés
//! `search.list` et `videos.insert` limitent aussi le nombre d'appels
//! quotidiens. La journée de quota est calculée en heure Pacifique
//! (`America/Los_Angeles`), avec réinitialisation à minuit PT.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Datelike, Duration as ChronoDuration, NaiveDate, Utc, Weekday};

use crate::error::YoutubeError;

/// Limite quotidienne par défaut (unités de quota Google).
pub const DEFAULT_DAILY_UNITS: u64 = 10_000;
/// Bucket par défaut de `search.list` (appels/jour).
pub const DEFAULT_SEARCH_DAILY_CALLS: u64 = 100;
/// Bucket par défaut de `videos.insert` (appels/jour).
pub const DEFAULT_INSERT_DAILY_CALLS: u64 = 100;
/// Seuil d'avertissement (80 % de la limite).
pub const WARNING_RATIO: f64 = 0.8;

/// Bucket d'appels séparé du quota principal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaBucket {
    SearchCalls,
    InsertCalls,
}

impl QuotaBucket {
    pub fn label(self) -> &'static str {
        match self {
            Self::SearchCalls => "search.list (appels)",
            Self::InsertCalls => "videos.insert (appels)",
        }
    }
}

/// Coût et bucket d'une méthode YouTube.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaSpec {
    pub units: u64,
    pub bucket: Option<QuotaBucket>,
}

/// Coût officiel par méthode (source : determine_quota_cost).
pub fn quota_spec(method: &str) -> Option<QuotaSpec> {
    let spec = match method {
        "videos.insert" => QuotaSpec {
            units: 1600,
            bucket: Some(QuotaBucket::InsertCalls),
        },
        "search.list" => QuotaSpec {
            units: 100,
            bucket: Some(QuotaBucket::SearchCalls),
        },
        "videos.update" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "thumbnails.set" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "playlists.insert" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "playlistItems.insert" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "playlistItems.delete" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "comments.insert" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "comments.update" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "comments.delete" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "comments.setModerationStatus" => QuotaSpec {
            units: 50,
            bucket: None,
        },
        "commentThreads.list" => QuotaSpec {
            units: 1,
            bucket: None,
        },
        "videos.list" => QuotaSpec {
            units: 1,
            bucket: None,
        },
        "channels.list" => QuotaSpec {
            units: 1,
            bucket: None,
        },
        "playlists.list" => QuotaSpec {
            units: 1,
            bucket: None,
        },
        "playlistItems.list" => QuotaSpec {
            units: 1,
            bucket: None,
        },
        "captions.insert" => QuotaSpec {
            units: 400,
            bucket: None,
        },
        "captions.download" => QuotaSpec {
            units: 200,
            bucket: None,
        },
        "captions.list" => QuotaSpec {
            units: 1,
            bucket: None,
        },
        "reports.query" => QuotaSpec {
            units: 1,
            bucket: None,
        },
        _ => return None,
    };
    Some(spec)
}

/// Limites configurables sans UI (settings `youtube.quota.*` ou variables
/// d'environnement).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaLimits {
    pub daily_units: u64,
    pub search_daily_calls: u64,
    pub insert_daily_calls: u64,
}

impl Default for QuotaLimits {
    fn default() -> Self {
        Self {
            daily_units: DEFAULT_DAILY_UNITS,
            search_daily_calls: DEFAULT_SEARCH_DAILY_CALLS,
            insert_daily_calls: DEFAULT_INSERT_DAILY_CALLS,
        }
    }
}

impl QuotaLimits {
    pub fn bucket_limit(&self, bucket: QuotaBucket) -> u64 {
        match bucket {
            QuotaBucket::SearchCalls => self.search_daily_calls,
            QuotaBucket::InsertCalls => self.insert_daily_calls,
        }
    }

    /// Lit les surcharges depuis la table `settings` (clés `youtube.quota.*`).
    pub fn load_from_db(db: &glm_memory::Db) -> Self {
        let setting = |key: &str| {
            db.get_setting(key)
                .ok()
                .flatten()
                .and_then(|value| value.trim().parse::<u64>().ok())
                .filter(|value| *value > 0)
        };
        Self {
            daily_units: setting("youtube.quota.dailyUnits").unwrap_or(DEFAULT_DAILY_UNITS),
            search_daily_calls: setting("youtube.quota.searchDailyCalls")
                .unwrap_or(DEFAULT_SEARCH_DAILY_CALLS),
            insert_daily_calls: setting("youtube.quota.insertDailyCalls")
                .unwrap_or(DEFAULT_INSERT_DAILY_CALLS),
        }
    }
}

/// Stockage des compteurs de quota (mémoire pour tests, SQLite en production).
pub trait QuotaStorage: Send + Sync {
    /// (appels, unités) pour une date et une méthode.
    fn method_usage(&self, date: &str, method: &str) -> Result<(u64, u64), YoutubeError>;
    /// Total des unités consommées pour une date.
    fn total_units(&self, date: &str) -> Result<u64, YoutubeError>;
    /// Ajoute des appels et des unités (upsert atomique).
    fn add_usage(
        &self,
        date: &str,
        method: &str,
        calls: u64,
        units: u64,
    ) -> Result<(), YoutubeError>;
}

/// Compteur en mémoire pour les tests et les aperçus hors base.
#[derive(Debug, Default)]
pub struct MemoryQuotaStore {
    usage: Mutex<HashMap<(String, String), (u64, u64)>>,
}

impl MemoryQuotaStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl QuotaStorage for MemoryQuotaStore {
    fn method_usage(&self, date: &str, method: &str) -> Result<(u64, u64), YoutubeError> {
        let guard = self
            .usage
            .lock()
            .map_err(|error| YoutubeError::InvalidInput(error.to_string()))?;
        Ok(guard
            .get(&(date.to_string(), method.to_string()))
            .copied()
            .unwrap_or((0, 0)))
    }

    fn total_units(&self, date: &str) -> Result<u64, YoutubeError> {
        let guard = self
            .usage
            .lock()
            .map_err(|error| YoutubeError::InvalidInput(error.to_string()))?;
        Ok(guard
            .iter()
            .filter(|((entry_date, _), _)| entry_date == date)
            .map(|(_, (_, units))| *units)
            .sum())
    }

    fn add_usage(
        &self,
        date: &str,
        method: &str,
        calls: u64,
        units: u64,
    ) -> Result<(), YoutubeError> {
        let mut guard = self
            .usage
            .lock()
            .map_err(|error| YoutubeError::InvalidInput(error.to_string()))?;
        let entry = guard
            .entry((date.to_string(), method.to_string()))
            .or_insert((0, 0));
        entry.0 = entry.0.saturating_add(calls);
        entry.1 = entry.1.saturating_add(units);
        Ok(())
    }
}

/// Stockage SQLite des compteurs de quota (table `youtube_quota_usage`).
pub struct DbQuotaStore {
    db: Arc<glm_memory::Db>,
}

impl DbQuotaStore {
    pub fn new(db: Arc<glm_memory::Db>) -> Self {
        Self { db }
    }
}

impl QuotaStorage for DbQuotaStore {
    fn method_usage(&self, date: &str, method: &str) -> Result<(u64, u64), YoutubeError> {
        self.db
            .youtube_quota_usage(date, method)
            .map_err(|error| YoutubeError::Secret(error.to_string()))
    }

    fn total_units(&self, date: &str) -> Result<u64, YoutubeError> {
        self.db
            .youtube_quota_total_units(date)
            .map_err(|error| YoutubeError::Secret(error.to_string()))
    }

    fn add_usage(
        &self,
        date: &str,
        method: &str,
        calls: u64,
        units: u64,
    ) -> Result<(), YoutubeError> {
        self.db
            .add_youtube_quota_usage(date, method, calls, units)
            .map_err(|error| YoutubeError::Secret(error.to_string()))
    }
}

/// Indique si la date UTC est en heure d'été Pacifique.
fn pacific_is_dst(utc: DateTime<Utc>) -> bool {
    let year = utc.year();
    let Some(march_first) = NaiveDate::from_ymd_opt(year, 3, 1) else {
        return false;
    };
    let Some(november_first) = NaiveDate::from_ymd_opt(year, 11, 1) else {
        return false;
    };
    let sunday_offset = |date: NaiveDate| match date.weekday() {
        Weekday::Sun => 0,
        Weekday::Mon => 6,
        Weekday::Tue => 5,
        Weekday::Wed => 4,
        Weekday::Thu => 3,
        Weekday::Fri => 2,
        Weekday::Sat => 1,
    };
    let second_sunday_march = 1 + sunday_offset(march_first) + 7;
    let first_sunday_november = 1 + sunday_offset(november_first);
    let start = NaiveDate::from_ymd_opt(year, 3, second_sunday_march)
        .and_then(|date| date.and_hms_opt(10, 0, 0));
    let end = NaiveDate::from_ymd_opt(year, 11, first_sunday_november)
        .and_then(|date| date.and_hms_opt(9, 0, 0));
    match (start, end) {
        (Some(start), Some(end)) => {
            let start = DateTime::<Utc>::from_naive_utc_and_offset(start, Utc);
            let end = DateTime::<Utc>::from_naive_utc_and_offset(end, Utc);
            utc >= start && utc < end
        }
        _ => false,
    }
}

/// Date de quota (`YYYY-MM-DD`) en heure Pacifique (minuit PT = reset).
pub fn pacific_quota_date(utc: DateTime<Utc>) -> String {
    let offset_hours = if pacific_is_dst(utc) { -7 } else { -8 };
    let local = utc + ChronoDuration::hours(offset_hours);
    format!(
        "{:04}-{:02}-{:02}",
        local.year(),
        local.month(),
        local.day()
    )
}

/// Date de quota courante.
pub fn current_quota_date() -> String {
    pacific_quota_date(Utc::now())
}

/// Date de réinitialisation affichée dans les avertissements : lendemain de
/// la journée PT en cours.
pub fn next_reset_date(current_date: &str) -> String {
    NaiveDate::parse_from_str(current_date, "%Y-%m-%d")
        .map(|date| {
            let next = date + ChronoDuration::days(1);
            format!("{:04}-{:02}-{:02}", next.year(), next.month(), next.day())
        })
        .unwrap_or_else(|_| current_date.to_string())
}

/// Compteur applicatif : réserve le quota, avertit à 80 % et refuse au-delà.
#[derive(Clone)]
pub struct QuotaTracker {
    store: Arc<dyn QuotaStorage>,
    limits: QuotaLimits,
}

impl QuotaTracker {
    pub fn new(store: Arc<dyn QuotaStorage>, limits: QuotaLimits) -> Self {
        Self { store, limits }
    }

    pub fn limits(&self) -> QuotaLimits {
        self.limits
    }

    pub fn store(&self) -> &Arc<dyn QuotaStorage> {
        &self.store
    }

    /// Réserve le coût d'une méthode pour la date PT courante.
    pub fn reserve(&self, method: &str) -> Result<Option<String>, YoutubeError> {
        self.reserve_at(method, &current_quota_date())
    }

    /// Variante déterministe utilisée par les tests et le serveur MCP.
    pub fn reserve_at(&self, method: &str, date: &str) -> Result<Option<String>, YoutubeError> {
        let spec = quota_spec(method).ok_or_else(|| {
            YoutubeError::InvalidInput(format!("méthode YouTube inconnue : {method}"))
        })?;
        let total_before = self.store.total_units(date)?;
        if total_before.saturating_add(spec.units) > self.limits.daily_units {
            return Err(YoutubeError::QuotaExceeded {
                scope: "quota quotidien (unités)",
                used: total_before.saturating_add(spec.units),
                limit: self.limits.daily_units,
                reset_date: next_reset_date(date),
            });
        }
        let mut bucket_calls = 0u64;
        if let Some(bucket) = spec.bucket {
            let limit = self.limits.bucket_limit(bucket);
            let (calls, _) = self.store.method_usage(date, method)?;
            if calls.saturating_add(1) > limit {
                return Err(YoutubeError::QuotaExceeded {
                    scope: match bucket {
                        QuotaBucket::SearchCalls => "search.list (appels)",
                        QuotaBucket::InsertCalls => "videos.insert (appels)",
                    },
                    used: calls.saturating_add(1),
                    limit,
                    reset_date: next_reset_date(date),
                });
            }
            bucket_calls = calls.saturating_add(1);
        }
        self.store.add_usage(date, method, 1, spec.units)?;
        let total_after = total_before.saturating_add(spec.units);
        let mut warnings = Vec::new();
        let threshold = (self.limits.daily_units as f64 * WARNING_RATIO).ceil() as u64;
        if total_after >= threshold {
            warnings.push(format!(
                "quota YouTube quotidien à {:.0} % : {total_after}/{} unités (reset le {} à minuit PT)",
                total_after as f64 * 100.0 / self.limits.daily_units.max(1) as f64,
                self.limits.daily_units,
                next_reset_date(date)
            ));
        }
        if let Some(bucket) = spec.bucket {
            let limit = self.limits.bucket_limit(bucket);
            let bucket_threshold = (limit as f64 * WARNING_RATIO).ceil() as u64;
            if bucket_calls >= bucket_threshold {
                warnings.push(format!(
                    "bucket {} à {:.0} % : {}/{} appels (reset le {} à minuit PT)",
                    bucket.label(),
                    bucket_calls as f64 * 100.0 / limit.max(1) as f64,
                    bucket_calls,
                    limit,
                    next_reset_date(date)
                ));
            }
        }
        if warnings.is_empty() {
            Ok(None)
        } else {
            Ok(Some(format!(
                "⚠ Avertissement quota YouTube — {}",
                warnings.join(" ; ")
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn costs_match_google_quota_table() {
        let expected = [
            ("videos.insert", 1600, Some(QuotaBucket::InsertCalls)),
            ("search.list", 100, Some(QuotaBucket::SearchCalls)),
            ("videos.update", 50, None),
            ("thumbnails.set", 50, None),
            ("playlists.insert", 50, None),
            ("playlistItems.insert", 50, None),
            ("comments.insert", 50, None),
            ("comments.update", 50, None),
            ("commentThreads.list", 1, None),
            ("videos.list", 1, None),
            ("channels.list", 1, None),
            ("captions.insert", 400, None),
            ("captions.download", 200, None),
        ];
        for (method, units, bucket) in expected {
            let spec = quota_spec(method).expect(method);
            assert_eq!(spec.units, units, "{method}");
            assert_eq!(spec.bucket, bucket, "{method}");
        }
    }

    #[test]
    fn quota_counter_is_exact_per_method_and_warns_then_refuses() {
        let store = Arc::new(MemoryQuotaStore::new());
        let limits = QuotaLimits {
            daily_units: 250,
            search_daily_calls: 2,
            insert_daily_calls: 1,
        };
        let tracker = QuotaTracker::new(store.clone(), limits);
        let date = "2026-12-17";
        assert!(tracker
            .reserve_at("channels.list", date)
            .expect("ok")
            .is_none());
        assert!(tracker
            .reserve_at("videos.list", date)
            .expect("ok")
            .is_none());
        assert_eq!(
            store.method_usage(date, "channels.list").expect("usage"),
            (1, 1)
        );
        assert_eq!(store.total_units(date).expect("total"), 2);

        let mut warned = false;
        for _ in 0..2 {
            if tracker
                .reserve_at("search.list", date)
                .expect("search")
                .is_some()
            {
                warned = true;
            }
        }
        assert!(warned, "avertissement à 80 % attendu");
        assert_eq!(
            store.method_usage(date, "search.list").expect("usage"),
            (2, 200)
        );
        assert_eq!(store.total_units(date).expect("total"), 202);
    }

    #[test]
    fn refuses_beyond_limits_and_buckets() {
        let store = Arc::new(MemoryQuotaStore::new());
        let tracker = QuotaTracker::new(
            store.clone(),
            QuotaLimits {
                daily_units: 5000,
                search_daily_calls: 1,
                insert_daily_calls: 10,
            },
        );
        let date = "2026-12-17";
        tracker.reserve_at("search.list", date).expect("premier");
        let error = tracker
            .reserve_at("search.list", date)
            .expect_err("bucket dépassé");
        assert!(matches!(
            error,
            YoutubeError::QuotaExceeded { scope, .. } if scope.contains("search.list")
        ));

        let tracker = QuotaTracker::new(
            store.clone(),
            QuotaLimits {
                daily_units: 80,
                search_daily_calls: 100,
                insert_daily_calls: 100,
            },
        );
        let next_date = "2026-12-18";
        tracker.reserve_at("videos.update", next_date).expect("50");
        let error = tracker
            .reserve_at("videos.update", next_date)
            .expect_err("quota journalier dépassé");
        assert!(matches!(
            error,
            YoutubeError::QuotaExceeded { scope, .. } if scope.contains("quotidien")
        ));
        // La recherche déjà consommée sur le premier tracker reste comptée.
        let (_, units) = store.method_usage(date, "search.list").expect("usage");
        assert_eq!(units, 100);
    }

    #[test]
    fn insert_calls_have_their_own_bucket() {
        let store = Arc::new(MemoryQuotaStore::new());
        let tracker = QuotaTracker::new(
            store.clone(),
            QuotaLimits {
                daily_units: 100_000,
                search_daily_calls: 100,
                insert_daily_calls: 1,
            },
        );
        let date = "2026-12-17";
        tracker
            .reserve_at("videos.insert", date)
            .expect("premier upload");
        let error = tracker
            .reserve_at("videos.insert", date)
            .expect_err("bucket upload");
        assert!(matches!(
            error,
            YoutubeError::QuotaExceeded { scope, .. } if scope.contains("videos.insert")
        ));
    }

    #[test]
    fn computes_pacific_quota_date_with_dst() {
        let winter = Utc
            .with_ymd_and_hms(2026, 12, 17, 6, 30, 0)
            .single()
            .expect("date");
        assert_eq!(pacific_quota_date(winter), "2026-12-16");
        let summer = Utc
            .with_ymd_and_hms(2026, 7, 1, 6, 30, 0)
            .single()
            .expect("date");
        assert_eq!(pacific_quota_date(summer), "2026-06-30");
        let evening = Utc
            .with_ymd_and_hms(2026, 12, 17, 20, 0, 0)
            .single()
            .expect("date");
        assert_eq!(pacific_quota_date(evening), "2026-12-17");
        assert_eq!(next_reset_date("2026-12-17"), "2026-12-18");
    }
}
