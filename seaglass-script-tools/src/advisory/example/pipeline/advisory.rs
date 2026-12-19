use std::collections::BTreeSet;

const GAP_PACKET: &str = r#"We need one Seaglass example-pipeline fixture gap to fill.
Return actionable bullets only:
- one positive fixture idea
- one negative or boundary case
- expected contract and CLI behavior
- files from the allowed path list to update
- smallest verification rails

Constraints:
- Use only these paths: examples/pipelines/*.ncl, examples/*.ncl, docs/example-fixture-coverage.ncl, seaglass-cli/tests/cli/example/pipelines/part1.rs, seaglass-cli/tests/cli/root/examples.rs, seaglass-nickel/tests/fixture_contracts.rs, scripts/check-example-fixture-coverage.sh, scripts/check-example-fixture-execution.sh.
- If a required path, command, parameter, date, owner, or data fact is missing, say "unknown"; do not invent it.
- examples/pipelines/*.ncl is the positive glob. Negative fixtures must not accidentally enter it unless explicitly owned as expected failures.
- VibeThinker output is advisory; real Seaglass rails decide completion.
"#;

const REVIEW_PACKET: &str = r#"Review this Seaglass example-pipeline diff and validation evidence.
Return actionable bullets only for missing coverage, accidental positive-glob failures, weak negative tests, helper format regressions, and unsupported claims.
Do not rewrite code unless there is a concrete issue.

Context:
- focused diff excerpts
- focused validation output
- fixture manifest entry
- known binary/text output formats

Constraints:
- Use only supplied paths and logs.
- Say "unknown" instead of inventing missing facts.
- Treat this as advisory review, not validation evidence.
"#;

const TRIAGE_PACKET: &str = r#"Triage this focused example-pipeline validation failure.
Rank likely causes and name the minimal next check or edit.

Context:
- failing fixture/test excerpt
- exact command
- decisive log lines

Constraints:
- Do not propose broad rewrites.
- Use only supplied paths and logs.
- If the failure is environment noise, name the environment signal separately from product behavior.
"#;

const LAUNCHER_COMMAND: &str = "scripts/advisory-example-pipeline-loop.sh";
const ARG_HELP: &str = "--help";
const COMMAND_PACKET: &str = "packet";
const COMMAND_CANDIDATES: &str = "candidates";
const COMMAND_RAILS: &str = "rails";
const PACKET_GAP: &str = "gap";
const PACKET_REVIEW: &str = "review";
const PACKET_TRIAGE: &str = "triage";
const RAILS_PRINT_FLAG: &str = "--print";
const RAILS_EXECUTE_FLAG: &str = "--execute";
const TARGET_TMP_COMMAND: &str = "mkdir -p target/tmp";
const TARGET_TMP_PREFIX: &str = "TMPDIR=$PWD/target/tmp";
const CARGO_TARGET_ENV: &str = "CARGO_TARGET_DIR=target";
const RUSTC_WRAPPER_ENV: &str = "RUSTC_WRAPPER=";
const FOCUSED_CLI_RAIL_PREFIX: &str =
    "cargo nextest run -p seaglass-cli --test cli_example_pipelines";
const NICKEL_CONTRACT_RAIL: &str = "cargo nextest run -p seaglass-nickel --test fixture_contracts all_example_pipeline_fixtures_pass_contract";
const FIXTURE_COVERAGE_RAIL: &str = "./scripts/check-example-fixture-coverage.sh";
const FIXTURE_EXECUTION_RAIL: &str = "./scripts/check-example-fixture-execution.sh";
const PACKET_NAME_ARG_INDEX: usize = 1;
const CANDIDATE_ID_ARG_INDEX: usize = 2;
const TYPE_FIELD_MARKER: &str = "type =";
const TYPE_QUOTE: &str = "\"";
const LIST_SEPARATOR: &str = ", ";
const EMPTY_LIST_MARKER: &str = "none";
const CANDIDATE_STATUS_UNCOVERED: &str = "uncovered in examples/pipelines scan";
const CANDIDATE_STATUS_PARTIAL: &str = "partial coverage in examples/pipelines scan";
const CANDIDATE_STATUS_COVERED: &str = "covered in scan; prefer negative-boundary hardening";

const NUMERIC_TRANSFORMS: &[&str] = &[
    "Round", "Ceil", "Floor", "Abs", "Add", "Subtract", "Multiply", "Divide", "Mod", "Power",
    "Sqrt", "Log",
];
const DATETIME_TRANSFORMS: &[&str] = &[
    "FormatDate",
    "ParseDate",
    "DateDiff",
    "AddDays",
    "SubtractDays",
    "ExtractYear",
    "ExtractMonth",
    "ExtractDay",
    "ExtractHour",
    "ExtractMinute",
    "ExtractQuarter",
    "ExtractWeekday",
];
const COLUMN_TRANSFORMS: &[&str] = &["RenameColumn", "RemoveColumn", "ReorderColumns"];
const REGEX_TRANSFORMS: &[&str] = &["RegexReplace", "RegexExtract", "RegexValidate"];
const CONDITIONAL_MAPPING_TRANSFORMS: &[&str] = &[
    "ConditionalCast",
    "ConditionalNull",
    "ConditionalTransform",
    "ValueMap",
    "ValueMapExpr",
    "Mapping",
];
const RELATIONAL_TRANSFORMS: &[&str] = &["Join", "ComputedColumn", "SqlQuery"];

const GAP_CANDIDATES: &[GapCandidate] = &[
    GapCandidate {
        id: "numeric-arithmetic",
        title: "Numeric arithmetic and rounding",
        transformations: NUMERIC_TRANSFORMS,
        rationale: "String-cleaning examples are common; arithmetic transforms need a focused business-metric fixture and a numeric fail-closed boundary.",
        positive_fixture: "Create an examples/pipelines fixture that computes discounts, margins, or normalized scores from numeric columns.",
        negative_case: "Reject a non-numeric source column or unsafe division configuration with a stable diagnostic.",
        focused_filter: "example_numeric_arithmetic",
    },
    GapCandidate {
        id: "datetime-operations",
        title: "Date parsing, formatting, and extraction",
        transformations: DATETIME_TRANSFORMS,
        rationale: "Date/time transforms are broad and easy to regress without fixture-level contract and CLI coverage.",
        positive_fixture: "Create an examples/pipelines fixture that parses order dates, shifts due dates, and extracts reporting fields.",
        negative_case: "Reject an invalid date format or missing date column without producing a misleading output.",
        focused_filter: "example_datetime_operations",
    },
    GapCandidate {
        id: "column-operations",
        title: "Schema-shaping column operations",
        transformations: COLUMN_TRANSFORMS,
        rationale: "Rename/remove/reorder transforms protect downstream schema contracts and deserve explicit output assertions.",
        positive_fixture: "Create an examples/pipelines fixture that renames external columns, drops private fields, and emits a stable order.",
        negative_case: "Reject duplicate target names, missing columns, or an invalid reorder list.",
        focused_filter: "example_column_operations",
    },
    GapCandidate {
        id: "regex-operations",
        title: "Regex replacement, extraction, and validation",
        transformations: REGEX_TRANSFORMS,
        rationale: "Regex transforms combine pattern syntax, capture groups, and validation behavior, so advisory review should focus on fail-closed cases.",
        positive_fixture: "Create an examples/pipelines fixture that normalizes phone numbers or extracts order tokens with regex captures.",
        negative_case: "Reject an invalid regex pattern or missing capture group with a stable diagnostic.",
        focused_filter: "example_regex_operations",
    },
    GapCandidate {
        id: "conditional-value-mapping",
        title: "Conditional casts, nulling, and value maps",
        transformations: CONDITIONAL_MAPPING_TRANSFORMS,
        rationale: "Conditional mapping transforms are high-risk because missing mappings and type coercions can silently corrupt categories.",
        positive_fixture: "Create an examples/pipelines fixture that maps status codes, conditionally casts values, and nulls disallowed entries.",
        negative_case: "Reject a malformed map, unsupported expression, or type mismatch while preserving the positive glob boundary.",
        focused_filter: "example_conditional_value_mapping",
    },
    GapCandidate {
        id: "relational-query",
        title: "Join, computed column, and SQL-query flows",
        transformations: RELATIONAL_TRANSFORMS,
        rationale: "Relational flows cross node/input boundaries and need example coverage that proves schema joins and query projections remain runnable.",
        positive_fixture: "Create an examples/pipelines fixture that joins lookup data and computes a derived reporting column.",
        negative_case: "Reject a missing join key, invalid SQL query, or computed-column expression failure with a focused diagnostic.",
        focused_filter: "example_relational_query",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Print(String),
    PrintCandidateGuide,
    Execute(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolError {
    Usage(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleFixtureScan {
    pub path: String,
    pub contents: String,
}

impl ExampleFixtureScan {
    pub fn new(path: impl Into<String>, contents: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            contents: contents.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GapCandidate {
    id: &'static str,
    title: &'static str,
    transformations: &'static [&'static str],
    rationale: &'static str,
    positive_fixture: &'static str,
    negative_case: &'static str,
    focused_filter: &'static str,
}

impl GapCandidate {
    fn packet_context(self) -> String {
        format!(
            "\nCandidate context:\n- id: {id}\n- title: {title}\n- transformations to verify: {transformations}\n- why this candidate: {rationale}\n- positive fixture idea: {positive_fixture}\n- negative or boundary case: {negative_case}\n- focused filter name idea: {focused_filter}\n",
            id = self.id,
            title = self.title,
            transformations = join_static_values(self.transformations),
            rationale = self.rationale,
            positive_fixture = self.positive_fixture,
            negative_case = self.negative_case,
            focused_filter = self.focused_filter,
        )
    }
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usage(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for ToolError {}

pub fn usage() -> String {
    format!(
        "usage:\n  {LAUNCHER_COMMAND} candidates\n  {LAUNCHER_COMMAND} packet gap [candidate-id]\n  {LAUNCHER_COMMAND} packet review|triage\n  {LAUNCHER_COMMAND} rails <focused-filter> [--print|--execute]\n\nexamples:\n  {LAUNCHER_COMMAND} candidates\n  {LAUNCHER_COMMAND} packet gap regex-operations\n  {LAUNCHER_COMMAND} rails example_aggregate --execute"
    )
}

pub fn plan(args: &[String]) -> Result<Action, ToolError> {
    let Some(command) = args.first() else {
        return Err(ToolError::Usage(usage()));
    };
    if command == ARG_HELP {
        return Ok(Action::Print(usage()));
    }

    match command.as_str() {
        COMMAND_PACKET => plan_packet(args),
        COMMAND_CANDIDATES => plan_candidates(args),
        COMMAND_RAILS => plan_rails(args),
        unknown => Err(ToolError::Usage(format!(
            "unknown command `{unknown}`\n{}",
            usage()
        ))),
    }
}

fn plan_packet(args: &[String]) -> Result<Action, ToolError> {
    let packet_name = args
        .get(PACKET_NAME_ARG_INDEX)
        .map(String::as_str)
        .ok_or_else(|| {
            ToolError::Usage(format!("packet requires gap|review|triage\n{}", usage()))
        })?;

    match packet_name {
        PACKET_GAP => plan_gap_packet(args),
        PACKET_REVIEW => plan_static_packet(args, REVIEW_PACKET),
        PACKET_TRIAGE => plan_static_packet(args, TRIAGE_PACKET),
        unknown => Err(ToolError::Usage(format!(
            "unknown packet `{unknown}`; expected gap, review, or triage"
        ))),
    }
}

fn plan_gap_packet(args: &[String]) -> Result<Action, ToolError> {
    if args.len() > expected_gap_packet_arg_count() {
        return Err(ToolError::Usage(format!(
            "gap packet accepts at most one candidate id\n{}",
            usage()
        )));
    }
    let candidate_id = args.get(CANDIDATE_ID_ARG_INDEX).map(String::as_str);
    render_gap_packet(candidate_id).map(Action::Print)
}

fn plan_static_packet(args: &[String], packet: &str) -> Result<Action, ToolError> {
    if args.len() != expected_packet_arg_count() {
        return Err(ToolError::Usage(format!(
            "packet accepts exactly one packet name, except gap may include one candidate id\n{}",
            usage()
        )));
    }
    Ok(Action::Print(packet.to_owned()))
}

fn expected_packet_arg_count() -> usize {
    const PACKET_ARG_COUNT: usize = 2;
    PACKET_ARG_COUNT
}

fn expected_gap_packet_arg_count() -> usize {
    const GAP_PACKET_ARG_COUNT: usize = 3;
    GAP_PACKET_ARG_COUNT
}

fn render_gap_packet(candidate_id: Option<&str>) -> Result<String, ToolError> {
    let mut packet = GAP_PACKET.to_owned();
    if let Some(id) = candidate_id {
        packet.push_str(&candidate_by_id(id)?.packet_context());
    } else {
        packet.push_str(
            "\nTip: run `scripts/advisory-example-pipeline-loop.sh candidates`, then pass one id as `packet gap <candidate-id>` for a narrower prompt.\n",
        );
    }
    Ok(packet)
}

fn candidate_by_id(candidate_id: &str) -> Result<&'static GapCandidate, ToolError> {
    GAP_CANDIDATES
        .iter()
        .find(|candidate| candidate.id == candidate_id)
        .ok_or_else(|| {
            ToolError::Usage(format!(
                "unknown candidate `{candidate_id}`; run `{LAUNCHER_COMMAND} candidates`"
            ))
        })
}

fn plan_candidates(args: &[String]) -> Result<Action, ToolError> {
    if args.len() != expected_candidates_arg_count() {
        return Err(ToolError::Usage(format!(
            "candidates accepts no extra args\n{}",
            usage()
        )));
    }
    Ok(Action::PrintCandidateGuide)
}

fn expected_candidates_arg_count() -> usize {
    const CANDIDATES_ARG_COUNT: usize = 1;
    CANDIDATES_ARG_COUNT
}

fn plan_rails(args: &[String]) -> Result<Action, ToolError> {
    let focused_filter = args.get(1).ok_or_else(|| {
        ToolError::Usage(format!("rails requires a focused test filter\n{}", usage()))
    })?;
    validate_filter(focused_filter)?;
    let mode = rails_mode(args)?;
    let commands = rail_commands(focused_filter);
    match mode {
        RailsMode::Print => Ok(Action::Print(render_commands(&commands))),
        RailsMode::Execute => Ok(Action::Execute(commands)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RailsMode {
    Print,
    Execute,
}

fn rails_mode(args: &[String]) -> Result<RailsMode, ToolError> {
    let Some(mode) = args.get(2).map(String::as_str) else {
        return Ok(RailsMode::Print);
    };
    if args.len() != expected_rails_arg_count() {
        return Err(ToolError::Usage(format!(
            "rails accepts one optional mode flag\n{}",
            usage()
        )));
    }
    match mode {
        RAILS_PRINT_FLAG => Ok(RailsMode::Print),
        RAILS_EXECUTE_FLAG => Ok(RailsMode::Execute),
        unknown => Err(ToolError::Usage(format!(
            "unknown rails mode `{unknown}`; expected --print or --execute"
        ))),
    }
}

fn expected_rails_arg_count() -> usize {
    const RAILS_ARG_COUNT: usize = 3;
    RAILS_ARG_COUNT
}

fn validate_filter(focused_filter: &str) -> Result<(), ToolError> {
    if focused_filter.trim().is_empty() {
        return Err(ToolError::Usage(
            "focused filter must not be empty".to_owned(),
        ));
    }
    if focused_filter.starts_with('-') {
        return Err(ToolError::Usage(
            "focused filter must not start with '-'".to_owned(),
        ));
    }
    Ok(())
}

fn rail_commands(focused_filter: &str) -> Vec<String> {
    vec![
        TARGET_TMP_COMMAND.to_owned(),
        format!(
            "{TARGET_TMP_PREFIX} {CARGO_TARGET_ENV} {RUSTC_WRAPPER_ENV} {FOCUSED_CLI_RAIL_PREFIX} {focused_filter}"
        ),
        format!(
            "{TARGET_TMP_PREFIX} {CARGO_TARGET_ENV} {RUSTC_WRAPPER_ENV} {NICKEL_CONTRACT_RAIL}"
        ),
        format!("{TARGET_TMP_PREFIX} {FIXTURE_COVERAGE_RAIL}"),
        format!("{TARGET_TMP_PREFIX} {FIXTURE_EXECUTION_RAIL}"),
    ]
}

fn render_commands(commands: &[String]) -> String {
    let mut rendered = String::new();
    rendered.push_str("Run these commands from the repository root:\n\n");
    for command in commands {
        rendered.push_str(command);
        rendered.push('\n');
    }
    rendered
}

pub fn render_candidate_guide(scans: &[ExampleFixtureScan]) -> String {
    let observed = observed_transformations(scans);
    let mut rendered = String::new();
    rendered.push_str("# Example-pipeline candidate gaps\n\n");
    rendered.push_str("Scan scope: `examples/pipelines/*.ncl` transformation `type` fields.\n");
    rendered.push_str(&format!("Fixtures scanned: {}\n", scans.len()));
    rendered.push_str(&format!(
        "Observed transformation types: {}\n\n",
        join_observed_set(&observed)
    ));
    rendered.push_str("Pick one id, then run:\n\n");
    rendered.push_str("```bash\n");
    rendered.push_str(&format!("{LAUNCHER_COMMAND} packet gap <candidate-id>\n"));
    rendered.push_str(&format!(
        "{LAUNCHER_COMMAND} rails <focused-filter> --execute\n"
    ));
    rendered.push_str("```\n\n");

    for candidate in GAP_CANDIDATES {
        rendered.push_str(&render_candidate_section(candidate, &observed));
    }
    rendered
}

fn observed_transformations(scans: &[ExampleFixtureScan]) -> BTreeSet<String> {
    let mut observed = BTreeSet::new();
    for scan in scans {
        for line in scan.contents.lines() {
            if let Some(type_name) = extract_type_name(line) {
                observed.insert(type_name);
            }
        }
    }
    observed
}

fn extract_type_name(line: &str) -> Option<String> {
    let (_before_marker, after_marker) = line.split_once(TYPE_FIELD_MARKER)?;
    let (_before_open_quote, after_open_quote) = after_marker.split_once(TYPE_QUOTE)?;
    let (type_name, _after_close_quote) = after_open_quote.split_once(TYPE_QUOTE)?;
    let trimmed = type_name.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn render_candidate_section(candidate: &GapCandidate, observed: &BTreeSet<String>) -> String {
    let present = present_candidate_transformations(candidate, observed);
    let missing = missing_candidate_transformations(candidate, observed);
    let status = coverage_status(candidate, &missing);
    format!(
        "## {id}: {title}\n\n- status: {status}\n- transformations to verify: {transformations}\n- observed in scan: {present}\n- missing from scan: {missing}\n- why: {rationale}\n- positive fixture idea: {positive_fixture}\n- negative or boundary case: {negative_case}\n- focused filter idea: `{focused_filter}`\n- prompt command: `{script} packet gap {id}`\n\n",
        id = candidate.id,
        title = candidate.title,
        status = status,
        transformations = join_static_values(candidate.transformations),
        present = join_static_values(&present),
        missing = join_static_values(&missing),
        rationale = candidate.rationale,
        positive_fixture = candidate.positive_fixture,
        negative_case = candidate.negative_case,
        focused_filter = candidate.focused_filter,
        script = LAUNCHER_COMMAND,
    )
}

fn present_candidate_transformations<'a>(
    candidate: &'a GapCandidate,
    observed: &BTreeSet<String>,
) -> Vec<&'a str> {
    candidate
        .transformations
        .iter()
        .copied()
        .filter(|type_name| observed.contains(*type_name))
        .collect()
}

fn missing_candidate_transformations<'a>(
    candidate: &'a GapCandidate,
    observed: &BTreeSet<String>,
) -> Vec<&'a str> {
    candidate
        .transformations
        .iter()
        .copied()
        .filter(|type_name| !observed.contains(*type_name))
        .collect()
}

fn coverage_status(candidate: &GapCandidate, missing: &[&str]) -> &'static str {
    if missing.is_empty() {
        return CANDIDATE_STATUS_COVERED;
    }
    if missing.len() == candidate.transformations.len() {
        return CANDIDATE_STATUS_UNCOVERED;
    }
    CANDIDATE_STATUS_PARTIAL
}

fn join_static_values(values: &[&str]) -> String {
    if values.is_empty() {
        return EMPTY_LIST_MARKER.to_owned();
    }
    values.join(LIST_SEPARATOR)
}

fn join_observed_set(values: &BTreeSet<String>) -> String {
    if values.is_empty() {
        return EMPTY_LIST_MARKER.to_owned();
    }
    let owned = values.iter().cloned().collect::<Vec<_>>();
    owned.join(LIST_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn packet_gap_prints_known_path_constraints() {
        let action = plan(&strings(&["packet", "gap"])).expect("gap packet should plan");
        let Action::Print(text) = action else {
            panic!("gap packet should print text");
        };

        assert!(text.contains("docs/example-fixture-coverage.ncl"));
        assert!(text.contains("unknown"));
        assert!(text.contains("advisory"));
        assert!(text.contains("candidates"));
    }

    #[test]
    fn packet_gap_accepts_candidate_context() {
        let action = plan(&strings(&["packet", "gap", "regex-operations"]))
            .expect("candidate gap packet should plan");
        let Action::Print(text) = action else {
            panic!("candidate gap packet should print text");
        };

        assert!(text.contains("Candidate context"));
        assert!(text.contains("RegexReplace"));
        assert!(text.contains("example_regex_operations"));
    }

    #[test]
    fn packet_gap_rejects_unknown_candidate() {
        let error = plan(&strings(&["packet", "gap", "invented-gap"]))
            .expect_err("unknown candidate should fail");

        assert!(error.to_string().contains("unknown candidate"));
    }

    #[test]
    fn packet_rejects_unknown_name() {
        let error = plan(&strings(&["packet", "invent"])).expect_err("unknown packet should fail");

        assert!(error.to_string().contains("unknown packet"));
    }

    #[test]
    fn candidates_command_requests_scan_action() {
        let action = plan(&strings(&["candidates"])).expect("candidates should plan");

        assert_eq!(action, Action::PrintCandidateGuide);
    }

    #[test]
    fn candidates_command_rejects_extra_args() {
        let error = plan(&strings(&["candidates", "extra"])).expect_err("extra arg should fail");

        assert!(error.to_string().contains("accepts no extra"));
    }

    #[test]
    fn candidate_guide_marks_uncovered_transformation_groups() {
        let scans = [ExampleFixtureScan::new(
            "examples/pipelines/text.ncl",
            r#"type = "Trim""#,
        )];
        let guide = render_candidate_guide(&scans);

        assert!(guide.contains("regex-operations"));
        assert!(guide.contains(CANDIDATE_STATUS_UNCOVERED));
        assert!(guide.contains("RegexReplace"));
    }

    #[test]
    fn candidate_guide_marks_partial_transformation_groups() {
        let scans = [ExampleFixtureScan::new(
            "examples/pipelines/regex.ncl",
            r#"type = "RegexReplace""#,
        )];
        let guide = render_candidate_guide(&scans);

        assert!(guide.contains(CANDIDATE_STATUS_PARTIAL));
        assert!(guide.contains("observed in scan: RegexReplace"));
        assert!(guide.contains("missing from scan: RegexExtract, RegexValidate"));
    }

    #[test]
    fn rails_prints_focused_and_full_commands() {
        let action = plan(&strings(&["rails", "example_aggregate"])).expect("rails should plan");
        let Action::Print(text) = action else {
            panic!("rails should print command plan");
        };

        assert!(text.contains("example_aggregate"));
        assert!(text.contains("check-example-fixture-coverage.sh"));
        assert!(text.contains("check-example-fixture-execution.sh"));
        assert!(text.contains("TMPDIR=$PWD/target/tmp"));
    }

    #[test]
    fn rails_rejects_flag_shaped_filter() {
        let error = plan(&strings(&["rails", "--all"])).expect_err("flag filter should fail");

        assert!(error.to_string().contains("must not start"));
    }
}
