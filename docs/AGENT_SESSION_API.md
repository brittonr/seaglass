# Agent Session API and MCP Control Surface

Seaglass agent control is a semantic session API, not browser automation. Agents observe and mutate a session through typed protocol objects, `AgentHost`, viewmodel command history, and MCP tools/resources/prompts. DOM and screenshot tools are only verification fallbacks.

## Core API

The shared protocol lives in `seaglass-agent-session` and is intentionally transport-neutral/WASM-compatible.

Key types:

- `AgentCommand` — semantic requests such as selecting/clearing selection, adding/deleting/moving nodes, connecting nodes, and future bounded transformation/runtime actions.
- `AgentObservation` — bounded snapshot of session state: project/session identity, graph and pipeline summaries, selected-node context, validation findings, latest run/artifact handles, audit entries, available actions, and active policy.
- `AgentPatch` / `AgentPatchPreview` / `AgentPatchId` — proposed multi-command edits and non-mutating previews with stable identifiers, base revisions, changed-entity summaries, semantic diffs, conflict metadata, and expected artifact impact.
- `AgentArtifactQuery` / `AgentArtifactPayload` — bounded artifact reads for metadata, schema, samples, stats placeholders, validation findings, paginated rows, and full bounded payload requests.
- `AgentRunRequest` / `AgentRunPlan` — scoped run orchestration and dry-run planning for full pipeline, selected node, node, upstream, downstream, and validation-only scopes.
- `AgentEvent` / `AgentSessionEvent` — result/audit record emitted after successful commands or workflow state changes, with optional sequence/revision metadata for reactive hosts.
- `AgentPolicy`, `AgentPermission`, `AgentTrustMode` — authorization model used to decide which observations/actions are available.
- `AgentError` / `AgentErrorKind` — structured failures with stable kind, human message, path/entity context, and retryability.
- `AgentHost` — host trait with `observe`, `apply_command`, `preview_patch`, `commit_patch`, `discard_patch`, `run_validation`, `run_pipeline`, `query_artifacts`, `plan_run`, and `start_run` entry points.

The viewmodel host adapter maps supported mutating commands through existing command-pattern APIs and `CommandHistory`. It must not directly mutate Automerge internals, Dioxus signals, `localStorage`, or DOM state.

## Native RPC / iroh contract

The native distributed control surface is `seaglass-agent-session::rpc`. It defines a small versioned request/reply envelope, a suggested iroh ALPN label (`seaglass-agent-rpc/1`), and typed calls equivalent to the session-control MCP tools: `observe`, `apply_command`, `preview_patch`, `commit_patch`, `discard_patch`, `rollback_transaction`, `run_validation`, `run_pipeline`, `plan_run`, `start_run`, and `get_artifacts`.

This RPC contract is still transport-neutral: iroh stream setup, peer addressing, authentication, and framing belong in native shell crates such as the daemon or a future agent bridge. Once a request is decoded, `dispatch_rpc_request` routes it through `AgentHost`; native RPC must not directly mutate viewmodel/document state or maintain a parallel agent mutation path.

## Native MCP bridge

`seaglass-daemon` provides the native stdio bridge binary `seaglass-mcp-bridge` for MCP hosts that need to control a running daemon session without reimplementing iroh setup. The bridge speaks MCP-shaped JSON-RPC over `Content-Length: ...\r\n\r\n` stdio frames, connects to a daemon endpoint, and forwards live `tools/call` / `resources/read` operations through daemon agent RPC.

Typical local wiring:

```bash
# Terminal 1: start a daemon session and note the printed node id/direct addr.
cargo run -p seaglass-daemon --bin seaglass-daemon -- --pipeline pipeline.ncl --no-relay

# Terminal 2 / MCP host command: connect the stdio bridge to that daemon.
cargo run -p seaglass-daemon --bin seaglass-mcp-bridge -- \
  --node-id <DAEMON_NODE_ID> \
  --direct-addr <DAEMON_DIRECT_ADDR> \
  --no-relay
```

Boundary rules for the bridge:

- `seaglass-agent-session::mcp` owns the transport-neutral catalog and typed request/response shapes.
- `seaglass-daemon::mcp_bridge::handle_mcp_jsonrpc_message` owns MCP JSON-RPC dispatch, request-shape validation, and mapping MCP calls to `AgentRpcCall`.
- `seaglass-daemon::agent_rpc_client::send_agent_rpc_request` owns native iroh request transport.
- `seaglass-agent-session::rpc::dispatch_rpc_request` and the host `AgentHost` own semantic execution.

Failure semantics are part of the contract. Malformed MCP request shapes fail before daemon RPC as JSON-RPC errors (`-32600` for missing method, `-32601` for unsupported method, `-32602` for bad method params or unknown catalog entries) and must preserve the original request id without a top-level `result`. Daemon-side policy or validation failures for supported tools stay MCP `tools/call` results with `isError: true`; they are not JSON-RPC transport failures. MCP notifications such as `notifications/initialized` do not emit a response.

## MCP catalog

The transport-neutral MCP catalog is defined in `seaglass-agent-session::mcp`. Native transports register these descriptors and route calls into an `AgentHost`. Descriptor serialization uses MCP wire field names such as `inputSchema`, `mimeType`, and `isError`; helper wrappers convert typed Seaglass JSON into MCP text content/resource/prompt result shapes while leaving sockets, stdio, and JSON-RPC loops in native shell crates.

### Tools

