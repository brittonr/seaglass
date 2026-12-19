# Dogfood release-readiness rail

This rail answers only: "is this revision ready to hand to internal Seaglass dogfood users?" It does **not** claim public production readiness.

Run from the repository root:

```bash
scripts/dogfood-release-readiness.sh
```

Start with the final terminal block named `Operator readiness summary`. It is the supported handoff surface for non-expert operators:

```text
Operator readiness summary
- status: pass|fail|blocked
- required-gates-failed: <count>
- failed-gates: <names-or-none>
- blocked-gates: <names-or-none>
- optional-expensive-not-run: Booted VM/app matrix
- readiness-profile: default-local
- report: <generated Markdown report>
- logs: <per-gate log directory>
- scope: internal dogfood readiness only; not public production readiness
```

Interpretation:

- `status: pass` means every required dogfood gate in this local rail passed.
- `status: fail` means one or more required gates ran and failed; use `failed-gates`, then attach the generated report path.
- `status: blocked` means a prerequisite or gate command was unavailable and the run is not promotion evidence; fix the blocked gate first.
- `optional-expensive-not-run` lists the VM app-HTTP and OMP browser matrices deliberately excluded from the default local rail; they are not counted as failures.

The command writes a Markdown report and per-gate logs under:

```text
target/dogfood-release-readiness/
```

During active development, use `--allow-dirty` to capture candidate evidence before the final archive commit:

```bash
scripts/dogfood-release-readiness.sh --allow-dirty
```

The default readiness profile is `default-local`. `file-format-matrix`, `cache-regression`, `native-cli-subcommands`, `browser-visual-editor`, bounded local `native-rpc`, `vm-app-matrix`, `browser-matrix`, `p2p-networking`, and `optional-expensive` are separately promotion-gated. VM evidence covers NixOS boot plus served-app HTTP only; browser DOM/screenshots come from OMP Eval rails. The configured browser-matrix target is `desktop-omp-1280x800`; no unlisted browser/device support follows. Optional-expensive needs fresh current VM app and OMP browser evidence. Current bounded connector support is summarized in [release-connector-support-scope.md](release-connector-support-scope.md); neither connector nor dogfood evidence promotes public-production support.

```bash
scripts/check-dogfood-readiness-profile.sh --list
scripts/dogfood-release-readiness.sh --profile default-local
SEAGLASS_VM_APP_EVIDENCE_DIR=<capture-dir> scripts/check-dogfood-readiness-profile.sh --profile vm-app-matrix  # optional NixOS VM boot + app HTTP gate
# In OMP JavaScript Eval: %load ./scripts/omp-browser-bridge.js; await runOmpBrowserRail({ command: ['./scripts/capture-dogfood-browser-matrix.sh'] })
SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR=<capture-dir> scripts/check-dogfood-readiness-profile.sh --profile browser-matrix
SEAGLASS_VM_APP_EVIDENCE_DIR=<vm-capture-dir> SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR=<browser-capture-dir> scripts/check-dogfood-readiness-profile.sh --profile optional-expensive
scripts/check-dogfood-native-rpc.sh  # optional local daemon/MCP/agent-session RPC promotion gate
scripts/capture-dogfood-p2p-networking.sh --evidence-dir <capture-dir>  # optional bounded local two-peer P2P capture
SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR=<capture-dir> scripts/check-dogfood-readiness-profile.sh --profile p2p-networking  # optional bounded P2P promotion gate
```

Profile definitions live in [dogfood-readiness-profiles.json](dogfood-readiness-profiles.json). They distinguish `default-local`, `optional-expensive`, `browser-matrix`, `browser-visual-editor`, `vm-app-matrix`, `file-format-matrix`, `cache-regression`, `native-cli-subcommands`, bounded local `native-rpc`, broad `p2p-networking`, and `public-production` promotion paths.

```bash
scripts/dogfood-release-readiness.sh --summary-json target/dogfood-release-readiness/summary.json
```

Consumers can cheaply validate a captured sidecar against the supported contract:

```bash
scripts/dogfood-release-readiness.sh --validate-summary-json target/dogfood-release-readiness/summary.json
```

The summary self-test also validates generated pass/fail/blocked summaries against tracked golden fixtures under `scripts/fixtures/readiness-summary-json/`, so schema drift is visible in ordinary diffs.

The JSON sidecar mirrors the operator summary with stable fields:

```json
{
  "status": "pass|fail|blocked",
  "required_gates_failed": 0,
  "blocked_gates_count": 0,
  "failed_gates": [],
  "blocked_gates": [],
  "optional_expensive_not_run": ["Booted VM/app matrix"],
  "report": "<generated Markdown report>",
  "logs": "<per-gate log directory>",
  "scope": "internal dogfood readiness only; not public production readiness"
}
```

