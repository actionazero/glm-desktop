//! Expressions cron 5 ou 6 champs, en heure locale.
//!
//! Champs : `minute heure jour-du-mois mois jour-de-semaine` (5 champs) ou
//! `seconde minute heure jour-du-mois mois jour-de-semaine` (6 champs).
//! Syntaxe prise en charge : `*`, `n`, `a-b`, `*/n`, `a-b/n`, `a/n` et listes
//! `a,b,c`. `?` est accepté comme `*` pour les champs jour-du-mois et
//! jour-de-semaine. Les noms de mois/jours (`MON`, `JAN`) ne sont pas pris en
//! charge : seules les valeurs numériques sont acceptées.
//!
//! La recherche de la prochaine occurrence parcourt les minutes en heure
//! locale, jusqu'à cinq ans. Les transitions DST sont ignorées (une heure
//! locale inexistante est sautée, une heure ambiguë choisit la première
//! occurrence). Ce compromis est documenté dans `docs/CHANGELOG.md`.

use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Timelike};

const MAX_SEARCH_MINUTES: u32 = 5 * 366 * 24 * 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronSchedule {
    seconds: Vec<u32>,
    minutes: Vec<u32>,
    hours: Vec<u32>,
    days: Vec<u32>,
    months: Vec<u32>,
    weekdays: Vec<u32>,
    dom_wildcard: bool,
    dow_wildcard: bool,
}

fn parse_value(raw: &str, min: u32, max: u32) -> Result<u32, String> {
    let value: u32 = raw
        .parse()
        .map_err(|_| format!("Valeur cron invalide : « {raw} »."))?;
    if !(min..=max).contains(&value) {
        return Err(format!(
            "Valeur cron hors bornes : {value} (attendu {min}–{max})."
        ));
    }
    Ok(value)
}

fn parse_field(raw: &str, min: u32, max: u32, name: &str) -> Result<(Vec<u32>, bool), String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err(format!("Champ cron vide : {name}."));
    }
    let wildcard = raw == "*" || raw == "?";
    if raw == "?" && !matches!(name, "jour-du-mois" | "jour-de-semaine") {
        return Err(format!("« ? » n'est autorisé que pour {name}."));
    }
    let mut values = Vec::new();
    for token in raw.split(',') {
        let token = token.trim();
        if token.is_empty() {
            return Err(format!("Liste cron invalide : « {raw} »."));
        }
        let (range, step) = match token.split_once('/') {
            Some((range, step)) => {
                let step = parse_value(step, 1, max.max(1))?;
                if step == 0 {
                    return Err("Pas cron nul.".into());
                }
                (range, step)
            }
            None => (token, 1),
        };
        if range == "*" || range == "?" {
            let mut value = min;
            while value <= max {
                values.push(value);
                value += step;
            }
            continue;
        }
        let (start, end) = match range.split_once('-') {
            Some((start, end)) => (parse_value(start, min, max)?, parse_value(end, min, max)?),
            None => {
                let value = parse_value(range, min, max)?;
                let end = if token.contains('/') { max } else { value };
                (value, end)
            }
        };
        if start > end {
            return Err(format!("Plage cron inversée : « {range} »."));
        }
        let mut value = start;
        while value <= end {
            values.push(value);
            value += step;
        }
    }
    values.sort_unstable();
    values.dedup();
    if name == "jour-de-semaine" {
        // 7 = dimanche, comme la plupart des implémentations cron.
        for value in &mut values {
            if *value == 7 {
                *value = 0;
            }
        }
        values.sort_unstable();
        values.dedup();
    }
    Ok((values, wildcard))
}

impl CronSchedule {
    pub fn parse(expression: &str) -> Result<Self, String> {
        let fields: Vec<&str> = expression.split_whitespace().collect();
        let (seconds, rest) = match fields.len() {
            5 => (vec![0], &fields[..]),
            6 => {
                let (seconds, _) = parse_field(fields[0], 0, 59, "seconde")?;
                (seconds, &fields[1..])
            }
            count => {
                return Err(format!(
                    "Expression cron invalide : {count} champ(s), attendu 5 ou 6."
                ))
            }
        };
        let (minutes, _) = parse_field(rest[0], 0, 59, "minute")?;
        let (hours, _) = parse_field(rest[1], 0, 23, "heure")?;
        let (days, dom_wildcard) = parse_field(rest[2], 1, 31, "jour-du-mois")?;
        let (months, _) = parse_field(rest[3], 1, 12, "mois")?;
        let (weekdays, dow_wildcard) = parse_field(rest[4], 0, 7, "jour-de-semaine")?;
        Ok(Self {
            seconds,
            minutes,
            hours,
            days,
            months,
            weekdays,
            dom_wildcard,
            dow_wildcard,
        })
    }

    fn matches_date(&self, date: chrono::NaiveDate) -> bool {
        if !self.months.contains(&date.month()) {
            return false;
        }
        let dom = self.days.contains(&date.day());
        let dow = self
            .weekdays
            .contains(&date.weekday().num_days_from_sunday());
        match (self.dom_wildcard, self.dow_wildcard) {
            (false, false) => dom || dow,
            (false, true) => dom,
            (true, false) => dow,
            (true, true) => true,
        }
    }

