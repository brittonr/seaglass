# P2P networking readiness boundary

Seaglass now has a bounded `p2p-networking` dogfood readiness profile for one local target: `local-iroh-two-peer-agent-rpc-no-relay`.

Current status: **supported-bounded** for the local two-peer iroh agent-RPC no-relay harness only. Broad P2P relay, NAT traversal, distributed execution, remote-peer deployment support, and public-production readiness remain unsupported.

Machine-readable checklist: [dogfood-p2p-networking-readiness.json](dogfood-p2p-networking-readiness.json).

## Required evidence families

The supported bounded profile requires captured harness artifacts checked by `scripts/check-dogfood-p2p-networking-harness.sh`. Default local dogfood, native RPC, VM app-HTTP, OMP browser-matrix, optional-expensive, and production boundary checks cannot satisfy these by themselves.

| Evidence family | Current status | Required evidence before promotion |
| --- | --- | --- |
| Two-peer positive path | ready | Bounded two-peer harness with peer identities, target boundary, direct/no-relay connection mode, request transcript, log, and clean shutdown status. |
| Malformed/unauthorized rejection | ready | Negative evidence proving malformed peer input fails closed with a clear rejected prerequisite. |
| Stale/missing evidence rejection | ready | Checker rejection of absent or stale summary/transcript/log artifacts before profile promotion. |
| Disconnect/timeout cleanup | ready | Failure evidence proving peer disconnect or timeout records the failure phase, cleans up endpoints, and cannot leave stale passable evidence. |
| Support boundary summary | ready | Operator-facing summary naming peer topology, relay/direct mode, transport path, fixture workflow, and evidence directory without claiming public-production or unlisted P2P modes. |

## Promotion rule

- `scripts/capture-dogfood-p2p-networking.sh --evidence-dir <dir>` captures fresh bounded two-peer evidence.
- `scripts/check-dogfood-p2p-networking-harness.sh --evidence-dir <dir>` validates the summary, transcript, log, positive path, negative paths, and support boundary.
- `SEAGLASS_P2P_NETWORKING_EVIDENCE_DIR=<dir> scripts/check-dogfood-readiness-profile.sh --profile p2p-networking` promotes only the bounded target after evidence exists.
- `scripts/dogfood-release-readiness.sh` passing still means internal dogfood readiness only.
- `native-rpc` passing means bounded local daemon/MCP/agent-session lifecycle only; it does not prove this P2P profile without the P2P evidence artifacts.
- `vm-app-matrix`, `browser-matrix`, and `optional-expensive` passing means optional dogfood evidence only; they do not prove P2P.
- `public-production` is a separate unsupported/fail-closed boundary and cannot be used as P2P evidence.
- The `p2p-networking` profile is `required_by_default=false`; a green default-local rail never implies P2P support.
