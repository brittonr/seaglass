# Environment overlay: production.
#
# Minimal logging, large batches, caching enabled. Merge with any pipeline:
#   (import "my_pipeline.ncl") & (import "environments/production.ncl")
#
# All fields use `| default` so explicit pipeline values take precedence.

{
  execution = {
    log_level | default = "warn",
    batch_size_rows | default = 10000,
    cache_enabled | default = true,
    memory_limit_mb | default = 4096,
  },
}
