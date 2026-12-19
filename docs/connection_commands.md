# Connection Commands

Pipeline connections are edited only through undoable commands in `seaglass-viewmodel/src/commands/node_commands.rs`, executed by the shell's `crate::commands::execute_command` (`seaglass-web/src/commands/mod.rs`).

## Usage

Creating a connection goes through the wrappers in `seaglass-web/src/services/command_integration.rs`, which pick the command for the target role and map errors to `ServiceError::StateManagement`:

- `create_connection_with_command`: matched output to primary input (`CreateConnectionCommand::new_at`).
- `create_unmatched_connection_with_command`: ConditionalSplit `unmatched` output to primary input (`CreateConnectionCommand::new_unmatched_at`).
- `create_join_connection_with_command`: either output to an enabled Join input (`ChangeJoinSourceCommand::new_at`); the `unmatched` flag picks the branch.

There is no delete wrapper. Disconnecting builds the command directly, as the canvas context-menu Disconnect action does in `seaglass-web/src/flow/components/canvas/actions.rs`:

```rust
let command = Box::new(crate::commands::DeleteConnectionCommand::new_at(
    node_id,
    crate::time::command_timestamp(),
));
crate::commands::execute_command(command, global_radio, command_history_radio)?;
```

The node dropdowns change sources through `seaglass-web/src/services/state/transform.rs`: `change_input_source` runs `ChangeNodeInputSourceCommand` and then reapplies the node's transformations; `change_join_source` runs `ChangeJoinSourceCommand` (an empty selection clears the join) without reapplying.

## Invariants and gotchas

- Always run commands through `execute_command`, never by mutating the `Pipeline` radio. The adapter in `seaglass-web/src/adapters/state_access.rs` records history and saves the pipeline document only after the command succeeds.
- Undo is snapshot-based (`seaglass-command-model/src/timeline/store.rs`): history captures state before each command and undo restores it. A command that returns an error has its snapshot restored at once, so a rejected connection leaves the pipeline unchanged.
- `DeleteConnectionCommand` resets only the primary `input_source`, to `InputSource::Original`, and fails with `InvalidState` when that input is not a node connection. It never touches `join_source`; clear a join with `ChangeJoinSourceCommand::new_at(node_id, None, created_at)`.
- `ChangeNodeInputSourceCommand` merges into the previous undo entry when it targets the same node and less than 500 ms have passed since the previous command's `Instant` (the shell passes `crate::time::merge_instant()` to `new_at`), so rapid dropdown changes undo as one step.
- `CreateConnectionCommand` and `ChangeNodeInputSourceCommand` validate through `seaglass-viewmodel/src/commands/kernel_graph_adapter.rs` before mutation: both nodes must exist, the target must accept a primary input, the source must expose the requested output, and the edge must not create a cycle. `CreateConnectionCommand::new_with_schema_preflight_at` adds a schema-compatibility preflight; when it refuses, the command fails and `last_schema_preflight()` holds the reason.
- Undo is Ctrl+Z and redo Ctrl+Shift+Z; Ctrl+Alt+Z and Ctrl+Alt+Shift+Z step five actions (`seaglass-command-model/src/keys/logic.rs`).

## UI integration

In the flow view (`seaglass-web/src/flow/components/canvas.rs`, `seaglass-web/src/flow/events/ports.rs`), matched/unmatched outputs and primary/join inputs use typed endpoint roles for pointer gestures. The magnetic preview snaps to the nearest available opposite-direction port, including join and unmatched; the keyboard shortcut still starts at matched output. Completion dispatches through the wrappers above, preserving the selected source and target roles. Invalid or disabled ports are hidden and rejected before dispatch.

The node component dropdown (`seaglass-web/src/components/nodecomp.rs`) uses a typed `InputSource`, preserving matched and unmatched output roles, including source node IDs containing colons. The selected option is restored after browser project reload.

## Connection Model

