#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Validated {
    pub(super) report: super::Report,
    pub(super) selection_model: super::model::RailSelectionModel,
}

pub(super) struct Texts<'a> {
    pub(super) workspace_manifest: &'a str,
    pub(super) matrix: &'a str,
    pub(super) matrix_doc: &'a str,
    pub(super) check_script: &'a str,
    pub(super) check_bin: &'a str,
    pub(super) release_source: &'a str,
    pub(super) release_doc: &'a str,
    pub(super) support_doc: &'a str,
    pub(super) readme: &'a str,
}

#[derive(Debug, Clone, Copy)]
struct NonEmpty<'a> {
    context: &'a str,
    field: &'static str,
    values: &'a [String],
}

#[derive(Debug, Clone, Copy)]
struct TokenSet<'a> {
    artifact: &'static str,
    text: &'a str,
    tokens: &'a [&'static str],
}

#[derive(Debug, Clone, Copy)]
struct TokenNeedle<'a> {
    artifact: &'static str,
    text: &'a str,
    token: &'static str,
}

#[cfg(test)]
pub(super) fn check(texts: Texts<'_>) -> super::Result<Validated> {
    check_with_metadata(texts, &[])
}

#[cfg(test)]
pub(super) fn check_with_metadata(
    texts: Texts<'_>,
    metadata_files: &[super::metadata::MetadataFile],
) -> super::Result<Validated> {
    check_with_optional_contract_matrix(texts, metadata_files, None)
}

pub(super) fn check_contract_validated_with_metadata(
    texts: Texts<'_>,
    metadata_files: &[super::metadata::MetadataFile],
    contract_validated_matrix: super::parse::Matrix,
) -> super::Result<Validated> {
    check_with_optional_contract_matrix(texts, metadata_files, Some(contract_validated_matrix))
}

fn check_with_optional_contract_matrix(
    texts: Texts<'_>,
    metadata_files: &[super::metadata::MetadataFile],
    contract_validated_matrix: Option<super::parse::Matrix>,
) -> super::Result<Validated> {
    debug_assert!(!super::REQUIRED_MATRIX_TOKENS.is_empty());
    debug_assert!(!super::MATRIX_POLICY_PATH.is_empty());

    let workspace_members = super::parse::workspace_members(texts.workspace_manifest)?;
    let matrix_without_comments = super::parse::strip_line_comments(texts.matrix);
    let parsed_matrix = super::parse::matrix(&matrix_without_comments)?;
    let matrix = contract_validated_matrix.unwrap_or(parsed_matrix);

    require_all_tokens(TokenSet {
        artifact: super::MATRIX_POLICY_PATH,
        text: &matrix_without_comments,
        tokens: super::REQUIRED_MATRIX_TOKENS,
    })?;
    require_required_coverage_kind_contract(&matrix)?;
    require_supported_rail_kinds(&matrix)?;
    require_coverage_kinds_represented(&matrix)?;
    require_unique_rail_names(&matrix)?;
    require_workspace_area_member_coverage(&workspace_members, &matrix.areas)?;
    require_ui_coverage_allocation(&matrix.areas)?;
    require_all_tokens(TokenSet {
        artifact: super::MATRIX_DOC_PATH,
        text: texts.matrix_doc,
        tokens: super::REQUIRED_DOC_TOKENS,
    })?;
    require_all_tokens(TokenSet {
        artifact: super::CHECK_SCRIPT_PATH,
        text: texts.check_script,
        tokens: super::REQUIRED_SCRIPT_TOKENS,
    })?;
    require_all_tokens(TokenSet {
        artifact: super::CHECK_BIN_PATH,
        text: texts.check_bin,
        tokens: &["run_analysis"],
    })?;
    require_all_tokens(TokenSet {
        artifact: super::RELEASE_RAIL_SOURCE_PATH,
        text: texts.release_source,
        tokens: super::REQUIRED_RELEASE_TOKENS,
    })?;
    require_all_tokens(TokenSet {
        artifact: super::RELEASE_DOC_PATH,
        text: texts.release_doc,
        tokens: super::REQUIRED_RELEASE_TOKENS,
    })?;
    require_all_tokens(TokenSet {
        artifact: super::SUPPORT_DOC_PATH,
        text: texts.support_doc,
        tokens: super::REQUIRED_SUPPORT_TOKENS,
    })?;
    require_all_tokens(TokenSet {
        artifact: super::README_PATH,
        text: texts.readme,
        tokens: super::REQUIRED_README_TOKENS,
    })?;

    let selection_model = super::model::from_matrix(&matrix);
    let metadata_diagnostics = super::metadata::validate(metadata_files, &selection_model);
    if !metadata_diagnostics.is_empty() {
        return Err(super::Error::MetadataDrift {
            summary: super::metadata::render_diagnostics(&metadata_diagnostics),
        });
    }

    Ok(Validated {
        report: super::Report {
            workspace_members: workspace_members.len(),
            workspace_areas: matrix.areas.len(),
            required_matrix_tokens: super::REQUIRED_MATRIX_TOKENS.len(),
        },
        selection_model,
    })
}

