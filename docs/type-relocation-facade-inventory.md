# Seaglass Owner and Compatibility Facade Inventory

Production imports must name the defining crate, not a convenient compatibility
facade. The strict architecture guard audits nine production crates, including
`seaglass-pipeline`, `seaglass-viewmodel`, and `seaglass-web`. Run
`scripts/hooks/architecture-dependency-guard` locally, or build
`checks.x86_64-linux.architecture-dependency-guard` with Nix. Both rails run
`--check` for zero unallowlisted edges and `--check-selected` for the selected
ratchet. The guard also checks Cargo dependency roles and reviewed physical
declarations; it does not accept a package prefix as ownership proof.

| Compatibility path | Defining owner |
| --- | --- |
| `seaglass_types::flow` and UI actions/history/notifications | `seaglass_ui_model` for the matching UI models |
| `seaglass_types::registry::TransformationMetadata` | `seaglass_registry_model` for metadata; `seaglass_types` still owns its Polars execution traits |
| `seaglass_types::{dataframe_conversions,dataframe_helpers,shared_df,table_operations}` | `seaglass_dataframe_model` |
| `seaglass_types::pipeline::Position`, `InputSource`, editor facts and specs | `seaglass_kernel` |
| `seaglass_types::pipeline::{Node,Pipeline}` and its rich transformations and validation models | `seaglass_types` itself |

The former path-and-source-line facade checker, compatibility launcher, and
textual allowlist were retired: it treated physically owned pipeline models as
facade debt and reported false unallowlisted findings after legitimate owner
relocations. Do not reintroduce a blanket `pipeline` exception or a new
line-key baseline; review symbols through the strict architecture guard.

## Architecture guard owner correction (2026-10-02)

The architecture guard checks production dependencies in nine audited crates.
`--check` requires **zero unallowlisted edges** across the entire audit;
`--check-selected` independently enforces the reviewed limits and no-bypass
policy for selected edges but does not imply strict success on its own. The
Nix CI guard and local architecture hook run both flags. Physically-owned
classification uses reviewed declaration symbols, not a package or module
prefix: unknown nested paths and grouped members remain unallowlisted until
their defining owners are reviewed; wildcard imports never qualify. The
policy distinguishes:

- `seaglass-types` owns the rich pipeline and parsed/mapping/validation models
  it defines. Kernel `InputSource`, port/position/editor facts and runtime-state
  reexports are not owned by that path. Mixed `pipeline::*` imports and
  namespace aliases are not treated as evidence of ownership. The kernel
  `PipelineSpec` and `NodeSpec` are not replacements for the Polars-rich public
  `Pipeline` and `Node` identities.
- `seaglass-transformations` owns its actual registry operations, factories
  and execution functions, not metadata reexported from
  `seaglass-registry-model`. The mapping crate is a concrete Polars adapter;
  `seaglass-ui` is the Dioxus/browser rendering shell, while
  `seaglass-viewmodel` remains framework-independent.
- A broad package's production Cargo dependency is owner-owned only when it
  has at least one production import and **every** production import resolves
  to a physically owned path. An unused or mixed facade dependency remains
  unallowlisted. Cargo dev-dependencies and imports in test modules are
  test-only. The reviewed web/types limit of 142 and CLI/pipeline limit of 28
  are unchanged; actual reexports and backend shortcuts still fail the
  no-bypass rule.

The 2026-10-02 strict executable smoke found **zero unallowlisted
production edges**; each selected budget observed 0 against its unchanged
ceiling. Compatibility-only edges are internal to declared compatibility
facades, not permissions for shell callers to import their forwarded APIs.
