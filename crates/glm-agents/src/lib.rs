//! Flotte d'agents externes (façon Orca) : adaptateurs de CLIs, worktrees.
//!
//! Implémenté au jalon M4.

/// Identifiant d'un adaptateur d'agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentKind {
    ClaudeCode,
    OpenCode,
    Codex,
    Gemini,
}
