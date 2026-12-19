# Contract for config_defaults.ncl config structure.

let Common = import "common.ncl" in

let
  NonEmptyString = Common.NonEmpty,
  NonNegativeInteger = Common.NonNegativeInteger,
  PositiveInteger = Common.PositiveInteger,
  PositiveNumber = Common.PositiveNumber,
  Semver = Common.Semver,
  UrlLike = Common.UrlLike,

  _MemoryConfig = fun label value =>
    let bytes_per_megabyte = 1048576 in
    let typed = value | {
      budget_mb | { .. },
      limit_bytes | { .. },
    } in
    let wasm_budget = typed.budget_mb.wasm in
    let native_budget = typed.budget_mb.native in
    let wasm_limit = typed.limit_bytes.wasm in
    let native_limit = typed.limit_bytes.native in
    if std.is_number wasm_budget && wasm_budget > 0 && wasm_budget == std.number.floor wasm_budget && std.is_number native_budget && native_budget > 0 && native_budget == std.number.floor native_budget && std.is_number wasm_limit && wasm_limit > 0 && wasm_limit == std.number.floor wasm_limit && std.is_number native_limit && native_limit > 0 && native_limit == std.number.floor native_limit && wasm_limit >= wasm_budget * bytes_per_megabyte && native_limit >= native_budget * bytes_per_megabyte then
      typed
    else
      std.contract.blame_with_message "memory limit_bytes must cover budget_mb in MiB" label,

  _BatchConfig = fun label value =>
    let typed = value | { default_size | Number, max_size | Number, min_size | Number } in
    if typed.min_size > 0 && typed.min_size == std.number.floor typed.min_size && typed.default_size > 0 && typed.default_size == std.number.floor typed.default_size && typed.max_size > 0 && typed.max_size == std.number.floor typed.max_size && typed.min_size <= typed.default_size && typed.default_size <= typed.max_size then
      typed
    else
      std.contract.blame_with_message "batch min_size <= default_size <= max_size must hold with positive integers" label,

  _PaginationConfig = fun label value =>
    let typed = value | { default_page_size | Number, max_page_size | Number, min_page_size | Number } in
    if typed.min_page_size > 0 && typed.min_page_size == std.number.floor typed.min_page_size && typed.default_page_size > 0 && typed.default_page_size == std.number.floor typed.default_page_size && typed.max_page_size > 0 && typed.max_page_size == std.number.floor typed.max_page_size && typed.min_page_size <= typed.default_page_size && typed.default_page_size <= typed.max_page_size then
      typed
    else
      std.contract.blame_with_message "pagination min/default/max relationship is invalid for positive integers" label,

  _ZoomConfig = fun label value =>
    let typed = value | { min | Number, max | Number, default_zoom | Number, step | Number } in
    if typed.min > 0 && typed.default_zoom > 0 && typed.max > 0 && typed.step > 0 && typed.min <= typed.default_zoom && typed.default_zoom <= typed.max then
      typed
    else
      std.contract.blame_with_message "zoom min/default/max relationship is invalid" label,

  _FileSizeConfig = fun label value =>
    let typed = value | {
      max_mb | { .. },
    } in
    if std.is_number typed.max_mb.wasm && typed.max_mb.wasm > 0 && typed.max_mb.wasm == std.number.floor typed.max_mb.wasm && std.is_number typed.max_mb.native && typed.max_mb.native > 0 && typed.max_mb.native == std.number.floor typed.max_mb.native then
      typed
    else
      std.contract.blame_with_message "file_size max_mb must use positive integers" label,
in

{
  MemoryConfig = _MemoryConfig,

  CacheConfig = {
    max_size_bytes | PositiveInteger,
    default_size_mb | PositiveInteger,
    compression_threshold | NonNegativeInteger,
    lru_size | PositiveInteger,
  },

  BatchConfig = _BatchConfig,

  ErrorsConfig = {
    default_max_errors | PositiveInteger,
    default_max_warnings | PositiveInteger,
    context_lines | NonNegativeInteger,
  },

  PaginationConfig = _PaginationConfig,

  HistoryConfig = {
    max_size | PositiveInteger,
    max_undo_stack | PositiveInteger,
    retention_days | PositiveInteger,
  },

  PerformanceConfig = {
    large_dataset_threshold | PositiveInteger,
    optimization_suggestion_threshold | PositiveNumber,
    slow_operation_threshold_ms | PositiveInteger,
  },

  LayoutConfig = {
    default_node_x | Number,
    default_node_y | Number,
    node_spacing_x | PositiveNumber,
    node_spacing_y | PositiveNumber,
    node_width | PositiveNumber,
    node_height | PositiveNumber,
    connection_stroke_width | PositiveNumber,
  },

  ZoomConfig = _ZoomConfig,

  AnimationConfig = {
    fast_ms | PositiveInteger,
    normal_ms | PositiveInteger,
    slow_ms | PositiveInteger,
  },

  StatusTimeoutConfig = {
    success_ms | PositiveInteger,
    error_ms | PositiveInteger,
    warning_ms | PositiveInteger,
  },

  ValidationLimitsConfig = {
    max_rules_per_node | PositiveInteger,
    max_condition_length | PositiveInteger,
    max_regex_length | PositiveInteger,
  },

  FileSizeConfig = _FileSizeConfig,

  NetworkConfig = {
    request_timeout_secs | PositiveInteger,
    download_timeout_secs | PositiveInteger,
    upload_timeout_secs | PositiveInteger,
  },

  EventLoopConfig = {
    max_iterations | PositiveInteger,
    recv_timeout_ms | PositiveInteger,
  },

  StorageKeysConfig = {
    preferences | NonEmptyString,
    recent_files | NonEmptyString,
    theme | NonEmptyString,
    layout | NonEmptyString,
    cache_metadata | NonEmptyString,
  },

  EnvVarsConfig = {
    sample_data | NonEmptyString,
    debug_mode | NonEmptyString,
    cache_dir | NonEmptyString,
    log_level | NonEmptyString,
  },

  VersionConfig = {
    min_supported | Semver,
    check_url | UrlLike,
  },

  DirectoriesConfig = {
    cache | NonEmptyString,
    logs | NonEmptyString,
    backups | NonEmptyString,
  },

  ConfigDefaultsConfig = {
    memory | MemoryConfig,
    cache | CacheConfig,
    batch | BatchConfig,
    errors | ErrorsConfig,
    pagination | PaginationConfig,
    history | HistoryConfig,
    performance | PerformanceConfig,
    layout | LayoutConfig,
    zoom | ZoomConfig,
    animation | AnimationConfig,
    status_timeout | StatusTimeoutConfig,
    validation_limits | ValidationLimitsConfig,
    file_size | FileSizeConfig,
    network | NetworkConfig,
    event_loop | EventLoopConfig,
    storage_keys | StorageKeysConfig,
    env_vars | EnvVarsConfig,
    version | VersionConfig,
    directories | DirectoriesConfig,
  },
}