The durable node stores `input_source` for its primary `data` input and optional `join_source` for an enabled Join transformation. Each source references either another node's `matched` output (`Node(id)`) or an enabled ConditionalSplit `unmatched` output (`NodeUnmatched(id)`); file/original source options remain available for the primary input. Join wiring does not overwrite the primary input.

At execution time, `NodeUnmatched(id)` resolves the split's unmatched rows for either input, including the Join input; it never falls back to the matched rows. If the split produces no unmatched branch (for example, after disabling ConditionalSplit), the join fails rather than reusing a previous run's branch. Rerunning a pipeline with its split disabled clears the node's exposed unmatched output as well, so public input resolution cannot read the old branch.

Disabling Join leaves its configured `join_source` in the node for later re-enabling, but Run and native execution do not read that right-hand frame or treat it as a dependency. An unrelated failed or missing right-hand producer cannot skip a disabled-Join node's enabled primary transformations, create a dependency cycle, or block native preflight. Re-enabling Join restores right-hand ordering, failure propagation, and missing-source/unmatched-branch errors. Editor connection validation still checks whether wiring can be represented by available ports.

Native execution treats a disabled ConditionalSplit as inert even if its declaration remains available to editor configuration: it produces no unmatched branch and does not prevent explicit streaming of otherwise supported transforms. A requested `NodeUnmatched(id)` input still requires a real branch; explicit streaming rejects that routing, and non-streaming execution reports a missing unmatched output rather than falling back to matched rows.

Incremental Run reuses a ConditionalSplit node only while its matched and unmatched output frame allocations both remain the ones produced by its last successful execution. Replacing or dropping the unmatched frame recomputes the split before any `NodeUnmatched(id)` consumer runs; an intact split still reuses both branches.

Incremental Run re-executes nodes with an enabled Export transformation on every Run, even if their frame inputs, configuration, and output frame are unchanged. The exported file is an external effect outside the frame stamp: removing it between Runs must recreate it, while a still-existing file continues to obey Export's explicit overwrite policy. File-backed Mapping nodes likewise re-read their mapping source on each Run because changing file bytes does not change the configured path or input frame; inline Mapping remains eligible for normal frame-identity reuse. Unrelated pure nodes retain their outputs without inspecting external files or hashing frames.

Incremental Run also stamps the frame allocations of enabled SQL `additional_tables` sources, alongside primary and join inputs. Changing a referenced node's output reruns its query; unchanged pure SQL nodes still reuse their output. The one-node runtime reapply path supplies referenced outputs to SQL table registration. If any referenced source fails, Run marks the query and its dependents as skipped errors instead of treating retained outputs from an earlier Run as successful data.

Incremental Run stamps an in-memory content fingerprint of each successful node's validation report along with its frame identities and configuration. Clearing a report or changing a warning, error detail, or bounded cumulative count while leaving the output unchanged reruns that node and restores its findings; intact reports and unrelated pure-node outputs remain reusable. This is a probabilistic reuse check, not a durable audit receipt or replay-proof digest: it hashes borrowed fields instead of retaining a copy of potentially large report details, combines aggregate error lookup-map entries independently of insertion order, uses a cheap sentinel for truly empty reports, and does no report hashing for nodes without reports.

Built-in port semantics have one kernel `PortRole` definition (`PrimaryInput`, `JoinInput`, `MatchedOutput`, `UnmatchedOutput`), reused by flow UI endpoints. Editor graphs still serialize generic port labels (`data`, `join`, `matched`, `unmatched`) rather than adding role fields, so existing graph JSON and custom port labels retain their shape. Connecting a graph edge decodes those labels only for the matching input/output direction; unknown or direction-mismatched labels cannot become pipeline connections. A join input updates `join_source` independently of the primary input, and an unmatched output selects `NodeUnmatched` for either target input.

When a join-source command changes the pipeline working copy, project synchronization writes the optional join source into the Automerge node before `.sg` save; clearing the join source removes both its value and variant. Reloading the saved project restores the edited join source without changing the primary input.

Document-backed working-copy edits include a node's declared `role` in the pipeline diff. Selecting another role or clearing it persists through `.sg` save and reload. Project documents store the editor graph independently; a role-only pipeline edit does not recalculate stored graph ports.

