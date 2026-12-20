//! Compteurs minimaux pour le benchmark agentique.
//!
//! Le mode est doublement protégé : variable d'environnement du processus de
//! benchmark et réglage présent uniquement dans la base temporaire. Une
//! approbation demandée dans ce mode est accordée et comptée, ce qui donne la
//! métrique « interventions humaines nécessaires » sans bloquer le runner.

use std::sync::atomic::{AtomicU64, Ordering};

use glm_memory::Db;

static APPROVALS: AtomicU64 = AtomicU64::new(0);

pub fn benchmark_mode() -> bool {
    std::env::var("GLM_BENCHMARK")
        .ok()
        .is_some_and(|value| matches!(value.trim(), "1" | "true" | "yes"))
}

pub fn auto_approve(db: &Db) -> bool {
    if !benchmark_mode() {
        return false;
    }
    db.get_setting("benchmark.autoApprove")
        .ok()
        .flatten()
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("true"))
}

pub fn record_approval() {
    APPROVALS.fetch_add(1, Ordering::Relaxed);
}

#[cfg(feature = "benchmark")]
pub fn approvals() -> u64 {
    APPROVALS.load(Ordering::Relaxed)
}

#[cfg(feature = "benchmark")]
pub fn reset_approvals() {
    APPROVALS.store(0, Ordering::Relaxed);
}
