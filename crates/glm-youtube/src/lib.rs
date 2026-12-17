//! Crate `glm-youtube` : client YouTube Data API v3, Analytics v2, OAuth
//! « application installée », upload resumable et compteur local de quota.

pub mod client;
pub mod error;
pub mod mcp;
pub mod oauth;
pub mod quota;

pub use client::{
    ApiResponse, CountingTokenProvider, Endpoints, StaticTokenProvider, TokenProvider,
    UploadChunkOutcome, UploadSession, VideoMetadata, YoutubeClient, DEFAULT_UPLOAD_CHUNK_SIZE,
};
pub use error::{retry_delay, YoutubeError};
pub use mcp::{serve_stdio, tool_definitions, UploadJob, YoutubeService};
pub use oauth::{
    authorization_url, begin_loopback_login, clear_secrets, exchange_code, format_expiry,
    generate_pkce, generate_state, import_client_file, load_client, parse_client_json,
    parse_loopback_target, refresh_access_token, store_tokens, token_status,
    wait_for_loopback_code, MemorySecretStore, OAuthClient, OAuthTokenProvider, PkcePair,
    SecretServiceStore, SecretStore, StoredAccessToken, TokenSet, TokenStatus, ACCOUNT_ACCESS,
    ACCOUNT_CLIENT, ACCOUNT_REFRESH, DEFAULT_SCOPES, SCOPE_YOUTUBE_FORCE_SSL, SCOPE_YOUTUBE_UPLOAD,
    SCOPE_YT_ANALYTICS_READONLY,
};
pub use quota::{
    current_quota_date, next_reset_date, pacific_quota_date, quota_spec, DbQuotaStore,
    MemoryQuotaStore, QuotaBucket, QuotaLimits, QuotaSpec, QuotaStorage, QuotaTracker,
    DEFAULT_DAILY_UNITS, DEFAULT_INSERT_DAILY_CALLS, DEFAULT_SEARCH_DAILY_CALLS,
};
