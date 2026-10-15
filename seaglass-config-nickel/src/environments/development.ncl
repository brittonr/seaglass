# Environment overlay: development.
#
# Verbose logging, small batches, no caching. Merge with any pipeline:
#   (import "my_pipeline.ncl") & (import "environments/development.ncl")
#
# All fields use `| default` so explicit pipeline values take precedence.

{
  execution = {
    log_level | default = "debug",
    batch_size_rows | default = 100,
    cache_enabled | default = false,
    memory_limit_mb | default = 512,
  },
}
