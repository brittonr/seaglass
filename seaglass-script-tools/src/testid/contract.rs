const GENERAL_FAILURE_EXIT_CODE: u8 = 1;
const LINE_NUMBER_OFFSET: usize = 1;
const PREFIX_SUFFIX_SEPARATOR: char = '-';
const DATA_TESTID_KEY: &str = "\"data-testid\"";
const TESTID_SOME_KEY: &str = "testid: Some";
const TEST_ID_ARG_KEY: &str = "test_id:";
const MENU_ID_ARG_KEY: &str = "menu_id:";
const MENU_BUTTON_TEMPLATE: &str = "{menu_id}-menu";
const MENU_DROPDOWN_TEMPLATE: &str = "{menu}-menu-dropdown";
const DOCK_TAB_GENERATOR_TOKEN: &str = "format!(\"{}-tab\"";
const DOCK_TAB_GENERATOR: &str = "dock-panel-tab-generator";
const DECLARATION_CAPACITY: usize = 256;
const REFERENCE_CAPACITY: usize = 128;
const FRAGILE_CAPACITY: usize = 8;
const REPORT_LINE_CAPACITY: usize = 512;
const REGISTRY_CAPACITY: usize = 64;
const UI_SOURCE_DIRS: &[&str] = &["seaglass-web/src", "seaglass-ui/src"];
const HARNESS_TEST_DIRS: &[&str] = &["seaglass-test-harness/tests"];
const HARNESS_HELPER_FILES: &[&str] = &["seaglass-test-harness/src/test_setup.rs"];
const RUST_EXTENSION: &str = "rs";
const SCRIPT_SUCCESS_LINE: &str = "test-id contract rail passed";
const HARNESS_CONTRACT_FIXTURE_SUFFIXES: &[&str] = &["_unit.rs", "_contract.rs"];
const HARNESS_CONTRACT_FIXTURE_PATHS: &[&str] = &[
    "seaglass-test-harness/tests/abplive.rs",
    "seaglass-test-harness/tests/canary.rs",
    "seaglass-test-harness/tests/common/mod.rs",
    "seaglass-test-harness/tests/resetstateunit.rs",
];
/// Directories whose files exercise the harness itself (MockDriver fixtures),
/// so their selector arguments are not references to application test IDs.
const HARNESS_CONTRACT_FIXTURE_DIRS: &[&str] = &["seaglass-test-harness/tests/harnessunit/"];

const TEST_ID_METHODS: &[&str] = &[
    "click_by_test_id",
    "wait_and_click_by_test_id",
    "wait_for_test_id",
    "fill_input",
    "text_by_test_id",
    "is_visible",
    "assert_test_id_visible",
    "assert_text_in_test_id_contains",
    "element_center_by_test_id",
    "element_attribute",
];

const SELECTOR_METHODS: &[&str] = &[
    "wait_for_selector",
    "wait_for_selector_absent",
    "scoped_text",
    "assert_scoped_text_contains",
    "click_by_first_matching",
    "element_center_by_first_matching",
];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceLocation {
    pub path: String,
    pub line: usize,
}

impl SourceLocation {
    pub fn new(path: impl Into<String>, line: usize) -> Self {
        Self {
            path: path.into(),
            line,
        }
    }

