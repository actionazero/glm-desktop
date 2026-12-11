//! Adaptateurs de CLIs d'agents de code et worktrees git isolés.

pub mod adapter;
pub mod worktree;

pub use adapter::{detect_all, AgentInfo, AgentKind};
pub use worktree::{compute_diff, prepare_worktree, remove_worktree, Diff, Worktree};

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("git : {0}")]
    Git(String),
    #[error("entrée/sortie : {0}")]
    Io(#[from] std::io::Error),
    #[error("agent indisponible : {0}")]
    Unavailable(String),
    #[error("dépôt git invalide : {0}")]
    NotARepository(String),
}