fn require_required_coverage_kind_contract(matrix: &super::parse::Matrix) -> super::Result<()> {
    debug_assert!(!super::ALLOWED_COVERAGE_KINDS.is_empty());

    let allowed = super::ALLOWED_COVERAGE_KINDS
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let mut seen = std::collections::BTreeSet::new();
    for kind in &matrix.required_coverage_kinds {
        require_string(
            super::MATRIX_POLICY_PATH,
            super::REQUIRED_COVERAGE_KINDS_FIELD,
            kind,
        )?;
        if !allowed.contains(kind.as_str()) {
            return Err(super::Error::UnsupportedRequiredCoverageKind { kind: kind.clone() });
        }
        if !seen.insert(kind.clone()) {
            return Err(super::Error::DuplicateRequiredCoverageKind { kind: kind.clone() });
        }
    }
    Ok(())
}

fn require_coverage_kinds_represented(matrix: &super::parse::Matrix) -> super::Result<()> {
    let mut represented = std::collections::BTreeSet::new();
    for area in &matrix.areas {
        for rail in &area.rails {
            represented.insert(rail.kind.clone());
        }
    }
    for rail in &matrix.cross_cutting_rails {
        represented.insert(rail.kind.clone());
    }

    for kind in &matrix.required_coverage_kinds {
        if !represented.contains(kind) {
            return Err(super::Error::MissingCoverageKindRepresentation { kind: kind.clone() });
        }
    }
    Ok(())
}

fn require_unique_rail_names(matrix: &super::parse::Matrix) -> super::Result<()> {
    let mut rail_contexts = std::collections::BTreeMap::<String, Vec<String>>::new();
    for area in &matrix.areas {
        for rail in &area.rails {
            rail_contexts
                .entry(rail.name.clone())
                .or_default()
                .push(format!("{} rail {}", area.name, rail.name));
        }
    }
    for rail in &matrix.cross_cutting_rails {
        rail_contexts
            .entry(rail.name.clone())
            .or_default()
            .push(format!("cross-cutting rail {}", rail.name));
    }

    for (name, contexts) in rail_contexts {
        if contexts.len() > 1 {
            return Err(super::Error::DuplicateRailName {
                name,
                contexts: contexts.join(", "),
            });
        }
    }
    Ok(())
}

fn require_supported_rail_kinds(matrix: &super::parse::Matrix) -> super::Result<()> {
    debug_assert!(!matrix.required_coverage_kinds.is_empty());

    let allowed = matrix
        .required_coverage_kinds
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    for area in &matrix.areas {
        for rail in &area.rails {
            require_supported_rail_kind(&allowed, &area.name, rail)?;
        }
    }
    for rail in &matrix.cross_cutting_rails {
        require_supported_rail_kind(&allowed, "cross-cutting", rail)?;
    }
    Ok(())
}

fn require_supported_rail_kind(
    allowed: &std::collections::BTreeSet<String>,
    context: &str,
    rail: &super::parse::Rail,
) -> super::Result<()> {
    debug_assert!(!context.is_empty());
    debug_assert!(!rail.kind.is_empty());

    if allowed.contains(&rail.kind) {
        Ok(())
    } else {
        Err(super::Error::UnsupportedRailKind {
            context: format!("{context} rail {}", rail.name),
            kind: rail.kind.clone(),
        })
    }
}