    fn display(&self) -> String {
        format!("{}:{}", self.path, self.line)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SelectorPattern {
    Exact(String),
    Prefix(String),
}

impl SelectorPattern {
    pub fn exact(id: impl Into<String>) -> Self {
        Self::Exact(id.into())
    }

    pub fn prefix(prefix: impl Into<String>) -> Self {
        Self::Prefix(prefix.into())
    }

    fn label(&self) -> String {
        match self {
            Self::Exact(id) => id.clone(),
            Self::Prefix(prefix) => format!("{prefix}*"),
        }
    }

    fn matches_exact_id(&self, id: &str) -> bool {
        match self {
            Self::Exact(candidate) => candidate == id,
            Self::Prefix(prefix) => id.starts_with(prefix),
        }
    }

    fn key(&self) -> String {
        match self {
            Self::Exact(id) => format!("exact:{id}"),
            Self::Prefix(prefix) => format!("prefix:{prefix}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclarationRequirement {
    Exact,
    Prefix,
    Generated(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredSelector {
    pub pattern: SelectorPattern,
    pub owner: String,
    pub purpose: String,
    pub declaration: DeclarationRequirement,
}

impl RegisteredSelector {
    pub fn exact(
        id: impl Into<String>,
        owner: impl Into<String>,
        purpose: impl Into<String>,
        declaration: DeclarationRequirement,
    ) -> Self {
        Self {
            pattern: SelectorPattern::exact(id),
            owner: owner.into(),
            purpose: purpose.into(),
            declaration,
        }
    }

    pub fn prefix(
        prefix: impl Into<String>,
        owner: impl Into<String>,
        purpose: impl Into<String>,
    ) -> Self {
        Self {
            pattern: SelectorPattern::prefix(prefix),
            owner: owner.into(),
            purpose: purpose.into(),
            declaration: DeclarationRequirement::Prefix,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceDeclaration {
    Exact {
        id: String,
        location: SourceLocation,
    },
    Prefix {
        prefix: String,
        location: SourceLocation,
    },
    Generator {
        name: String,
        location: SourceLocation,
    },
}

impl SourceDeclaration {
    pub fn exact(id: impl Into<String>, location: SourceLocation) -> Self {
        Self::Exact {
            id: id.into(),
            location,
        }
    }

    pub fn prefix(prefix: impl Into<String>, location: SourceLocation) -> Self {
        Self::Prefix {
            prefix: prefix.into(),
            location,
        }
    }

    pub fn generator(name: impl Into<String>, location: SourceLocation) -> Self {
        Self::Generator {
            name: name.into(),
            location,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestReference {
    pub pattern: SelectorPattern,
    pub use_kind: String,
    pub location: SourceLocation,
}

impl TestReference {
    pub fn new(
        pattern: SelectorPattern,
        use_kind: impl Into<String>,
        location: SourceLocation,
    ) -> Self {
        Self {
            pattern,
            use_kind: use_kind.into(),
            location,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FragileSelectorUse {
    pub selector: String,
    pub text: String,
    pub use_kind: String,
    pub location: SourceLocation,
}

impl FragileSelectorUse {
    pub fn new(
        selector: impl Into<String>,
        text: impl Into<String>,
        use_kind: impl Into<String>,
        location: SourceLocation,
    ) -> Self {
        Self {
            selector: selector.into(),
            text: text.into(),
            use_kind: use_kind.into(),
            location,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FragileSelectorAllowance {
    pub path: String,
    pub text: String,
    pub owner: String,
    pub rationale: String,
}

impl FragileSelectorAllowance {
    pub fn new(
        path: impl Into<String>,
        text: impl Into<String>,
        owner: impl Into<String>,
        rationale: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            text: text.into(),
            owner: owner.into(),
            rationale: rationale.into(),
        }
    }

    fn matches(&self, fragile: &FragileSelectorUse) -> bool {
        self.path == fragile.location.path && self.text == fragile.text
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContractFacts {
    pub declarations: Vec<SourceDeclaration>,
    pub references: Vec<TestReference>,
    pub fragile_selectors: Vec<FragileSelectorUse>,
}

impl ContractFacts {
    pub fn empty() -> Self {
        Self::default()
    }

    fn extend(&mut self, other: Self) {
        self.declarations.extend(other.declarations);
        self.references.extend(other.references);
        self.fragile_selectors.extend(other.fragile_selectors);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContractIssue {
    DuplicateRegistryEntry {
        selector: String,
    },
    AmbiguousRegistryPattern {
        selector: String,
        overlaps: String,
    },
    MalformedRegistrySelector {
        selector: String,
    },
    MalformedSourceDeclaration {
        selector: String,
        location: SourceLocation,
    },
    MissingDeclaration {
        selector: String,
        owner: String,
        expected: String,
    },
    DuplicateDeclaration {
        selector: String,
        locations: Vec<SourceLocation>,
    },
    StaleReference {
        selector: String,
        use_kind: String,
        location: SourceLocation,
    },
    FragileSelector {
        selector: String,
        text: String,
        location: SourceLocation,
    },
}

impl ContractIssue {
    pub fn render(&self) -> String {
        match self {
            Self::DuplicateRegistryEntry { selector } => {
                format!("duplicate registry entry for {selector}")
            }
            Self::AmbiguousRegistryPattern { selector, overlaps } => {
                format!("ambiguous registry selector {selector} overlaps {overlaps}")
            }
            Self::MalformedRegistrySelector { selector } => {
                format!("malformed registry selector {selector}; expected kebab-case")
            }
            Self::MalformedSourceDeclaration { selector, location } => format!(
                "malformed data-testid declaration {selector} at {}; expected kebab-case",
                location.display()
            ),
            Self::MissingDeclaration {
                selector,
                owner,
                expected,
            } => format!(
                "registered selector {selector} owned by {owner} is missing source declaration {expected}"
            ),
            Self::DuplicateDeclaration {
                selector,
                locations,
            } => {
                let rendered = locations
                    .iter()
                    .map(SourceLocation::display)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("registered selector {selector} is declared more than once: {rendered}")
            }
            Self::StaleReference {
                selector,
                use_kind,
                location,
            } => format!(
                "{use_kind} references unknown data-testid {selector} at {}",
                location.display()
            ),
            Self::FragileSelector {
                selector,
                text,
                location,
            } => format!(
                "click_by_text uses fragile selector {selector:?} with text {text:?} at {}; use a registered data-testid or add owner rationale",
                location.display()
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractReport {
    pub registered_exact: usize,
    pub registered_prefix: usize,
    pub source_declarations: usize,
    pub test_references: usize,
    pub fragile_selectors: usize,
    pub allowed_fragile_selectors: usize,
    pub issues: Vec<ContractIssue>,
}

impl ContractReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceRole {
    UiSource,
    HarnessSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub text: String,
    pub role: SourceRole,
}

impl SourceFile {
    pub fn new(path: impl Into<String>, text: impl Into<String>, role: SourceRole) -> Self {
        Self {
            path: path.into(),
            text: text.into(),
            role,
        }
    }
}

struct ExactSeed {
    id: &'static str,
    owner: &'static str,
    purpose: &'static str,
    declaration: DeclarationSeed,
}

struct PrefixSeed {
    prefix: &'static str,
    owner: &'static str,
    purpose: &'static str,
}

enum DeclarationSeed {
    Exact,
    Generated(&'static str),
}

const EXACT_REGISTRY: &[ExactSeed] = &[
    ExactSeed {
        id: "app-root",
        owner: "web-shell",
        purpose: "browser readiness anchor",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "file-menu",
        owner: "web-menu",
        purpose: "top-level File menu trigger",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "edit-menu",
        owner: "web-menu",
        purpose: "top-level Edit menu trigger",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "file-menu-dropdown",
        owner: "web-menu",
        purpose: "File menu dropdown container",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "edit-menu-dropdown",
        owner: "web-menu",
        purpose: "Edit menu dropdown container",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "save-pipeline-button",
        owner: "web-menu",
        purpose: "Save pipeline menu item",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "export-nickel-button",
        owner: "web-menu",
        purpose: "Nickel export menu item",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "export-json-button",
        owner: "web-menu",
        purpose: "JSON export menu item",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "open-pipeline-input",
        owner: "web-menu",
        purpose: "pipeline import file input",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "edit-menu-undo",
        owner: "web-menu",
        purpose: "Undo menu item",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "edit-menu-redo",
        owner: "web-menu",
        purpose: "Redo menu item",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "edit-copy-table-tsv",
        owner: "web-menu",
        purpose: "copy table menu item",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "main-content-tab",
        owner: "docking-layout",
        purpose: "Data Table dock tab",
        declaration: DeclarationSeed::Generated(DOCK_TAB_GENERATOR),
    },
    ExactSeed {
        id: "flow-view-tab",
        owner: "docking-layout",
        purpose: "Flow View dock tab",
        declaration: DeclarationSeed::Generated(DOCK_TAB_GENERATOR),
    },
    ExactSeed {
        id: "nodes-panel-tab",
        owner: "docking-layout",
        purpose: "Nodes dock tab",
        declaration: DeclarationSeed::Generated(DOCK_TAB_GENERATOR),
    },
    ExactSeed {
        id: "transformations-panel-tab",
        owner: "docking-layout",
        purpose: "Transformations dock tab",
        declaration: DeclarationSeed::Generated(DOCK_TAB_GENERATOR),
    },
    ExactSeed {
        id: "validation-rules-panel-tab",
        owner: "docking-layout",
        purpose: "Validation Rules dock tab",
        declaration: DeclarationSeed::Generated(DOCK_TAB_GENERATOR),
    },
    ExactSeed {
        id: "validation-results-panel-tab",
        owner: "docking-layout",
        purpose: "Validation Results dock tab",
        declaration: DeclarationSeed::Generated(DOCK_TAB_GENERATOR),
    },
    ExactSeed {
        id: "nickel-preview-tab",
        owner: "docking-layout",
        purpose: "Nickel Source dock tab",
        declaration: DeclarationSeed::Generated(DOCK_TAB_GENERATOR),
    },
    ExactSeed {
        id: "config-panel-tab",
        owner: "docking-layout",
        purpose: "Configuration dock tab",
        declaration: DeclarationSeed::Generated(DOCK_TAB_GENERATOR),
    },
    ExactSeed {
        id: "apply-button",
        owner: "transformation-list",
        purpose: "primary transformation apply action",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "columns-tab",
        owner: "transformation-list",
        purpose: "Column management mode tab",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "column-management-tab",
        owner: "transformation-list",
        purpose: "Column management tab content",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "transform-remove-button",
        owner: "transformation-list",
        purpose: "remove transformation action",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "transform-type-select",
        owner: "transformation-list",
        purpose: "transformation type selector",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "transform-column-select",
        owner: "transformation-list",
        purpose: "transformation column selector",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "flow-canvas",
        owner: "flow-canvas",
        purpose: "flow canvas interaction surface",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "flow-run-pipeline",
        owner: "flow-canvas",
        purpose: "flow pipeline run button",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "flow-zoom-fit",
        owner: "flow-canvas",
        purpose: "fit flow viewport control",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "execution-status-text",
        owner: "flow-canvas",
        purpose: "pipeline execution status label",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "command-palette",
        owner: "command-palette",
        purpose: "command palette container",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "command-palette-input",
        owner: "command-palette",
        purpose: "command palette search input",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "validation-panel",
        owner: "validation-results",
        purpose: "validation results panel",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "validation-apply-button",
        owner: "validation-rules",
        purpose: "validation apply action",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "data-table",
        owner: "data-table",
        purpose: "data table region",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "row-count-display",
        owner: "data-table",
        purpose: "row count status",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "col-count-display",
        owner: "data-table",
        purpose: "column count status",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "status-bar",
        owner: "status-bar",
        purpose: "global status bar region",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "node-selector",
        owner: "node-selector",
        purpose: "node selector control",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "file-picker-input",
        owner: "file-picker",
        purpose: "file picker upload input",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "file-picker-error",
        owner: "file-picker",
        purpose: "file picker import error message",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "agent-panel",
        owner: "agent-panel",
        purpose: "agent session panel",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "agent-preview-button",
        owner: "agent-panel",
        purpose: "preview agent command changes",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "agent-apply-button",
        owner: "agent-panel",
        purpose: "apply agent command changes",
        declaration: DeclarationSeed::Exact,
    },
    ExactSeed {
        id: "agent-trust-read-only",
        owner: "agent-panel",
        purpose: "agent read-only trust mode",
        declaration: DeclarationSeed::Exact,
    },
];

const PREFIX_REGISTRY: &[PrefixSeed] = &[
    PrefixSeed {
        prefix: "command-palette-item-",
        owner: "command-palette",
        purpose: "command palette result rows",
    },
    PrefixSeed {
        prefix: "context-menu-",
        owner: "flow-canvas",
        purpose: "canvas context menu actions",
    },
    PrefixSeed {
        prefix: "flow-node-",
        owner: "flow-canvas",
        purpose: "flow graph nodes",
    },
    PrefixSeed {
        prefix: "flow-edge-",
        owner: "flow-canvas",
        purpose: "flow graph edges",
    },
    PrefixSeed {
        prefix: "node-card-",
        owner: "node-list",
        purpose: "node cards",
    },
    PrefixSeed {
        prefix: "table-row-",
        owner: "data-table",
        purpose: "data table rows",
    },
    PrefixSeed {
        prefix: "table-header-",
        owner: "data-table",
        purpose: "data table sortable headers",
    },
    PrefixSeed {
        prefix: "column-type-trigger-",
        owner: "data-table",
        purpose: "column type conversion triggers",
    },
    PrefixSeed {
        prefix: "type-conversion-menu-",
        owner: "data-table",
        purpose: "column type conversion menus",
    },
    PrefixSeed {
        prefix: "type-conversion-option-",
        owner: "data-table",
        purpose: "column type conversion choices",
    },
    PrefixSeed {
        prefix: "type-conversion-format-",
        owner: "data-table",
        purpose: "date/time conversion format inputs",
    },
];

pub fn default_registry() -> Vec<RegisteredSelector> {
    let mut registry = Vec::with_capacity(REGISTRY_CAPACITY);
    for seed in EXACT_REGISTRY {
        let declaration = match seed.declaration {
            DeclarationSeed::Exact => DeclarationRequirement::Exact,
            DeclarationSeed::Generated(generator) => {
                DeclarationRequirement::Generated(generator.to_owned())
            }
        };
        registry.push(RegisteredSelector::exact(
            seed.id,
            seed.owner,
            seed.purpose,
            declaration,
        ));
    }
    for seed in PREFIX_REGISTRY {
        registry.push(RegisteredSelector::prefix(
            seed.prefix,
            seed.owner,
            seed.purpose,
        ));
    }
    registry
}

pub fn default_fragile_allowances() -> Vec<FragileSelectorAllowance> {
    vec![
        FragileSelectorAllowance::new(
            "seaglass-test-harness/src/test_setup.rs",
            "Flow View",
            "seaglass-test-harness",
            "Fallback content oracle while legacy layouts may expose the Flow View tab before the generated test ID is mounted.",
        ),
        FragileSelectorAllowance::new(
            "seaglass-test-harness/src/test_setup.rs",
            "Flow",
            "seaglass-test-harness",
            "Fallback content oracle while legacy layouts may expose only a shortened Flow tab label.",
        ),
        FragileSelectorAllowance::new(
            "seaglass-test-harness/tests/truee2edemo/part01.rs",
            "Data Table",
            "seaglass-test-harness",
            "Fallback content oracle while legacy layouts may expose the Data Table tab before the generated test ID is mounted.",
        ),
    ]
}

pub fn validate_contract(
    registry: &[RegisteredSelector],
    facts: &ContractFacts,
    fragile_allowances: &[FragileSelectorAllowance],
) -> ContractReport {
    let mut issues = Vec::new();
    validate_registry(registry, &mut issues);
    validate_source_declarations(registry, facts, &mut issues);
    validate_test_references(registry, facts, &mut issues);
    validate_fragile_selectors(facts, fragile_allowances, &mut issues);

    let registered_exact = registry
        .iter()
        .filter(|entry| matches!(entry.pattern, SelectorPattern::Exact(_)))
        .count();
    let registered_prefix = registry
        .iter()
        .filter(|entry| matches!(entry.pattern, SelectorPattern::Prefix(_)))
        .count();

    ContractReport {
        registered_exact,
        registered_prefix,
        source_declarations: facts.declarations.len(),
        test_references: facts.references.len(),
        fragile_selectors: facts.fragile_selectors.len(),
        allowed_fragile_selectors: fragile_allowances.len(),
        issues,
    }
}

fn validate_registry(registry: &[RegisteredSelector], issues: &mut Vec<ContractIssue>) {
    let mut seen = std::collections::BTreeSet::new();
    let mut prefixes = Vec::new();
    for entry in registry {
        let key = entry.pattern.key();
        if !seen.insert(key) {
            issues.push(ContractIssue::DuplicateRegistryEntry {
                selector: entry.pattern.label(),
            });
        }
        if !is_valid_pattern(&entry.pattern) {
            issues.push(ContractIssue::MalformedRegistrySelector {
                selector: entry.pattern.label(),
            });
        }
        if let SelectorPattern::Prefix(prefix) = &entry.pattern {
            prefixes.push(prefix.clone());
        }
    }
    validate_prefix_ambiguity(&prefixes, issues);
}

fn validate_prefix_ambiguity(prefixes: &[String], issues: &mut Vec<ContractIssue>) {
    for (left_index, left) in prefixes.iter().enumerate() {
        for right in prefixes
            .iter()
            .skip(left_index.saturating_add(LINE_NUMBER_OFFSET))
        {
            if !prefixes_overlap(left, right) {
                continue;
            }
            issues.push(ContractIssue::AmbiguousRegistryPattern {
                selector: format!("{left}*"),
                overlaps: format!("{right}*"),
            });
        }
    }
}

fn prefixes_overlap(left: &str, right: &str) -> bool {
    left.starts_with(right) || right.starts_with(left)
}

fn validate_source_declarations(
    registry: &[RegisteredSelector],
    facts: &ContractFacts,
    issues: &mut Vec<ContractIssue>,
) {
    let mut exact_declarations: std::collections::BTreeMap<String, Vec<SourceLocation>> =
        std::collections::BTreeMap::new();
    let mut prefix_declarations = std::collections::BTreeSet::new();
    let mut generators = std::collections::BTreeSet::new();

    for declaration in &facts.declarations {
        match declaration {
            SourceDeclaration::Exact { id, location } => {
                if !is_valid_test_id(id) {
                    issues.push(ContractIssue::MalformedSourceDeclaration {
                        selector: id.clone(),
                        location: location.clone(),
                    });
                }
                exact_declarations
                    .entry(id.clone())
                    .or_default()
                    .push(location.clone());
            }
            SourceDeclaration::Prefix { prefix, .. } => {
                prefix_declarations.insert(prefix.clone());
            }
            SourceDeclaration::Generator { name, .. } => {
                generators.insert(name.clone());
            }
        }
    }

    for entry in registry {
        match (&entry.pattern, &entry.declaration) {
            (SelectorPattern::Exact(id), DeclarationRequirement::Exact) => {
                match exact_declarations.get(id) {
                    Some(locations) if locations.len() > LINE_NUMBER_OFFSET => {
                        issues.push(ContractIssue::DuplicateDeclaration {
                            selector: id.clone(),
                            locations: locations.clone(),
                        });
                    }
                    Some(_) => {}
                    None => issues.push(ContractIssue::MissingDeclaration {
                        selector: id.clone(),
                        owner: entry.owner.clone(),
                        expected: "exact data-testid".to_owned(),
                    }),
                }
            }
            (SelectorPattern::Prefix(prefix), DeclarationRequirement::Prefix) => {
                if !prefix_declarations.contains(prefix) {
                    issues.push(ContractIssue::MissingDeclaration {
                        selector: format!("{prefix}*"),
                        owner: entry.owner.clone(),
                        expected: "dynamic data-testid prefix".to_owned(),
                    });
                }
            }
            (SelectorPattern::Exact(id), DeclarationRequirement::Generated(generator)) => {
                if !generators.contains(generator) {
                    issues.push(ContractIssue::MissingDeclaration {
                        selector: id.clone(),
                        owner: entry.owner.clone(),
                        expected: format!("generated selector source {generator}"),
                    });
                }
            }
            (SelectorPattern::Prefix(prefix), DeclarationRequirement::Generated(generator)) => {
                if !generators.contains(generator) {
                    issues.push(ContractIssue::MissingDeclaration {
                        selector: format!("{prefix}*"),
                        owner: entry.owner.clone(),
                        expected: format!("generated selector source {generator}"),
                    });
                }
            }
            (SelectorPattern::Exact(id), DeclarationRequirement::Prefix) => {
                issues.push(ContractIssue::MissingDeclaration {
                    selector: id.clone(),
                    owner: entry.owner.clone(),
                    expected: "exact registry entry cannot use prefix declaration".to_owned(),
                });
            }
            (SelectorPattern::Prefix(prefix), DeclarationRequirement::Exact) => {
                issues.push(ContractIssue::MissingDeclaration {
                    selector: format!("{prefix}*"),
                    owner: entry.owner.clone(),
                    expected: "prefix registry entry cannot use exact declaration".to_owned(),
                });
            }
        }
    }
}

fn validate_test_references(
    registry: &[RegisteredSelector],
    facts: &ContractFacts,
    issues: &mut Vec<ContractIssue>,
) {
    for reference in &facts.references {
        if !registry_matches_reference(registry, &reference.pattern) {
            issues.push(ContractIssue::StaleReference {
                selector: reference.pattern.label(),
                use_kind: reference.use_kind.clone(),
                location: reference.location.clone(),
            });
        }
    }
}

fn validate_fragile_selectors(
    facts: &ContractFacts,
    fragile_allowances: &[FragileSelectorAllowance],
    issues: &mut Vec<ContractIssue>,
) {
    for fragile in &facts.fragile_selectors {
        let allowed = fragile_allowances
            .iter()
            .any(|allowance| allowance.matches(fragile));
        if !allowed {
            issues.push(ContractIssue::FragileSelector {
                selector: fragile.selector.clone(),
                text: fragile.text.clone(),
                location: fragile.location.clone(),
            });
        }
    }
}

fn registry_matches_reference(
    registry: &[RegisteredSelector],
    reference: &SelectorPattern,
) -> bool {
    match reference {
        SelectorPattern::Exact(id) => registry
            .iter()
            .any(|entry| entry.pattern.matches_exact_id(id)),
        SelectorPattern::Prefix(prefix) => registry.iter().any(|entry| match &entry.pattern {
            SelectorPattern::Prefix(registered) => registered == prefix,
            SelectorPattern::Exact(id) => id.starts_with(prefix),
        }),
    }
}

fn is_valid_pattern(pattern: &SelectorPattern) -> bool {
    match pattern {
        SelectorPattern::Exact(id) => is_valid_test_id(id),
        SelectorPattern::Prefix(prefix) => {
            prefix.ends_with(PREFIX_SUFFIX_SEPARATOR) && is_valid_test_id_prefix(prefix)
        }
    }
}

fn is_valid_test_id_prefix(prefix: &str) -> bool {
    let trimmed = prefix.trim_end_matches(PREFIX_SUFFIX_SEPARATOR);
    is_valid_test_id(trimmed)
}

fn is_valid_test_id(id: &str) -> bool {
    if id.is_empty() {
        return false;
    }

    let mut previous_dash = false;
    for ch in id.chars() {
        let is_allowed =
            ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == PREFIX_SUFFIX_SEPARATOR;
        if !is_allowed {
            return false;
        }
        if ch == PREFIX_SUFFIX_SEPARATOR && previous_dash {
            return false;
        }
        previous_dash = ch == PREFIX_SUFFIX_SEPARATOR;
    }

    !id.starts_with(PREFIX_SUFFIX_SEPARATOR) && !id.ends_with(PREFIX_SUFFIX_SEPARATOR)
}

pub fn scan_sources(files: &[SourceFile]) -> ContractFacts {
    let mut facts = ContractFacts::empty();
    for file in files {
        let per_file = match file.role {
            SourceRole::UiSource => scan_ui_source(file),
            SourceRole::HarnessSource => scan_harness_source(file),
        };
        facts.extend(per_file);
    }
    facts
}

fn scan_ui_source(file: &SourceFile) -> ContractFacts {
    let mut facts = ContractFacts {
        declarations: Vec::with_capacity(DECLARATION_CAPACITY),
        references: Vec::new(),
        fragile_selectors: Vec::new(),
    };

    collect_data_testid_attributes(file, &mut facts.declarations);
    collect_testid_some_declarations(file, &mut facts.declarations);
    collect_forwarded_test_id_declarations(file, &mut facts.declarations);
    collect_menu_template_declarations(file, &mut facts.declarations);
    collect_format_prefix_declarations(file, &mut facts.declarations);
    collect_generator_declarations(file, &mut facts.declarations);
    facts
}

fn scan_harness_source(file: &SourceFile) -> ContractFacts {
    let mut facts = ContractFacts {
        declarations: Vec::new(),
        references: Vec::with_capacity(REFERENCE_CAPACITY),
        fragile_selectors: Vec::with_capacity(FRAGILE_CAPACITY),
    };

    collect_test_id_method_references(file, &mut facts.references);
    collect_selector_method_references(file, &mut facts.references);
    collect_click_by_text_uses(file, &mut facts.fragile_selectors);
    facts
}

fn collect_data_testid_attributes(file: &SourceFile, declarations: &mut Vec<SourceDeclaration>) {
    let mut cursor = 0;
    while let Some(relative) = file.text[cursor..].find(DATA_TESTID_KEY) {
        let key_start = cursor + relative;
        let Some((value, value_start)) = parse_colon_value_string(&file.text, key_start) else {
            cursor = key_start + DATA_TESTID_KEY.len();
            continue;
        };
        let location = SourceLocation::new(file.path.clone(), line_number(&file.text, key_start));
        if value == DOCK_TAB_GENERATOR_TOKEN {
            declarations.push(SourceDeclaration::generator(
                DOCK_TAB_GENERATOR,
                location.clone(),
            ));
        }
        if value.contains('{') {
            if let Some(prefix) = template_prefix(&value) {
                declarations.push(SourceDeclaration::prefix(prefix, location));
            }
        } else if is_candidate_test_id(&value) {
            declarations.push(SourceDeclaration::exact(value, location));
        }
        cursor = value_start;
    }
}

fn collect_testid_some_declarations(file: &SourceFile, declarations: &mut Vec<SourceDeclaration>) {
    let mut cursor = 0;
    while let Some(relative) = file.text[cursor..].find(TESTID_SOME_KEY) {
        let key_start = cursor + relative;
        let Some(paren_start) = file.text[key_start..]
            .find('(')
            .map(|value| key_start + value)
        else {
            cursor = key_start + TESTID_SOME_KEY.len();
            continue;
        };
        let Some((value, end)) = parse_string_at_or_after(&file.text, paren_start) else {
            cursor = key_start + TESTID_SOME_KEY.len();
            continue;
        };
        if is_candidate_test_id(&value) {
            declarations.push(SourceDeclaration::exact(
                value,
                SourceLocation::new(file.path.clone(), line_number(&file.text, key_start)),
            ));
        }
        cursor = end;
    }
}

fn collect_forwarded_test_id_declarations(
    file: &SourceFile,
    declarations: &mut Vec<SourceDeclaration>,
) {
    if !file.text.contains("\"data-testid\": test_id") {
        return;
    }

    let mut cursor = 0;
    while let Some(relative) = file.text[cursor..].find(TEST_ID_ARG_KEY) {
        let key_start = cursor + relative;
        let Some((value, end)) =
            parse_quoted_value_at(&file.text, key_start + TEST_ID_ARG_KEY.len())
        else {
            cursor = key_start + TEST_ID_ARG_KEY.len();
            continue;
        };
        if is_candidate_test_id(&value) {
            declarations.push(SourceDeclaration::exact(
                value,
                SourceLocation::new(file.path.clone(), line_number(&file.text, key_start)),
            ));
        }
        cursor = end;
    }
}

fn collect_menu_template_declarations(
    file: &SourceFile,
    declarations: &mut Vec<SourceDeclaration>,
) {
    let has_menu_button_template = file.text.contains(MENU_BUTTON_TEMPLATE);
    let has_menu_dropdown_template = file.text.contains(MENU_DROPDOWN_TEMPLATE);
    if !has_menu_button_template && !has_menu_dropdown_template {
        return;
    }

    let mut cursor = 0;
    while let Some(relative) = file.text[cursor..].find(MENU_ID_ARG_KEY) {
        let key_start = cursor + relative;
        let Some((menu_id, end)) =
            parse_quoted_value_at(&file.text, key_start + MENU_ID_ARG_KEY.len())
        else {
            cursor = key_start + MENU_ID_ARG_KEY.len();
            continue;
        };
        let location = SourceLocation::new(file.path.clone(), line_number(&file.text, key_start));
        if has_menu_button_template {
            declarations.push(SourceDeclaration::exact(
                format!("{menu_id}-menu"),
                location.clone(),
            ));
        }
        if has_menu_dropdown_template {
            declarations.push(SourceDeclaration::exact(
                format!("{menu_id}-menu-dropdown"),
                location,
            ));
        }
        cursor = end;
    }
}

fn collect_format_prefix_declarations(
    file: &SourceFile,
    declarations: &mut Vec<SourceDeclaration>,
) {
    let mut cursor = 0;
    while let Some(relative) = file.text[cursor..].find("format!(\"") {
        let start = cursor + relative;
        let string_start = start + "format!(".len();
        let Some((format_string, end)) = parse_string_literal(&file.text, string_start) else {
            cursor = start + "format!(\"".len();
            continue;
        };
        if let Some(prefix) = template_prefix(&format_string) {
            declarations.push(SourceDeclaration::prefix(
                prefix,
                SourceLocation::new(file.path.clone(), line_number(&file.text, start)),
            ));
        }
        cursor = end;
    }
}

fn collect_generator_declarations(file: &SourceFile, declarations: &mut Vec<SourceDeclaration>) {
    if file.text.contains(DOCK_TAB_GENERATOR_TOKEN) {
        declarations.push(SourceDeclaration::generator(
            DOCK_TAB_GENERATOR,
            SourceLocation::new(file.path.clone(), LINE_NUMBER_OFFSET),
        ));
    }
}

fn collect_test_id_method_references(file: &SourceFile, references: &mut Vec<TestReference>) {
    for method in TEST_ID_METHODS {
        let mut cursor = 0;
        while let Some(relative) = file.text[cursor..].find(method) {
            let method_start = cursor + relative;
            if !is_method_call(&file.text, method_start) {
                cursor = method_start + method.len();
                continue;
            }
            let Some((value, end)) = parse_first_call_string_arg(&file.text, method_start) else {
                cursor = method_start + method.len();
                continue;
            };
            if is_candidate_test_id(&value) {
                references.push(TestReference::new(
                    SelectorPattern::exact(value),
                    *method,
                    SourceLocation::new(file.path.clone(), line_number(&file.text, method_start)),
                ));
            }
            cursor = end;
        }
    }
}

fn collect_selector_method_references(file: &SourceFile, references: &mut Vec<TestReference>) {
    for method in SELECTOR_METHODS {
        let mut cursor = 0;
        while let Some(relative) = file.text[cursor..].find(method) {
            let method_start = cursor + relative;
            if !is_method_call(&file.text, method_start) {
                cursor = method_start + method.len();
                continue;
            }
            let Some((selector, end)) = parse_first_call_string_arg(&file.text, method_start)
            else {
                cursor = method_start + method.len();
                continue;
            };
            if let Some(pattern) = testid_pattern_from_selector(&selector) {
                references.push(TestReference::new(
                    pattern,
                    *method,
                    SourceLocation::new(file.path.clone(), line_number(&file.text, method_start)),
                ));
            }
            cursor = end;
        }
    }
}

fn collect_click_by_text_uses(file: &SourceFile, fragile_selectors: &mut Vec<FragileSelectorUse>) {
    let method = "click_by_text";
    let mut cursor = 0;
    while let Some(relative) = file.text[cursor..].find(method) {
        let method_start = cursor + relative;
        if !is_method_call(&file.text, method_start) {
            cursor = method_start + method.len();
            continue;
        }
        let Some((selector, text, end)) = parse_two_call_string_args(&file.text, method_start)
        else {
            cursor = method_start + method.len();
            continue;
        };
        fragile_selectors.push(FragileSelectorUse::new(
            selector,
            text,
            method,
            SourceLocation::new(file.path.clone(), line_number(&file.text, method_start)),
        ));
        cursor = end;
    }
}

fn parse_colon_value_string(text: &str, key_start: usize) -> Option<(String, usize)> {
    let colon = text[key_start..].find(':').map(|value| key_start + value)?;
    parse_quoted_value_at(text, colon + LINE_NUMBER_OFFSET)
}

fn parse_quoted_value_at(text: &str, start: usize) -> Option<(String, usize)> {
    let quote = skip_whitespace(text, start);
    parse_string_literal(text, quote)
}

fn parse_string_at_or_after(text: &str, start: usize) -> Option<(String, usize)> {
    let quote = text[start..].find('"').map(|value| start + value)?;
    parse_string_literal(text, quote)
}

fn parse_string_literal(text: &str, quote_start: usize) -> Option<(String, usize)> {
    if text.as_bytes().get(quote_start).copied()? != b'"' {
        return None;
    }

    let mut value = String::new();
    let mut escaped = false;
    let mut index = quote_start + LINE_NUMBER_OFFSET;
    for ch in text[quote_start + LINE_NUMBER_OFFSET..].chars() {
        if escaped {
            value.push(match ch {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                other => other,
            });
            escaped = false;
            index += ch.len_utf8();
            continue;
        }
        if ch == '\\' {
            escaped = true;
            index += ch.len_utf8();
            continue;
        }
        if ch == '"' {
            return Some((value, index + ch.len_utf8()));
        }
        value.push(ch);
        index += ch.len_utf8();
    }

    None
}

fn is_method_call(text: &str, method_start: usize) -> bool {
    if method_start == 0 {
        return false;
    }
    matches!(
        text.as_bytes().get(method_start - LINE_NUMBER_OFFSET),
        Some(b'.')
    )
}

fn skip_whitespace(text: &str, start: usize) -> usize {
    let mut index = start;
    for ch in text[start..].chars() {
        if ch.is_whitespace() {
            index += ch.len_utf8();
        } else {
            break;
        }
    }
    index
}

fn parse_first_call_string_arg(text: &str, method_start: usize) -> Option<(String, usize)> {
    let open = text[method_start..]
        .find('(')
        .map(|value| method_start + value)?;
    let arg_start = skip_ws_and_borrow(text, open + LINE_NUMBER_OFFSET);
    parse_string_literal(text, arg_start)
}

fn parse_two_call_string_args(text: &str, method_start: usize) -> Option<(String, String, usize)> {
    let (first, first_end) = parse_first_call_string_arg(text, method_start)?;
    let comma = text[first_end..].find(',').map(|value| first_end + value)?;
    let second_start = skip_ws_and_borrow(text, comma + LINE_NUMBER_OFFSET);
    let (second, second_end) = parse_string_literal(text, second_start)?;
    Some((first, second, second_end))
}

fn skip_ws_and_borrow(text: &str, start: usize) -> usize {
    let mut index = start;
    for ch in text[start..].chars() {
        if ch.is_whitespace() || ch == '&' {
            index += ch.len_utf8();
        } else {
            break;
        }
    }
    index
}

fn template_prefix(value: &str) -> Option<String> {
    let marker = value.find('{')?;
    let prefix = &value[..marker];
    if prefix.is_empty() || !prefix.ends_with(PREFIX_SUFFIX_SEPARATOR) {
        return None;
    }
    if is_valid_test_id_prefix(prefix) {
        Some(prefix.to_owned())
    } else {
        None
    }
}

fn testid_pattern_from_selector(selector: &str) -> Option<SelectorPattern> {
    let start = selector.find("[data-testid")?;
    let after_key = start + "[data-testid".len();
    let remainder = &selector[after_key..];
    let (is_prefix, value_start_offset) = if let Some(position) = remainder.find("^=") {
        (true, position + "^=".len())
    } else {
        let position = remainder.find('=')?;
        (false, position + "=".len())
    };
    let value_start = after_key + value_start_offset;
    let trimmed_start = skip_selector_value_prefix(selector, value_start);
    let value_end = selector[trimmed_start..]
        .find(['\'', '"', ']'])
        .map(|value| trimmed_start + value)?;
    let value = selector[trimmed_start..value_end].to_owned();
    if value.is_empty() {
        return None;
    }
    if is_prefix {
        Some(SelectorPattern::prefix(value))
    } else {
        Some(SelectorPattern::exact(value))
    }
}

fn skip_selector_value_prefix(selector: &str, start: usize) -> usize {
    let mut index = start;
    for ch in selector[start..].chars() {
        if ch.is_whitespace() || ch == '\'' || ch == '"' {
            index += ch.len_utf8();
        } else {
            break;
        }
    }
    index
}

fn is_candidate_test_id(value: &str) -> bool {
    value.contains(PREFIX_SUFFIX_SEPARATOR) && !value.contains('{') && !value.contains('}')
}

fn line_number(text: &str, byte_index: usize) -> usize {
    text[..byte_index]
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + LINE_NUMBER_OFFSET
}

pub fn render_report(report: &ContractReport) -> String {
    let mut output = String::with_capacity(REPORT_LINE_CAPACITY);
    if report.is_valid() {
        output.push_str(SCRIPT_SUCCESS_LINE);
    } else {
        output.push_str("test-id contract rail failed");
    }
    output.push('\n');
    output.push_str(&format!(
        "registered_exact={} registered_prefix={} source_declarations={} test_references={} fragile_selectors={} allowed_fragile_selectors={} issues={}\n",
        report.registered_exact,
        report.registered_prefix,
        report.source_declarations,
        report.test_references,
        report.fragile_selectors,
        report.allowed_fragile_selectors,
        report.issues.len()
    ));
    if !report.issues.is_empty() {
        output.push_str("\nDiagnostics:\n");
        for issue in &report.issues {
            output.push_str("- ");
            output.push_str(&issue.render());
            output.push('\n');
        }
    }
    output
}

pub fn render_registry_markdown(
    registry: &[RegisteredSelector],
    fragile_allowances: &[FragileSelectorAllowance],
) -> String {
    let mut output = String::with_capacity(REPORT_LINE_CAPACITY);
    output.push_str("# Test-id contract registry\n\n");
    output.push_str("This typed Rust registry is the source of truth for stable browser-test selectors checked by `scripts/check-testid-contract-rail.sh`.\n\n");
    output.push_str("## Registered selectors\n\n");
    output.push_str("| Selector | Declaration | Owner | Purpose |\n");
    output.push_str("| --- | --- | --- | --- |\n");
    for entry in registry {
        output.push_str("| `");
        output.push_str(&entry.pattern.label());
        output.push_str("` | ");
        output.push_str(&declaration_label(&entry.declaration));
        output.push_str(" | ");
        output.push_str(&entry.owner);
        output.push_str(" | ");
        output.push_str(&entry.purpose);
        output.push_str(" |\n");
    }
    output.push_str("\n## Fragile-selector allow-list\n\n");
    output.push_str("| Path | Text | Owner | Rationale |\n");
    output.push_str("| --- | --- | --- | --- |\n");
    for allowance in fragile_allowances {
        output.push_str("| `");
        output.push_str(&allowance.path);
        output.push_str("` | `");
        output.push_str(&allowance.text);
        output.push_str("` | ");
        output.push_str(&allowance.owner);
        output.push_str(" | ");
        output.push_str(&allowance.rationale);
        output.push_str(" |\n");
    }
    output
}

fn declaration_label(declaration: &DeclarationRequirement) -> String {
    match declaration {
        DeclarationRequirement::Exact => "exact source declaration".to_owned(),
        DeclarationRequirement::Prefix => "dynamic prefix declaration".to_owned(),
        DeclarationRequirement::Generated(generator) => format!("generated by `{generator}`"),
    }
}

pub fn run_check(repo_root: &std::path::Path) -> Result<ContractReport, std::io::Error> {
    let facts = scan_repo(repo_root)?;
    let registry = default_registry();
    let allowances = default_fragile_allowances();
    Ok(validate_contract(&registry, &facts, &allowances))
}

pub fn scan_repo(repo_root: &std::path::Path) -> Result<ContractFacts, std::io::Error> {
    let mut files = Vec::new();
    for dir in UI_SOURCE_DIRS {
        collect_rust_files(
            repo_root,
            &repo_root.join(dir),
            SourceRole::UiSource,
            &mut files,
        )?;
    }
    for dir in HARNESS_TEST_DIRS {
        collect_rust_files(
            repo_root,
            &repo_root.join(dir),
            SourceRole::HarnessSource,
            &mut files,
        )?;
    }
    for file in HARNESS_HELPER_FILES {
        let path = repo_root.join(file);
        if path.is_file() {
            let text = std::fs::read_to_string(&path)?;
            files.push(SourceFile::new(
                crate::paths::normalize_relative_path(repo_root, &path),
                text,
                SourceRole::HarnessSource,
            ));
        }
    }
    Ok(scan_sources(&files))
}

fn should_skip_harness_source(relative_path: &str) -> bool {
    HARNESS_CONTRACT_FIXTURE_PATHS.contains(&relative_path)
        || HARNESS_CONTRACT_FIXTURE_SUFFIXES
            .iter()
            .any(|suffix| relative_path.ends_with(suffix))
        || HARNESS_CONTRACT_FIXTURE_DIRS
            .iter()
            .any(|dir| relative_path.starts_with(dir))
}

fn collect_rust_files(
    repo_root: &std::path::Path,
    dir: &std::path::Path,
    role: SourceRole,
    files: &mut Vec<SourceFile>,
) -> Result<(), std::io::Error> {
    if !dir.is_dir() {
        return Ok(());
    }

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(repo_root, &path, role, files)?;
            continue;
        }
        if path.extension().and_then(std::ffi::OsStr::to_str) != Some(RUST_EXTENSION) {
            continue;
        }
        let relative_path = crate::paths::normalize_relative_path(repo_root, &path);
        if role == SourceRole::HarnessSource && should_skip_harness_source(&relative_path) {
            continue;
        }
        let text = std::fs::read_to_string(&path)?;
        files.push(SourceFile::new(relative_path, text, role));
    }
    Ok(())
}

pub fn script_exit_code(report: &ContractReport) -> std::process::ExitCode {
    if report.is_valid() {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::from(GENERAL_FAILURE_EXIT_CODE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_ID: &str = "apply-button";
    const MISSING_ID: &str = "missing-button";
    const PREFIX_ID: &str = "flow-node-";
    const OWNER: &str = "fixture-owner";
    const PURPOSE: &str = "fixture purpose";
    const SOURCE_PATH: &str = "seaglass-web/src/fixture.rs";
    const TEST_PATH: &str = "seaglass-test-harness/tests/fixture.rs";
    const HELPER_PATH: &str = "seaglass-test-harness/src/test_setup.rs";
    const FIRST_LINE: usize = 1;

    fn loc(path: &str) -> SourceLocation {
        SourceLocation::new(path, FIRST_LINE)
    }

    fn valid_registry() -> Vec<RegisteredSelector> {
        vec![
            RegisteredSelector::exact(VALID_ID, OWNER, PURPOSE, DeclarationRequirement::Exact),
            RegisteredSelector::prefix(PREFIX_ID, OWNER, PURPOSE),
        ]
    }

    fn valid_facts() -> ContractFacts {
        ContractFacts {
            declarations: vec![
                SourceDeclaration::exact(VALID_ID, loc(SOURCE_PATH)),
                SourceDeclaration::prefix(PREFIX_ID, loc(SOURCE_PATH)),
            ],
            references: vec![
                TestReference::new(
                    SelectorPattern::exact(VALID_ID),
                    "click_by_test_id",
                    loc(TEST_PATH),
                ),
                TestReference::new(
                    SelectorPattern::prefix(PREFIX_ID),
                    "wait_for_selector",
                    loc(TEST_PATH),
                ),
            ],
            fragile_selectors: vec![FragileSelectorUse::new(
                "*",
                "Flow View",
                "click_by_text",
                loc(HELPER_PATH),
            )],
        }
    }

    #[test]
    fn accepts_complete_registry_declarations_references_and_allowed_fragile_selector() {
        let report = validate_contract(
            &valid_registry(),
            &valid_facts(),
            &[FragileSelectorAllowance::new(
                HELPER_PATH,
                "Flow View",
                OWNER,
                "content oracle",
            )],
        );

        assert!(report.is_valid(), "complete fixture should pass");
        assert_eq!(report.registered_exact, 1);
        assert_eq!(report.registered_prefix, 1);
        assert_eq!(report.test_references, 2);
    }

    #[test]
    fn rejects_missing_required_declaration() {
        let facts = ContractFacts {
            declarations: Vec::new(),
            ..valid_facts()
        };
        let report = validate_contract(&valid_registry(), &facts, &[]);

        assert!(report.issues.iter().any(|issue| matches!(
            issue,
            ContractIssue::MissingDeclaration { selector, .. } if selector == VALID_ID
        )));
    }

    #[test]
    fn rejects_stale_test_reference() {
        let facts = ContractFacts {
            references: vec![TestReference::new(
                SelectorPattern::exact(MISSING_ID),
                "click_by_test_id",
                loc(TEST_PATH),
            )],
            ..valid_facts()
        };
        let report = validate_contract(&valid_registry(), &facts, &[]);

        assert!(report.issues.iter().any(|issue| matches!(
            issue,
            ContractIssue::StaleReference { selector, .. } if selector == MISSING_ID
        )));
    }

    #[test]
    fn rejects_duplicate_registered_declarations() {
        let facts = ContractFacts {
            declarations: vec![
                SourceDeclaration::exact(VALID_ID, loc(SOURCE_PATH)),
                SourceDeclaration::exact(VALID_ID, SourceLocation::new(SOURCE_PATH, 2)),
                SourceDeclaration::prefix(PREFIX_ID, loc(SOURCE_PATH)),
            ],
            ..valid_facts()
        };
        let report = validate_contract(&valid_registry(), &facts, &[]);

        assert!(report.issues.iter().any(|issue| matches!(
            issue,
            ContractIssue::DuplicateDeclaration { selector, locations } if selector == VALID_ID && locations.len() == 2
        )));
    }

    #[test]
    fn rejects_malformed_registry_and_source_ids() {
        let registry = vec![RegisteredSelector::exact(
            "Bad_Id",
            OWNER,
            PURPOSE,
            DeclarationRequirement::Exact,
        )];
        let facts = ContractFacts {
            declarations: vec![SourceDeclaration::exact("Bad_Id", loc(SOURCE_PATH))],
            references: Vec::new(),
            fragile_selectors: Vec::new(),
        };
        let report = validate_contract(&registry, &facts, &[]);

        assert!(report.issues.iter().any(|issue| matches!(
            issue,
            ContractIssue::MalformedRegistrySelector { selector } if selector == "Bad_Id"
        )));
        assert!(report.issues.iter().any(|issue| matches!(
            issue,
            ContractIssue::MalformedSourceDeclaration { selector, .. } if selector == "Bad_Id"
        )));
    }

    #[test]
    fn rejects_ambiguous_dynamic_selector_families() {
        let registry = vec![
            RegisteredSelector::prefix("flow-", OWNER, PURPOSE),
            RegisteredSelector::prefix("flow-node-", OWNER, PURPOSE),
        ];
        let report = validate_contract(&registry, &ContractFacts::empty(), &[]);

        assert!(report.issues.iter().any(|issue| matches!(
            issue,
            ContractIssue::AmbiguousRegistryPattern { selector, overlaps }
                if selector == "flow-*" && overlaps == "flow-node-*"
        )));
    }

    #[test]
    fn rejects_unapproved_click_by_text_usage() {
        let facts = ContractFacts {
            fragile_selectors: vec![FragileSelectorUse::new(
                "button",
                "Save",
                "click_by_text",
                loc(TEST_PATH),
            )],
            ..valid_facts()
        };
        let report = validate_contract(&valid_registry(), &facts, &[]);

        assert!(report.issues.iter().any(|issue| matches!(
            issue,
            ContractIssue::FragileSelector { text, .. } if text == "Save"
        )));
    }

    #[test]
    fn scanner_extracts_ui_declarations_references_and_fragile_uses() {
        let files = vec![
            SourceFile::new(
                SOURCE_PATH,
                r#"
                    button { "data-testid": "apply-button" }
                    div { "data-testid": "flow-node-{node_id}" }
                    let edge = format!("flow-edge-{}-{}", source, target);
                    "#,
                SourceRole::UiSource,
            ),
            SourceFile::new(
                TEST_PATH,
                r#"
                    ctx.harness.click_by_test_id("apply-button").await?;
                    ctx.harness.wait_for_selector("[data-testid^=\"flow-node-\"]", wait).await?;
                    ctx.harness.click_by_text("*", "Save").await?;
                    "#,
                SourceRole::HarnessSource,
            ),
        ];

        let facts = scan_sources(&files);

        assert!(facts.declarations.iter().any(|declaration| matches!(
            declaration,
            SourceDeclaration::Exact { id, .. } if id == "apply-button"
        )));
        assert!(facts.declarations.iter().any(|declaration| matches!(
            declaration,
            SourceDeclaration::Prefix { prefix, .. } if prefix == "flow-node-"
        )));
        assert!(facts.declarations.iter().any(|declaration| matches!(
            declaration,
            SourceDeclaration::Prefix { prefix, .. } if prefix == "flow-edge-"
        )));
        assert!(facts.references.iter().any(|reference| matches!(
            &reference.pattern,
            SelectorPattern::Exact(id) if id == "apply-button"
        )));
        assert!(facts
            .fragile_selectors
            .iter()
            .any(|fragile| fragile.text == "Save"));
    }

    #[test]
    fn scanner_ignores_forwarded_props_and_non_method_name_matches() {
        let files = vec![
            SourceFile::new(
                SOURCE_PATH,
                r#"
                    fn component(test_id: &'static str, menu_id: &'static str) -> Element {
                        rsx! {
                            button { "data-testid": test_id, class: "menu-button active" }
                        }
                    }
                    "#,
                SourceRole::UiSource,
            ),
            SourceFile::new(
                TEST_PATH,
                r#"
                    let is_visible = false;
                    if !is_visible {
                        eprintln!("SKIP: node-selector not visible");
                    }
                    "#,
                SourceRole::HarnessSource,
            ),
        ];

        let facts = scan_sources(&files);

        assert!(facts.declarations.is_empty());
        assert!(facts.references.is_empty());
    }

    #[test]
    fn selector_parser_extracts_exact_and_prefix_patterns() {
        assert_eq!(
            testid_pattern_from_selector("[data-testid='validation-panel']"),
            Some(SelectorPattern::exact("validation-panel"))
        );
        assert_eq!(
            testid_pattern_from_selector("[data-testid^=\"table-header-\"]"),
            Some(SelectorPattern::prefix("table-header-"))
        );
    }
}
