const CROSS_CUTTING_OWNER: &str = "cross-cutting";
const DEFAULT_LOCAL_SCOPE: &str = "default-local scoped rail";
const RELEASE_SCOPE: &str = "release-gate scoped rail";
const LIVE_SCOPE: &str = "live-service scoped rail";
const BROWSER_SCOPE: &str = "browser scoped rail";
const VISUAL_SCOPE: &str = "visual scoped rail";
const PROPERTY_SCOPE: &str = "property-stress scoped rail";
const NEGATIVE_SCOPE: &str = "fail-closed scoped rail";
const ADVISORY_SCOPE: &str = "advisory generated rail";
const DEFAULT_LOCAL_WARNING: &str =
    "Default-local rail: scoped local evidence, not full dogfood or release readiness.";
const RELEASE_WARNING: &str =
    "Release-readiness rail: may support dogfood readiness only for its named gate scope.";
const LIVE_WARNING: &str = "Live rail: requires explicit external service readiness and does not imply public production readiness.";
const BROWSER_WARNING: &str =
    "Browser rail: covers the named browser subset and does not imply full workspace readiness.";
const VISUAL_WARNING: &str =
    "Visual rail: covers visual-regression scope only and does not imply full browser readiness.";
const PROPERTY_WARNING: &str =
    "Property/stress rail: opt-in stress evidence, not default-local completion evidence.";
const NEGATIVE_WARNING: &str =
    "Fail-closed rail: negative coverage evidence, not a positive readiness claim.";
const ADVISORY_WARNING: &str = "Generated selection is advisory/scoped and must not be reported as full workspace, dogfood, public-production, or live-service readiness.";

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RailSelectionModel {
    pub generated_scope_warning: String,
    pub rails: Vec<RailSelectionFact>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RailSelectionFact {
    pub owner_area: String,
    pub rail_name: String,
    pub command: String,
    pub kind: String,
    pub default_local: bool,
    pub evidence_paths: Vec<String>,
    pub scope_label: String,
    pub scope_warning: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScopeDecision {
    label: &'static str,
    warning: &'static str,
}

pub(super) fn from_matrix(matrix: &super::parse::Matrix) -> RailSelectionModel {
    let mut rails = Vec::new();
    for area in &matrix.areas {
        for rail in &area.rails {
            rails.push(selection_fact(&area.name, rail));
        }
    }
    for rail in &matrix.cross_cutting_rails {
        rails.push(selection_fact(CROSS_CUTTING_OWNER, rail));
    }

    RailSelectionModel {
        generated_scope_warning: ADVISORY_WARNING.to_string(),
        rails,
    }
}

pub(super) fn rail_commands(model: &RailSelectionModel) -> Vec<String> {
    model
        .rails
        .iter()
        .map(|rail| rail.command.clone())
        .collect()
}

fn selection_fact(owner_area: &str, rail: &super::parse::Rail) -> RailSelectionFact {
    debug_assert!(!owner_area.is_empty());
    debug_assert!(!rail.name.is_empty());
    debug_assert!(!rail.command.is_empty());

    let scope = scope_decision(rail.default_local, &rail.kind);
    RailSelectionFact {
        owner_area: owner_area.to_string(),
        rail_name: rail.name.clone(),
        command: rail.command.clone(),
        kind: rail.kind.clone(),
        default_local: rail.default_local,
        evidence_paths: rail.evidence.clone(),
        scope_label: scope.label.to_string(),
        scope_warning: scope.warning.to_string(),
    }
}

fn scope_decision(default_local: bool, kind: &str) -> ScopeDecision {
    if default_local {
        return ScopeDecision {
            label: DEFAULT_LOCAL_SCOPE,
            warning: DEFAULT_LOCAL_WARNING,
        };
    }

    match kind {
        "release-readiness" => ScopeDecision {
            label: RELEASE_SCOPE,
            warning: RELEASE_WARNING,
        },
        "live" => ScopeDecision {
            label: LIVE_SCOPE,
            warning: LIVE_WARNING,
        },
        "browser" => ScopeDecision {
            label: BROWSER_SCOPE,
            warning: BROWSER_WARNING,
        },
        "visual" => ScopeDecision {
            label: VISUAL_SCOPE,
            warning: VISUAL_WARNING,
        },
        "property-stress" => ScopeDecision {
            label: PROPERTY_SCOPE,
            warning: PROPERTY_WARNING,
        },
        "negative" => ScopeDecision {
            label: NEGATIVE_SCOPE,
            warning: NEGATIVE_WARNING,
        },
        _ => ScopeDecision {
            label: ADVISORY_SCOPE,
            warning: ADVISORY_WARNING,
        },
    }
}
