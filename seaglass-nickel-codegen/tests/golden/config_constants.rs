//! @generated from configs/config_defaults.ncl — do not edit manually.
//! Re-generate with: cargo run --bin seaglass-codegen

#[cfg(target_arch = "wasm32")]
pub const MEMORY_BUDGET_MB: usize = 512;
#[cfg(not(target_arch = "wasm32"))]
pub const MEMORY_BUDGET_MB: usize = 2_048;

#[cfg(target_arch = "wasm32")]
pub const MEMORY_LIMIT_BYTES: usize = 536_870_912;
#[cfg(not(target_arch = "wasm32"))]
pub const MEMORY_LIMIT_BYTES: usize = 2_147_483_648;

pub const MAX_CACHE_SIZE_BYTES: usize = 4_194_304;
pub const DEFAULT_CACHE_SIZE_MB: usize = 1_024;
pub const CACHE_COMPRESSION_THRESHOLD: usize = 1_024;
pub const CACHE_LRU_SIZE: usize = 100;

pub const DEFAULT_BATCH_SIZE: usize = 1_000;
pub const MAX_BATCH_SIZE: usize = 10_000;
pub const MIN_BATCH_SIZE: usize = 100;

pub const DEFAULT_MAX_ERRORS: usize = 100;
pub const DEFAULT_MAX_WARNINGS: usize = 1_000;
pub const ERROR_CONTEXT_LINES: usize = 3;

pub const DEFAULT_PAGE_SIZE: usize = 100;
pub const MAX_PAGE_SIZE: usize = 1_000;
pub const MIN_PAGE_SIZE: usize = 10;

pub const MAX_HISTORY_SIZE: usize = 100;
pub const MAX_UNDO_STACK_SIZE: usize = 50;
pub const COMMAND_HISTORY_RETENTION_DAYS: u64 = 30;

pub const LARGE_DATASET_THRESHOLD: usize = 10000;
pub const OPTIMIZATION_SUGGESTION_THRESHOLD: f64 = 0.8;
pub const SLOW_OPERATION_THRESHOLD_MS: u64 = 1000;

pub const DEFAULT_NODE_X: f32 = 100.0;
pub const DEFAULT_NODE_Y: f32 = 100.0;
pub const NODE_SPACING_X: f32 = 150.0;
pub const NODE_SPACING_Y: f32 = 100.0;
pub const NODE_WIDTH: f32 = 200.0;
pub const NODE_HEIGHT: f32 = 80.0;
pub const CONNECTION_STROKE_WIDTH: f32 = 2.0;

pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 3.0;
pub const DEFAULT_ZOOM: f32 = 1.0;
pub const ZOOM_STEP: f32 = 0.1;

pub const ANIMATION_DURATION_FAST: u32 = 200;
pub const ANIMATION_DURATION_NORMAL: u32 = 300;
pub const ANIMATION_DURATION_SLOW: u32 = 500;

pub const STATUS_SUCCESS_CLEAR_MS: u32 = 3_000;
pub const STATUS_ERROR_CLEAR_MS: u32 = 5_000;
pub const STATUS_WARNING_CLEAR_MS: u32 = 4_000;

pub const MAX_VALIDATION_RULES_PER_NODE: usize = 50;
pub const MAX_CONDITION_LENGTH: usize = 1_000;
pub const MAX_REGEX_LENGTH: usize = 500;

#[cfg(target_arch = "wasm32")]
pub const MAX_FILE_SIZE_MB: usize = 100;
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_FILE_SIZE_MB: usize = 1_000;

pub const DEFAULT_REQUEST_TIMEOUT: u64 = 30;
pub const DEFAULT_DOWNLOAD_TIMEOUT: u64 = 300;
pub const DEFAULT_UPLOAD_TIMEOUT: u64 = 300;

pub const EVENT_LOOP_MAX_ITERATIONS: u32 = 10000;
pub const EVENT_LOOP_RECV_TIMEOUT_MS: u64 = 30000;

pub const STORAGE_KEY_PREFERENCES: &str = "seaglass_preferences";
pub const STORAGE_KEY_RECENT_FILES: &str = "seaglass_recent_files";
pub const STORAGE_KEY_THEME: &str = "seaglass_theme";
pub const STORAGE_KEY_LAYOUT: &str = "seaglass_layout";
pub const STORAGE_KEY_CACHE_METADATA: &str = "seaglass_cache_metadata";

pub const ENV_SAMPLE_DATA: &str = "SEAGLASS_SAMPLE_DATA";
pub const ENV_DEBUG_MODE: &str = "SEAGLASS_DEBUG";
pub const ENV_CACHE_DIR: &str = "SEAGLASS_CACHE_DIR";
pub const ENV_LOG_LEVEL: &str = "SEAGLASS_LOG_LEVEL";

pub const MIN_SUPPORTED_VERSION: &str = "0.1.0";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const VERSION_CHECK_URL: &str = "https://api.seaglass.app/version";

pub const DEFAULT_CACHE_DIR: &str = ".seaglass/cache";
pub const DEFAULT_LOG_DIR: &str = ".seaglass/logs";
pub const DEFAULT_BACKUP_DIR: &str = ".seaglass/backups";