    /// Prochaine exécution strictement après `after`.
    pub fn next_after(&self, after: DateTime<Local>) -> Option<DateTime<Local>> {
        let mut candidate = after.with_second(0)?.with_nanosecond(0)?;
        let limit_year = after.year() + 6;
        for _ in 0..MAX_SEARCH_MINUTES {
            if candidate.year() > limit_year {
                break;
            }
            if self.matches_date(candidate.date_naive())
                && self.hours.contains(&candidate.hour())
                && self.minutes.contains(&candidate.minute())
            {
                for second in &self.seconds {
                    let Some(datetime) = Local
                        .with_ymd_and_hms(
                            candidate.year(),
                            candidate.month(),
                            candidate.day(),
                            candidate.hour(),
                            candidate.minute(),
                            *second,
                        )
                        .single()
                    else {
                        continue;
                    };
                    if datetime > after {
                        return Some(datetime);
                    }
                }
            }
            candidate += Duration::minutes(1);
        }
        None
    }

    /// Prochaines occurrences (utile aux tests et à l'aperçu).
    #[cfg(test)]
    pub fn next_runs(&self, after: DateTime<Local>, count: usize) -> Vec<DateTime<Local>> {
        let mut runs = Vec::new();
        let mut cursor = after;
        for _ in 0..count.min(50) {
            let Some(next) = self.next_after(cursor) else {
                break;
            };
            runs.push(next);
            cursor = next;
        }
        runs
    }
}

/// Formate une expression cron validée, ou renvoie une erreur lisible.
pub fn validate(expression: &str) -> Result<(), String> {
    CronSchedule::parse(expression).map(|_| ())
}

/// Calcule la prochaine occurrence en millisecondes Unix locales.
pub fn next_run_ms(expression: &str, after_ms: i64) -> Result<Option<i64>, String> {
    let schedule = CronSchedule::parse(expression)?;
    let after = Local
        .timestamp_millis_opt(after_ms)
        .single()
        .ok_or("Date de référence invalide.")?;
    Ok(schedule
        .next_after(after)
        .map(|value| value.timestamp_millis()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::LocalResult;

    fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> DateTime<Local> {
        match Local.with_ymd_and_hms(year, month, day, hour, minute, second) {
            LocalResult::Single(value) => value,
            other => other.earliest().expect("date locale"),
        }
    }

    #[test]
    fn accepts_five_and_six_fields() {
        assert!(CronSchedule::parse("*/15 * * * *").is_ok());
        assert!(CronSchedule::parse("0 */15 * * * *").is_ok());
        assert!(CronSchedule::parse("0,30 9-17 * * 1-5").is_ok());
        assert!(CronSchedule::parse("0 9 * * MON").is_err());
    }

    #[test]
    fn rejects_invalid_expressions() {
        assert!(CronSchedule::parse("").is_err());
        assert!(CronSchedule::parse("* * * *").is_err());
        assert!(CronSchedule::parse("60 * * * *").is_err());
        assert!(CronSchedule::parse("* 24 * * *").is_err());
        assert!(CronSchedule::parse("* * 0 * *").is_err());
        assert!(CronSchedule::parse("* * * 13 *").is_err());
        assert!(CronSchedule::parse("* * * * 8").is_err());
        assert!(CronSchedule::parse("*/0 * * * *").is_err());
        assert!(CronSchedule::parse("9-1 * * * *").is_err());
        assert!(CronSchedule::parse("a * * * *").is_err());
        assert!(CronSchedule::parse("? * * * *").is_err());
    }

    #[test]
    fn computes_the_next_quarter_hour() {
        let schedule = CronSchedule::parse("*/15 * * * *").expect("cron");
        let next = schedule
            .next_after(at(2026, 12, 13, 10, 7, 30))
            .expect("prochaine");
        assert_eq!((next.hour(), next.minute(), next.second()), (10, 15, 0));
    }

    #[test]
    fn honours_seconds_and_exact_dates() {
        let schedule = CronSchedule::parse("5,35 * * * * *").expect("cron");
        let runs = schedule.next_runs(at(2026, 12, 13, 10, 0, 0), 2);
        assert_eq!(runs.len(), 2);
        assert_eq!((runs[0].minute(), runs[0].second()), (0, 5));
        assert_eq!((runs[1].minute(), runs[1].second()), (0, 35));

        let daily = CronSchedule::parse("0 9 * * *").expect("cron");
        let next = daily
            .next_after(at(2026, 12, 13, 10, 0, 0))
            .expect("lendemain");
        assert_eq!((next.day(), next.hour(), next.minute()), (14, 9, 0));
    }

    #[test]
    fn combines_day_of_month_and_weekday_with_or() {
        let schedule = CronSchedule::parse("0 9 1 * 1").expect("cron");
        // 1er décembre 2026 est un mardi : le lundi 7 déc. correspond au DOW.
        let next = schedule
            .next_after(at(2026, 12, 1, 10, 0, 0))
            .expect("prochaine");
        assert_eq!(next.day(), 7);
        assert_eq!(next.weekday().num_days_from_sunday(), 1);
    }

    #[test]
    fn finds_leap_day_within_the_window() {
        let schedule = CronSchedule::parse("0 0 29 2 *").expect("cron");
        let next = schedule
            .next_after(at(2026, 1, 1, 0, 0, 0))
            .expect("29 février");
        assert_eq!((next.year(), next.month(), next.day()), (2028, 2, 29));
    }

    #[test]
    fn next_run_ms_roundtrips() {
        let after = at(2026, 12, 13, 10, 7, 30).timestamp_millis();
        let next = next_run_ms("*/15 * * * *", after)
            .expect("calcul")
            .expect("date");
        let datetime = Local.timestamp_millis_opt(next).single().expect("locale");
        assert_eq!((datetime.hour(), datetime.minute()), (10, 15));
        assert!(validate("0 9 * * 1-5").is_ok());
        assert!(validate("bad").is_err());
    }
}
