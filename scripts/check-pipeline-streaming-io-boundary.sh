#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
source_core="$repo_root/seaglass-pipeline/src/streaming/data_source.rs"
writer_core="$repo_root/seaglass-pipeline/src/streaming/writer.rs"
contracts="$repo_root/seaglass-pipeline/src/streaming/io/mod.rs"
source_adapter="$repo_root/seaglass-pipeline/src/streaming/io/native.rs"
sink_adapter="$repo_root/seaglass-pipeline/src/streaming/writer/native.rs"
forbidden='std::fs|File::open|OpenOptions|BufReader|BufWriter|std::process|Command::new'

if awk '/^#\[cfg\(test\)\]/{exit} {print}' "$source_core" | grep -En "$forbidden"; then
  echo "streaming source core imports direct host I/O" >&2
  exit 1
fi

if grep -En "$forbidden" "$writer_core"; then
  echo "streaming writer core imports direct host I/O" >&2
  exit 1
fi

grep -Fq 'pub trait SourcePort' "$contracts"
grep -Fq 'pub trait SinkPort' "$contracts"
grep -Fq 'impl super::SourcePort for SourceAdapter' "$source_adapter"
grep -Fq 'impl super::super::io::SinkPort for HostStreamingSinkIoAdapter' "$sink_adapter"

echo "pipeline streaming I/O boundary guard passed"