fn require_workspace_area_member_coverage(
    workspace_members: &[String],
    areas: &[super::parse::Area],
) -> super::Result<()> {
    debug_assert!(workspace_members.iter().all(|member| !member.is_empty()));
    debug_assert!(areas.iter().all(|area| !area.name.is_empty()));

    let allowed = workspace_members
        .iter()
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    let mut member_areas = std::collections::BTreeMap::<String, Vec<String>>::new();

    for area in areas {
        require_area_has_non_empty_contract(area)?;
        for member in &area.members {
            if !allowed.contains(member) {
                return Err(super::Error::UnknownWorkspaceMember {
                    area: area.name.clone(),
                    member: member.clone(),
                });
            }
            member_areas
                .entry(member.clone())
                .or_default()
                .push(area.name.clone());
        }
    }

    for (member, area_names) in &member_areas {
        if area_names.len() > 1 {
            return Err(super::Error::DuplicateWorkspaceMember {
                member: member.clone(),
                areas: area_names.join(", "),
            });
        }
    }

    for member in workspace_members {
        if !member_areas.contains_key(member) {
            return Err(super::Error::MissingWorkspaceMember {
                member: member.clone(),
            });
        }
    }

    Ok(())
}

fn require_ui_coverage_allocation(areas: &[super::parse::Area]) -> super::Result<()> {
    let Some(area) = areas
        .iter()
        .find(|area| area.name == super::UI_WEB_PLATFORM_AREA)
    else {
        return Ok(());
    };

    require_ui_case_token(
        area,
        super::POSITIVE_CASES_FIELD,
        &area.positive_cases,
        super::UI_FAST_COMPONENT_ALLOCATION_TOKEN,
    )?;
    require_ui_case_token(
        area,
        super::POSITIVE_CASES_FIELD,
        &area.positive_cases,
        super::UI_BROWSER_INTEGRATION_ALLOCATION_TOKEN,
    )?;
    require_ui_case_token(
        area,
        super::NEGATIVE_CASES_FIELD,
        &area.negative_cases,
        super::UI_FAST_COMPONENT_ALLOCATION_TOKEN,
    )?;
    require_ui_case_token(
        area,
        super::NEGATIVE_CASES_FIELD,
        &area.negative_cases,
        super::UI_BROWSER_INTEGRATION_ALLOCATION_TOKEN,
    )?;
    require_ui_text_token(
        area,
        super::FAILURE_HANDOFF_FIELD,
        &area.failure_handoff,
        super::UI_COMPONENT_FAILURE_HANDOFF_TOKEN,
    )?;
    require_ui_text_token(
        area,
        super::FAILURE_HANDOFF_FIELD,
        &area.failure_handoff,
        super::UI_BROWSER_FAILURE_HANDOFF_TOKEN,
    )?;
    Ok(())
}

fn require_ui_case_token(
    area: &super::parse::Area,
    field: &'static str,
    values: &[String],
    token: &'static str,
) -> super::Result<()> {
    if values.iter().any(|value| value.contains(token)) {
        Ok(())
    } else {
        Err(super::Error::MissingUiCoverageAllocation {
            area: area.name.clone(),
            field,
            token,
        })
    }
}

fn require_ui_text_token(
    area: &super::parse::Area,
    field: &'static str,
    value: &str,
    token: &'static str,
) -> super::Result<()> {
    if value.contains(token) {
        Ok(())
    } else {
        Err(super::Error::MissingUiCoverageAllocation {
            area: area.name.clone(),
            field,
            token,
        })
    }
}

