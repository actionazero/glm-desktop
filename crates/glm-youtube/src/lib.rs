//! Crate `glm-youtube` : client YouTube Data API v3, Analytics v2, OAuth
//! « application installée », upload resumable et compteur local de quota.

pub mod client;
pub mod error;
pub mod quota;

pub use client::{
    ApiResponse, CountingTokenProvider, Endpoints, StaticTokenProvider, TokenProvider,
    UploadChunkOutcome, UploadSession, VideoMetadata, YoutubeClient, DEFAULT_UPLOAD_CHUNK_SIZE,
};
pub use error::{retry_delay, YoutubeError};
pub use quota::{
    current_quota_date, next_reset_date, pacific_quota_date, quota_spec, MemoryQuotaStore,
    QuotaBucket, QuotaLimits, QuotaSpec, QuotaStorage, QuotaTracker, DEFAULT_DAILY_UNITS,
    DEFAULT_INSERT_DAILY_CALLS, DEFAULT_SEARCH_DAILY_CALLS,
};
