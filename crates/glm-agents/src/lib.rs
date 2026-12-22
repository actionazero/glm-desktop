//! Adaptateurs de CLIs d'agents de code et worktrees git isolés.

pub mod adapter;
pub mod documentation;
pub mod endpoint;
pub mod merge;
pub mod mode;
pub mod opencode;
pub mod probe;
pub mod worktree;

pub use adapter::{
    builtins, detect_all, display_line, render_template, tokenize, AgentInfo, AgentKind, AgentSpec,
    OutputFormat, DEFAULT_TIMEOUT_SECS,
};
pub use documentation::render_adapters_markdown;
pub use endpoint::{
    builtin_binding, normalize_provider_base, EndpointBinding, EndpointCapability, EndpointFile,
    EndpointMode, EndpointPlan, EndpointProtocol, EndpointTarget, CONFIG_FILE_MODE,
    FLEET_API_KEY_ENV, FLEET_DIR_TOKEN,
};
pub use merge::{
    apply_merge, cleanup_merge_worktree, propose_merge, run_tests, MergeConflict, MergeInput,
    MergeProposal, MergeResult, MergeReview, MergeReviewFinding, TestReport,
};
pub use mode::{resolve_fleet_target, FleetMode};
pub use opencode::{
    opencode_bridge_env, opencode_config_content, OPENCODE_CONFIG_ENV, OPENCODE_MCP_SERVER,
};
pub use probe::{
    probe_spec, probe_spec_with_plan, sanitize_probe_output, AgentProbeResult, AgentProbeStatus,
    AGENT_PROBE_KEY_PREFIX, PROBE_FILE, PROBE_MISSION, PROBE_TIMEOUT_SECS,
};
pub use worktree::{
    compute_diff, prepare_worktree, prepare_worktree_from, remove_worktree, stage_changes, Diff,
    Worktree,
};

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