A promotion record for an internal dogfood revision must cite the generated report, [dogfood-supported-surface.md](dogfood-supported-surface.md), [release-connector-support-scope.md](release-connector-support-scope.md), and any known exclusions.

## Required gates

The script fails if any required gate fails:

- clean repository hygiene, unless `--allow-dirty` is explicitly used for a pre-commit candidate run;
- Cairn lifecycle health and validation;
- whitespace drift;
- generated artifact freshness;
- output path authority guard;
- WASM shell harness;
- headless CLI fixture using `examples/audit-receipts/` and `seaglass-run`;
- full headless receipt matrix via `cargo test -p seaglass-cli --test audit_receipt_acceptance`;
- browser UI dogfood workflow via `scripts/check-dogfood-ui-parity-smoke.sh`;
- supported-surface matrix consistency via `scripts/check-dogfood-supported-surface.sh`;
- Full test harness matrix consistency via `scripts/check-full-test-harness-matrix.sh`;
- example fixture inventory coverage via `scripts/check-example-fixture-coverage.sh`;
- example fixture execution coverage via `scripts/check-example-fixture-execution.sh`;
- readiness promotion profile consistency via `scripts/check-dogfood-readiness-profile.sh --profile default-local`;
- optional file-format promotion via `scripts/check-dogfood-readiness-profile.sh --profile file-format-matrix` or `scripts/check-dogfood-file-format-matrix.sh` when JSON/Parquet/XML/compatibility evidence is required;
- optional cache regression promotion via `scripts/check-dogfood-readiness-profile.sh --profile cache-regression` or `scripts/check-dogfood-cache-regression.sh` when fresh/hit/invalidation/disabled-cache/skip-unchanged evidence is required;
- optional native CLI subcommand promotion via `scripts/check-dogfood-readiness-profile.sh --profile native-cli-subcommands` or `scripts/check-dogfood-native-cli-subcommands.sh` when `new`/`validate`/`list`/`contracts`/`convert` evidence is required;
- optional browser visual-editor promotion via `scripts/check-dogfood-readiness-profile.sh --profile browser-visual-editor` or `scripts/check-dogfood-browser-visual-editor.sh` under OMP Eval when interaction and visual-regression evidence is required;
- optional bounded local native RPC promotion via `scripts/check-dogfood-readiness-profile.sh --profile native-rpc` or `scripts/check-dogfood-native-rpc.sh` when daemon, MCP/native bridge, agent-session observation/command, malformed-request rejection, and shutdown evidence is required;
- optional VM app promotion via `scripts/capture-dogfood-vm-app-matrix.sh` and `SEAGLASS_VM_APP_EVIDENCE_DIR=<capture-dir> scripts/check-dogfood-readiness-profile.sh --profile vm-app-matrix` to validate VM boot and served-app HTTP without any browser claim;
- optional OMP browser-matrix promotion via `await runOmpBrowserRail({ command: ['./scripts/capture-dogfood-browser-matrix.sh'] })` inside active OMP JavaScript Eval and `SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR=<capture-dir> scripts/check-dogfood-readiness-profile.sh --profile browser-matrix` for DOM, screenshot, log, and visual-editor evidence;
- optional-expensive aggregate via `SEAGLASS_VM_APP_EVIDENCE_DIR=<vm-capture-dir> SEAGLASS_BROWSER_MATRIX_EVIDENCE_DIR=<browser-capture-dir> scripts/check-dogfood-readiness-profile.sh --profile optional-expensive`; requires both fresh child evidence directories;
- optional bounded P2P promotion via `scripts/capture-dogfood-p2p-networking.sh --evidence-dir <capture-dir>` and `SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR=<capture-dir> scripts/check-dogfood-readiness-profile.sh --profile p2p-networking`; this validates only the bounded target `local-iroh-two-peer-agent-rpc-no-relay` and is not part of `default-local`;
- headless release build for `seaglass-run`;
- Tiger Style smoke via the Nix check.

## Explicit exclusions for this rail

The report names unsupported surfaces instead of silently promoting them. The required dogfood promotion gates now include the supported-surface matrix, so there are no unsupported surfaces within the required promotion rail itself. Surfaces outside [dogfood-supported-surface.md](dogfood-supported-surface.md) remain preview, experimental, or unsupported until a future OpenSpec promotes them with evidence.

A maintainer may use focused equivalents only when the report names the excluded surface and does not label it dogfood-supported.
