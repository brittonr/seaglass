# Source-of-truth configuration constants including limits, defaults, and system settings
# This file defines system-wide configuration values that control application
# behavior and resource limits. Platform-conditional values use platform keys.
# Generates Rust constants via codegen.

{
  memory = {
    budget_mb = { wasm = 512, native = 2048 },
    limit_bytes = { wasm = 536870912, native = 2147483648 },
  },
  cache = { max_size_bytes = 4194304, default_size_mb = 1024, compression_threshold = 1024, lru_size = 100 },
  batch = { default_size = 1000, max_size = 10000, min_size = 100 },
  errors = { default_max_errors = 100, default_max_warnings = 1000, context_lines = 3 },
  pagination = { default_page_size = 100, max_page_size = 1000, min_page_size = 10 },
  history = { max_size = 100, max_undo_stack = 50, retention_days = 30 },
  performance = { large_dataset_threshold = 10000, optimization_suggestion_threshold = 0.8, slow_operation_threshold_ms = 1000 },
  layout = { default_node_x = 100.0, default_node_y = 100.0, node_spacing_x = 150.0, node_spacing_y = 100.0, node_width = 200.0, node_height = 80.0, connection_stroke_width = 2.0 },
  zoom = { min = 0.1, max = 3.0, default_zoom = 1.0, step = 0.1 },
  animation = { fast_ms = 200, normal_ms = 300, slow_ms = 500 },
  status_timeout = { success_ms = 3000, error_ms = 5000, warning_ms = 4000 },
  validation_limits = { max_rules_per_node = 50, max_condition_length = 1000, max_regex_length = 500 },
  file_size = { max_mb = { wasm = 100, native = 1000 } },
  network = { request_timeout_secs = 30, download_timeout_secs = 300, upload_timeout_secs = 300 },
  event_loop = { max_iterations = 10000, recv_timeout_ms = 30000 },
  storage_keys = { preferences = "seaglass_preferences", recent_files = "seaglass_recent_files", theme = "seaglass_theme", layout = "seaglass_layout", cache_metadata = "seaglass_cache_metadata" },
  env_vars = { sample_data = "SEAGLASS_SAMPLE_DATA", debug_mode = "SEAGLASS_DEBUG", cache_dir = "SEAGLASS_CACHE_DIR", log_level = "SEAGLASS_LOG_LEVEL" },
  version = { min_supported = "0.1.0", check_url = "https://api.seaglass.app/version" },
  directories = { cache = ".seaglass/cache", logs = ".seaglass/logs", backups = ".seaglass/backups" },
}