Clearing a node's pipeline `position` in a document-backed edit removes its optional Automerge map; `.sg` reload returns `None`, and a later position edit can restore coordinates. Editor graph placement is stored separately and is not changed by a pipeline-only position edit.

Graph ports are derived from executable roles, not arbitrary canvas dots: an explicitly declared File/Original source may retain disabled transformations and validations while exposing no primary input and only a `matched` output. A role-less File/Original node still infers Transform and retains its primary input whenever either step list is nonempty, even if every step is disabled; metadata-free runtime role preflight agrees with the declared-source exception. Enabled transformations or validations remain invalid on a declared source. Both a declared sink and a node with an enabled Export transformation have no output ports. On a node without a declared sink role, disabling Export restores its ordinary output ports. Join enables a separate `join` input, and ConditionalSplit enables an `unmatched` output only when the node can emit rows. Join must be the only enabled transformation on its node, including when the other transformation is not Export; put subsequent work on a downstream node.

A source-only node cannot execute transformations or validations; disabled steps are inert. A declared sink with ConditionalSplit needs an enabled Export transformation; both declared and inferred Export sinks may split internally but never expose matched or unmatched outputs. The pipeline connection reducer derives these roles before mutation: it rejects incoming primary connections on declared or inferred sources, outgoing matched connections on declared or Export sinks, and unmatched connections without an enabled unmatched output. `reduce_add_node` receives a validated `NodeId` and rejects empty names and nonfinite positions before insertion, leaving the pipeline unchanged; `AddNodeCommand` returns `CommandError::InvalidState` for an empty name rather than panicking in debug builds. Invalid topology and cycles also leave the durable pipeline unchanged. Editor graph changes and undoable pipeline commands preserve the same endpoint roles.

Durable graph projection and undoable connection commands enforce the same inferred endpoint roles: they reject incoming edges on inferred file/original sources and outgoing edges on inferred Export sinks.

Checked graph reconstruction rejects duplicate or empty node IDs and references to unavailable role ports. `EditorGraph::try_from_pipeline` and `ProjectDocument::try_from_pipeline` return errors rather than panic or silently replace the graph with an empty one; the Automerge `.sg` encoder rejects those pipelines before writing bytes. Malformed or unreadable graph JSON is rejected rather than imported as an empty graph. `ProjectDocument::new()` and `new_at(...)` also propagate Automerge hydration failures; importing a supplied graph requires `try_from_pipeline_and_graph(...)`.

Editor graph mutation rejects duplicate edges and second incoming edges on the same target port. Direct graph actions replace the existing edge atomically, retaining it if the replacement is invalid. Replacing a node at the 1,000-node limit is allowed; adding a 1,001st node is not, and failed replacement preflight preserves the original node. Graph imports also reject occupied target ports, mismatched node IDs, invalid port owners or counters, unavailable ports, cycles, nonfinite x/y positions, and capacity excess. Projection from pipeline specs rejects nonfinite positions; JSON serialization checks the graph's full structural integrity after public `node_mut` changes, not merely whether coordinates are finite, and rejects invalid graphs. Automerge graph insertion enforces the same target occupancy before changing either document or pipeline. The `data` input updates `input_source`, the `join` input updates `join_source`, and removing one edge preserves the other role. An `unmatched` output maps to `NodeUnmatched` across save/load.

Serialized editor graphs default to strict port-type matching. Select the durable `CompatibilityPolicy::Seaglass` for the supported `any` wildcard rule; it survives JSON and Automerge `.sg` save/load. Switching to a policy or installing a runtime callback that invalidates any existing edge returns an error without changing the prior policy, callback, or edges. Runtime compatibility callbacks survive clones but cannot be serialized or saved to `.sg`; choose a durable policy before saving. Browser project autosave restores the original Automerge bytes without UTF-8 transcoding.

Pipeline reducers reject connections that would create a cycle; dependency-chain lookup terminates even for already cyclic imported pipelines.