- `seaglass_ui_observe` — returns the current bounded `AgentObservation`.
- `seaglass_ui_apply_command` — deserializes an `AgentCommand`, checks policy/state, and applies it through the host.
- `seaglass_ui_preview_patch` — returns a non-mutating preview and patch id.
- `seaglass_ui_commit_patch` — commits a previously previewed patch if it remains valid.
- `seaglass_ui_discard_patch` — discards a staged patch.
- `seaglass_ui_run_validation` — requests host validation and returns an event/status.
- `seaglass_ui_run_pipeline` — accepts an optional `AgentRunRequest`; `dry_run: true` returns an `AgentRunPlan`, otherwise the host starts the requested scope through the normal runtime boundary.
- `seaglass_ui_get_artifacts` — accepts `handles`, `mode`, `row_limit`, `byte_limit`, and `cursor`; returns bounded typed artifact payloads with MIME hints, row counts, truncation flags, and cursor metadata.

### Resources

- `seaglass://session/state` — complete observation snapshot.
- `seaglass://session/pipeline` — pipeline summary/context.
- `seaglass://session/graph` — graph nodes/edges summary.
- `seaglass://session/selected-node` — selected node context when present.
- `seaglass://session/validation-report` — validation findings and status.
- `seaglass://session/latest-run` — latest run status/log summary.
- `seaglass://session/artifacts` — artifact handles and bounded metadata.
- `seaglass://session/context-bundles` — resource bundles for selected-node review, failed-run debugging, and patch review workflows.
- `seaglass://session/events` — current event cursor/revision metadata for reactive hosts.

### Prompts

- `seaglass_pipeline_review` — inspect the pipeline and propose the smallest safe patch.
- `seaglass_failed_run_debugging` — diagnose failed runs from logs, validation, selected node, and artifacts.
- `seaglass_validation_rule_generation` — propose validation rules from current context.
- `seaglass_transformation_suggestion` — suggest transformation changes using graph/selection context.
- `seaglass_safe_patch_review` — review a previewed patch before commit.
- `seaglass_pipeline_simplification` — suggest safe simplifications for the current graph.
- `seaglass_patch_explanation` — explain a patch preview's semantic diff, validation impact, conflict state, and artifact impact.
- `seaglass_selected_node_review` — review selected node context with neighboring graph, validation, and artifact metadata.

## Artifact limits and modes

Artifact handles are stable session-local strings such as `latest:<node-id>:output`. The viewmodel host resolves dataframe-backed `output` and `split_unmatched` handles to bounded JSON payloads. All responses include metadata; schema/sample/page/full-bounded modes may include columns and sample rows. `row_limit` bounds sampled rows, `byte_limit` is part of the shared contract for future content-cap enforcement, and `next_cursor`/`truncated` indicate paginated continuation. Missing or malformed handles return structured validation errors rather than unbounded fallbacks.

## Run scopes and events

`AgentRunScope` names the intended run target: full pipeline, selected node, explicit node, upstream, downstream, or validation-only. Dry-run planning derives affected node IDs and expected artifact handles from the current bounded observation. Event payloads include kind, message, affected entities, and optional sequence/revision fields; MCP notification delivery should only be enabled by host shells that can preserve JSON-RPC response ordering and notification-silence rules.

Agent-triggered execution still goes through the normal runtime boundary. Hosts that need replay, audit receipts, or cache evidence pass explicit runtime options such as `execution_timestamp: Some(fixed_utc)` and `require_explicit_execution_timestamp: true`; compatibility shells that capture ambient values must not report the run as byte-identical replay evidence. Agent APIs must not bypass the runtime by mutating DOM, Automerge internals, or Dioxus signals directly.

MCP error conversion preserves `AgentError.kind`, message, optional path/entity, and retryability so clients can distinguish permission, validation, execution, stale-state, and unsupported-operation failures.

## Trust modes

- **Read-only** — observe and read bounded resources/artifacts; mutating commands are denied with `PermissionDenied` and UI controls are disabled.
- **Approval required** — default interactive mode. Agents can preview/propose edits, but commits require user approval.
- **Trusted autonomous** — agents may auto-commit valid policy-approved patches after validation. The panel must still show status, audit entries, and rollback/stop affordances.

For MCP clients, these map onto explicit profiles: **ObserveOnly**, **PreviewOnly**, **SafeEdit**, and **FullSessionControl**. Observations include both available actions and denied-action explanations so clients can explain policy limitations without probing forbidden mutations.

## Example workflows

### Review and safely edit a pipeline

1. Agent calls `seaglass_ui_observe`.
2. Agent reads `seaglass://session/graph` and `seaglass://session/validation-report`.
3. Agent proposes an `AgentPatch` via `seaglass_ui_preview_patch`.
4. User reviews the agent panel summary and validation evidence.
5. User or trusted policy calls `seaglass_ui_commit_patch`.
6. The host applies each command through viewmodel command history; undo/redo remains available.

### Debug a failed run

1. Agent requests `seaglass_failed_run_debugging` prompt.
2. Agent reads latest run, validation findings, selected-node context, and artifact handles.
3. Agent proposes the smallest patch that could fix the failure.
4. Agent previews the patch and waits for approval unless in trusted autonomous mode.

### Browser verification flow

Browser harness tests may click UI controls, inspect panels, or check DOM counts to verify visible behavior. Those gestures are not product control APIs; they prove that semantic host changes are reflected through normal radio/viewmodel subscriptions.

## Migration note

Do not build new agent features by scraping or driving the DOM first. Product integrations should target `AgentHost`/MCP semantics. Browser automation, screenshots, and OMP Eval-backed browser tests are fallback verification tools for checking that state changes render correctly in the web app.
