#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::renamed_imports,
        tigerstyle::path_segment_repetition,
        tigerstyle::assertion_density,
        tigerstyle::ambiguous_params,
        tigerstyle::borrowed_argument_types,
        tigerstyle::usize_in_public_api,
        tigerstyle::numeric_units,
        tigerstyle::bool_naming,
        reason = "script-tool checker modules preserve repo rail names and data-shape APIs during Tiger Style rollout"
    )
)]
#[cfg(test)]
pub(crate) fn assert_source_file_path(path: &str) {
    debug_assert!(path.ends_with(".rs"));
}

pub mod advisory {
    pub mod review;
}
pub use advisory::review as advisory_review;

pub mod architecture {
    pub mod dependency_guard;
    pub mod services_retirement;
    pub mod validation_core_boundary;
    pub mod registry {
        pub mod connectors {
            pub mod boundary;
        }
    }
    pub mod viewmodel {
        pub mod polars {
            pub mod boundary;
        }
    }
}

pub mod benchmark {
    pub mod scale {
        pub mod core;
        pub mod shell;
    }
}

pub mod dogfood {
    pub(crate) const CLI_INPUT: &str = "name\nalice\nbob\n";
    pub(crate) const CLI_PIPELINE: &str = r#"{
  io = {
    delimiter = ",", has_header = true,
    input_files = ["input.csv"], input_format = "csv",
    output_file = "output.csv", output_format = "csv"
  },
  metadata = {
    author = "dogfood", created_at = "2025-01-01T00:00:00Z",
    description = "generated CLI contract fixture"
  },
  pipeline = [{
    id = "node_1", input_source = "Original", name = "uppercase",
    transformations = [{
      column = "name", description = "uppercase", enabled = true,
      index = 0, type = "UpperCase"
    }]
  }],
  version = "0.1.0"
}"#;
    pub mod vm {
        pub mod app {
            pub mod matrix;
        }
    }
}
pub mod browser {
    pub mod e2e {
        pub mod scheduling;
    }
}
pub mod cairn {
    pub mod omission {
        pub mod prevention;
    }
    pub mod policy {
        pub mod cli {
            pub mod compatibility;
        }
    }
    pub mod sync {
        pub mod archive {
            pub mod hygiene;
        }
    }
}
pub use cairn::omission::prevention as cairn_omission_prevention;
pub use cairn::policy::cli::compatibility as cairn_policy_cli_compatibility;
pub use cairn::sync::archive::hygiene as cairn_sync_archive_hygiene;
#[path = "changed/test/selection.rs"]
pub mod changed_test_selection;
#[path = "checked/view.rs"]
pub mod checked_view;
#[path = "clean/head/verification/checkpoint.rs"]
pub mod clean_head_verification_checkpoint;
pub mod command;
#[path = "component/purity.rs"]
pub mod component_purity;
#[path = "connector/catalog/checks.rs"]
pub mod connector_catalog_checks;
#[path = "connector/production/evidence/assembler.rs"]
pub mod connector_production_evidence_assembler;
#[path = "connector/promotion/boundary/checks.rs"]
pub mod connector_promotion_boundary_checks;
#[path = "connector/promotion/cairn/template.rs"]
pub mod connector_promotion_cairn_template;
#[path = "connector/promotion/evidence/checks.rs"]
pub mod connector_promotion_evidence_checks;
#[path = "connector/readiness/domains.rs"]
pub mod connector_readiness_domains;
#[path = "connector/readiness/matrix/sections.rs"]
pub mod connector_readiness_matrix_sections;
#[path = "connector/readiness/summary/checks.rs"]
pub mod connector_readiness_summary_checks;
#[path = "connector/script/checks.rs"]
pub mod connector_script_checks;
#[path = "connector/sink/contracts.rs"]
pub mod connector_sink_contracts;
#[path = "connector/support/artifacts.rs"]
pub mod connector_support_artifacts;
pub mod css {
    pub mod assets;
}
pub mod coverage {
    pub mod ratchet;
}
#[path = "dogfood/browser/matrix.rs"]
pub mod dogfood_browser_matrix;
#[path = "dogfood/browser/visual/editor.rs"]
pub mod dogfood_browser_visual_editor;
#[path = "dogfood/cache/regression.rs"]
pub mod dogfood_cache_regression;
#[path = "dogfood/file/format/matrix.rs"]
pub mod dogfood_file_format_matrix;
#[path = "dogfood/native/cli/subcommands.rs"]
pub mod dogfood_native_cli_subcommands;
#[path = "dogfood/native/rpc.rs"]
pub mod dogfood_native_rpc;
#[path = "dogfood/optional/expensive.rs"]
pub mod dogfood_optional_expensive;
#[path = "dogfood/p2p/networking/boundary.rs"]
pub mod dogfood_p2p_networking_boundary;
#[path = "dogfood/p2p/networking/harness.rs"]
pub mod dogfood_p2p_networking_harness;
#[path = "dogfood/public/production/boundary.rs"]
pub mod dogfood_public_production_boundary;
#[path = "dogfood/readiness/profile.rs"]
pub mod dogfood_readiness_profile;
#[path = "dogfood/release/readiness.rs"]
pub mod dogfood_release_readiness;
#[path = "dogfood/supported/surface.rs"]
pub mod dogfood_supported_surface;
#[path = "dogfood/ui/accessibility/keyboard.rs"]
pub mod dogfood_ui_accessibility_keyboard;
#[path = "dogfood/ui/journey/matrix.rs"]
pub mod dogfood_ui_journey_matrix;
#[path = "dogfood/ui/negative/fail/closed.rs"]
pub mod dogfood_ui_negative_fail_closed;
#[path = "dogfood/ui/parity/smoke.rs"]
pub mod dogfood_ui_parity_smoke;
#[path = "dogfood/ui/persistence/migration.rs"]
pub mod dogfood_ui_persistence_migration;
#[path = "full/test/harness/matrix.rs"]
pub mod full_test_harness_matrix;
#[path = "generated/artifacts.rs"]
pub mod generated_artifacts;
pub mod inventory;
#[path = "live/external/integration/gates.rs"]
pub mod live_external_integration_gates;
pub mod markers;
pub mod openspec {
    pub mod lifecycle;
}
#[path = "nickel/facade/imports.rs"]
pub mod nickel_facade_imports;
pub mod octet {
    pub mod policy;
    pub mod precommit {
        pub mod rails;
    }
}
#[path = "output/path/authority.rs"]
pub mod output_path_authority;
pub mod paths;
#[path = "postgres/nix/container/live/smoke.rs"]
pub mod postgres_nix_container_live_smoke;
#[path = "public/production/readiness/views.rs"]
pub mod public_production_readiness_views;
#[path = "readiness/boundary/contracts.rs"]
pub mod readiness_boundary_contracts;
pub mod rail {
    pub mod owner_partition;
    pub mod polars {
        pub mod feature {
            pub mod donor;
        }
    }
}
pub mod redaction;
pub mod repository {
    pub mod hosting {
        mod traceability;
    }
}
#[path = "release/readiness/boundary/docs.rs"]
pub mod release_readiness_boundary_docs;
#[path = "repo/script/wrappers.rs"]
pub mod repo_script_wrappers;