fn require_area_has_non_empty_contract(area: &super::parse::Area) -> super::Result<()> {
    debug_assert!(!area.name.is_empty());
    debug_assert!(!super::FAILURE_HANDOFF_FIELD.is_empty());

    require_non_empty(NonEmpty {
        context: &area.name,
        field: super::MEMBERS_FIELD,
        values: &area.members,
    })?;
    require_non_empty(NonEmpty {
        context: &area.name,
        field: super::RAILS_FIELD,
        values: &area
            .rails
            .iter()
            .map(|rail| rail.command.clone())
            .collect::<Vec<_>>(),
    })?;
    for rail in &area.rails {
        require_rail_has_non_empty_contract(&area.name, rail)?;
    }
    require_non_empty(NonEmpty {
        context: &area.name,
        field: super::POSITIVE_CASES_FIELD,
        values: &area.positive_cases,
    })?;
    require_non_empty(NonEmpty {
        context: &area.name,
        field: super::NEGATIVE_CASES_FIELD,
        values: &area.negative_cases,
    })?;
    if area.failure_handoff.trim().is_empty() {
        return Err(super::Error::EmptyField {
            context: area.name.clone(),
            field: super::FAILURE_HANDOFF_FIELD,
        });
    }
    Ok(())
}

fn require_rail_has_non_empty_contract(
    area_name: &str,
    rail: &super::parse::Rail,
) -> super::Result<()> {
    debug_assert!(!area_name.is_empty());
    debug_assert!(!rail.name.is_empty());

    let context = format!("{area_name} rail {}", rail.name);
    require_string(&context, super::NAME_FIELD, &rail.name)?;
    require_string(&context, super::COMMAND_FIELD, &rail.command)?;
    require_string(&context, super::KIND_FIELD, &rail.kind)?;
    require_non_empty(NonEmpty {
        context: &context,
        field: super::EVIDENCE_FIELD,
        values: &rail.evidence,
    })?;
    require_evidence_paths(&context, &rail.evidence)
}

fn require_evidence_paths(context: &str, paths: &[String]) -> super::Result<()> {
    debug_assert!(!context.is_empty());

    for path in paths {
        if let Some(reason) = invalid_evidence_path_reason(path) {
            return Err(super::Error::InvalidEvidencePath {
                context: context.to_string(),
                path: path.clone(),
                reason,
            });
        }
    }
    Ok(())
}

fn invalid_evidence_path_reason(path: &str) -> Option<&'static str> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Some(super::EVIDENCE_PATH_REASON_BLANK);
    }
    if trimmed != path {
        return Some(super::EVIDENCE_PATH_REASON_WHITESPACE);
    }
    if path.starts_with('/') {
        return Some(super::EVIDENCE_PATH_REASON_ABSOLUTE);
    }
    if path.starts_with('~') {
        return Some(super::EVIDENCE_PATH_REASON_HOME_RELATIVE);
    }
    if path.contains(super::URL_SCHEME_MARKER) {
        return Some(super::EVIDENCE_PATH_REASON_URL);
    }
    if path.contains('\\') {
        return Some(super::EVIDENCE_PATH_REASON_BACKSLASH);
    }
    for segment in path.split('/') {
        if segment.is_empty() {
            return Some(super::EVIDENCE_PATH_REASON_EMPTY_SEGMENT);
        }
        if segment == super::PARENT_DIRECTORY_SEGMENT {
            return Some(super::EVIDENCE_PATH_REASON_TRAVERSAL);
        }
        if segment == super::CURRENT_DIRECTORY_SEGMENT {
            return Some(super::EVIDENCE_PATH_REASON_CURRENT_SEGMENT);
        }
    }
    None
}

fn require_string(context: &str, field: &'static str, value: &str) -> super::Result<()> {
    if value.trim().is_empty() {
        Err(super::Error::EmptyField {
            context: context.to_string(),
            field,
        })
    } else {
        Ok(())
    }
}

fn require_non_empty(check: NonEmpty<'_>) -> super::Result<()> {
    if check.values.is_empty() || check.values.iter().any(|value| value.trim().is_empty()) {
        Err(super::Error::EmptyField {
            context: check.context.to_string(),
            field: check.field,
        })
    } else {
        Ok(())
    }
}

fn require_all_tokens(tokens: TokenSet<'_>) -> super::Result<()> {
    for token in tokens.tokens {
        require_token(TokenNeedle {
            artifact: tokens.artifact,
            text: tokens.text,
            token,
        })?;
    }
    Ok(())
}

fn require_token(needle: TokenNeedle<'_>) -> super::Result<()> {
    if needle.text.contains(needle.token) {
        Ok(())
    } else {
        Err(super::Error::MissingToken {
            artifact: needle.artifact,
            token: needle.token,
        })
    }
}
