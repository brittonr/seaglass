/// Configuration constants including limits, defaults, and system settings
///
/// These constants define system-wide configuration values that control
/// application behavior and resource limits.

// Memory limits (in MB)
#[cfg(target_arch = "wasm32")]
pub const MEMORY_BUDGET_MB: usize = 512; // 512MB for WASM
#[cfg(not(target_arch = "wasm32"))]
pub const MEMORY_BUDGET_MB: usize = 2048; // 2GB for native

// Memory limits (in bytes)
#[cfg(target_arch = "wasm32")]
pub const MEMORY_LIMIT_BYTES: usize = 512 * 1024 * 1024; // 512MB
#[cfg(not(target_arch = "wasm32"))]
pub const MEMORY_LIMIT_BYTES: usize = 2 * 1024 * 1024 * 1024; // 2GB

// Cache limits
pub const MAX_CACHE_SIZE_BYTES: usize = 4 * 1024 * 1024; // 4MB for web cache
pub const DEFAULT_CACHE_SIZE_MB: usize = 1024; // 1GB for native cache
pub const CACHE_COMPRESSION_THRESHOLD: usize = 1024; // Compress if over 1KB
pub const CACHE_LRU_SIZE: usize = 100; // Number of entries in LRU cache

// Batch processing
pub const DEFAULT_BATCH_SIZE: usize = 1000;
pub const MAX_BATCH_SIZE: usize = 10000;
pub const MIN_BATCH_SIZE: usize = 100;

// Error handling
pub const DEFAULT_MAX_ERRORS: usize = 100;
pub const DEFAULT_MAX_WARNINGS: usize = 1000;
pub const ERROR_CONTEXT_LINES: usize = 3;

// UI pagination
pub const DEFAULT_PAGE_SIZE: usize = 100;
pub const MAX_PAGE_SIZE: usize = 1000;
pub const MIN_PAGE_SIZE: usize = 10;

// History and undo
pub const MAX_HISTORY_SIZE: usize = 100;
pub const MAX_UNDO_STACK_SIZE: usize = 50;
pub const COMMAND_HISTORY_RETENTION_DAYS: u64 = 30;

// Performance thresholds
pub const LARGE_DATASET_THRESHOLD: usize = 10000; // Rows
pub const OPTIMIZATION_SUGGESTION_THRESHOLD: f64 = 0.8; // 80% memory usage
pub const SLOW_OPERATION_THRESHOLD_MS: u64 = 1000; // 1 second

// Layout constants
pub const DEFAULT_NODE_X: f32 = 100.0;
pub const DEFAULT_NODE_Y: f32 = 100.0;
pub const NODE_SPACING_X: f32 = 150.0;
pub const NODE_SPACING_Y: f32 = 100.0;
pub const NODE_WIDTH: f32 = 200.0;
pub const NODE_HEIGHT: f32 = 80.0;
pub const CONNECTION_STROKE_WIDTH: f32 = 2.0;

// Zoom limits
pub const MIN_ZOOM: f32 = 0.1;
pub const MAX_ZOOM: f32 = 3.0;
pub const DEFAULT_ZOOM: f32 = 1.0;
pub const ZOOM_STEP: f32 = 0.1;

// Animation durations (in milliseconds)
pub const ANIMATION_DURATION_FAST: u32 = 200;
pub const ANIMATION_DURATION_NORMAL: u32 = 300;
pub const ANIMATION_DURATION_SLOW: u32 = 500;

// Status message timeouts (in milliseconds)
pub const STATUS_SUCCESS_CLEAR_MS: u32 = 3000;
pub const STATUS_ERROR_CLEAR_MS: u32 = 5000;
pub const STATUS_WARNING_CLEAR_MS: u32 = 4000;

// Validation limits
pub const MAX_VALIDATION_RULES_PER_NODE: usize = 50;
pub const MAX_CONDITION_LENGTH: usize = 1000;
pub const MAX_REGEX_LENGTH: usize = 500;

// File size limits
#[cfg(target_arch = "wasm32")]
pub const MAX_FILE_SIZE_MB: usize = 100; // 100MB for WASM
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_FILE_SIZE_MB: usize = 1000; // 1GB for native

// Network timeouts (in seconds)
pub const DEFAULT_REQUEST_TIMEOUT: u64 = 30;
pub const DEFAULT_DOWNLOAD_TIMEOUT: u64 = 300; // 5 minutes
pub const DEFAULT_UPLOAD_TIMEOUT: u64 = 300; // 5 minutes

// Event loop safety limits
pub const EVENT_LOOP_MAX_ITERATIONS: u32 = 10_000;
pub const EVENT_LOOP_RECV_TIMEOUT_MS: u64 = 30_000; // 30 seconds

// Storage keys
pub const STORAGE_KEY_PREFERENCES: &str = "seaglass_preferences";
pub const STORAGE_KEY_RECENT_FILES: &str = "seaglass_recent_files";
pub const STORAGE_KEY_THEME: &str = "seaglass_theme";
pub const STORAGE_KEY_LAYOUT: &str = "seaglass_layout";
pub const STORAGE_KEY_CACHE_METADATA: &str = "seaglass_cache_metadata";

// Environment variables
pub const ENV_SAMPLE_DATA: &str = "SEAGLASS_SAMPLE_DATA";
pub const ENV_DEBUG_MODE: &str = "SEAGLASS_DEBUG";
pub const ENV_CACHE_DIR: &str = "SEAGLASS_CACHE_DIR";
pub const ENV_LOG_LEVEL: &str = "SEAGLASS_LOG_LEVEL";

// Version constants
pub const MIN_SUPPORTED_VERSION: &str = "0.1.0";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const VERSION_CHECK_URL: &str = "https://api.seaglass.app/version";

// Default directories
pub const DEFAULT_CACHE_DIR: &str = ".seaglass/cache";
pub const DEFAULT_LOG_DIR: &str = ".seaglass/logs";
pub const DEFAULT_BACKUP_DIR: &str = ".seaglass/backups";