pub mod script_wrapper_policy_owner {
    pub use crate::repo_script_wrappers::policy::{
        classify_exit, ExitDecision, ExitFailure, ExitReason, ExitRequest, PolicyError,
        GENERAL_FAILURE_EXIT_CODE, SUCCESS_EXIT_CODE, USAGE_EXIT_CODE,
    };
}

pub mod retry {
    pub mod flake {
        pub mod budget;
    }
}
#[path = "review/evidence/hygiene.rs"]
pub mod review_evidence_hygiene;
#[path = "steel/comparison/readiness.rs"]
pub mod steel_comparison_readiness;
pub mod stress {
    pub mod property {
        pub mod coverage;
    }
}
pub mod synthetic {
    pub mod data {
        pub mod generator;
    }
    pub mod owner {
        pub mod boundary;
    }
    pub mod readiness {
        pub mod evidence;
    }
}
pub mod test {
    pub mod harness {
        pub mod failure {
            pub mod bundles;
        }
        pub mod timing {
            pub mod profiler;
        }
        pub mod wait_guard;
    }
}
pub mod testid;
pub mod transcript {
    pub mod grammar;
    pub mod runner;
}
pub mod ui {
    pub mod visual {
        pub mod region {
            pub mod regression;
        }
    }
}
pub mod visual {
    pub mod regression {
        pub mod default {
            pub mod rail;
        }
        pub mod ergonomics;
    }
}
pub mod wasm {
    pub mod supported;
    pub mod shell {
        pub mod harness;
    }
    pub mod time;
}

#[cfg(test)]
mod kache_source_contract_tests {
    const KACHE_CONTRACT: &str = include_str!("../../nix/kache-unit2nix-contract.nix");
    const RELEASE_SOURCE: &str = include_str!("../../nix/onix-core-release-source.nix");
    const SOURCE_CLASSIFIER: &str = include_str!("../../nix/onix-core-source.nix");

    const REVIEWED_REVISION: &str = "ae895854eb049ff152d3f1b96cb90a5fa45c3ec6";
    const REVIEWED_REMOTE: &str = "https://github.com/onixcomputer/onix-core.git";

    // The positive contract keeps release and explicit development source modes distinct.
    // r[verify repository-builds.immutable-onix-core-kache-source]
    // r[verify repository-builds.immutable-onix-core-kache-source.scenario.accepted]
    // r[verify repository-builds.immutable-onix-core-kache-source.scenario.development]
    #[test]
    fn kache_source_contract_keeps_accepted_sources_explicit() {
        assert!(RELEASE_SOURCE.contains(REVIEWED_REMOTE));
        assert!(RELEASE_SOURCE.contains(REVIEWED_REVISION));
        assert!(SOURCE_CLASSIFIER.contains("releaseAllowed = mode == releaseMode && exactGitRef"));
        assert!(SOURCE_CLASSIFIER.contains("developmentAllowed = explicitDevelopmentPath"));
        assert!(KACHE_CONTRACT.contains("assert developmentPathSource.developmentAllowed"));
    }

    // The negative contract rejects ambient defaults, floating revisions, and identity mismatch.
    // r[verify repository-builds.immutable-onix-core-kache-source.scenario.local-default]
    // r[verify repository-builds.immutable-onix-core-kache-source.scenario.mismatch]
    #[test]
    fn kache_source_contract_rejects_implicit_or_mismatched_sources() {
        assert!(KACHE_CONTRACT.contains("assert !missingSource.success"));
        assert!(KACHE_CONTRACT.contains("assert !floatingSource.allowed"));
        assert!(KACHE_CONTRACT.contains("assert !releasePathSource.allowed"));
        assert!(KACHE_CONTRACT.contains("assert !mismatchedSource.allowed"));
        assert!(KACHE_CONTRACT.contains("cache directory is not writable"));
    }
}
