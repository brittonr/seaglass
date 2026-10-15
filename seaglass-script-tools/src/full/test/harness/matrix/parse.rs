#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(super) struct Matrix {
    pub(super) required_coverage_kinds: Vec<String>,
    #[serde(rename = "workspace_areas")]
    pub(super) areas: Vec<Area>,
    pub(super) cross_cutting_rails: Vec<Rail>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(super) struct Area {
    #[serde(rename = "area")]
    pub(super) name: String,
    pub(super) members: Vec<String>,
    pub(super) rails: Vec<Rail>,
    pub(super) positive_cases: Vec<String>,
    pub(super) negative_cases: Vec<String>,
    pub(super) failure_handoff: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub(super) struct Rail {
    pub(super) name: String,
    pub(super) command: String,
    pub(super) kind: String,
    pub(super) default_local: bool,
    pub(super) evidence: Vec<String>,
}

pub(super) fn matrix(policy: &str) -> super::Result<Matrix> {
    debug_assert!(policy.is_char_boundary(policy.len()));
    debug_assert!(!super::REQUIRED_COVERAGE_KINDS_FIELD.is_empty());

    Ok(Matrix {
        required_coverage_kinds: required_coverage_kinds(policy)?,
        areas: areas(policy)?,
        cross_cutting_rails: cross_cutting_rails(policy)?,
    })
}

pub(super) fn matrix_from_canonical_value(value: serde_json::Value) -> super::Result<Matrix> {
    serde_json::from_value(value).map_err(|source| super::Error::PolicyCanonicalSchema {
        path: super::MATRIX_POLICY_PATH,
        source,
    })
}

pub(super) fn workspace_members(manifest: &str) -> super::Result<Vec<String>> {
    let manifest_without_comments = strip_line_comments(manifest);
    let body = super::scan::array_body(super::scan::FieldLookup {
        text: &manifest_without_comments,
        ctx: super::scan::FieldCtx {
            context: super::WORKSPACE_MANIFEST_PATH,
            field: super::WORKSPACE_MEMBERS_FIELD,
        },
    })?;
    let members = super::strings::quoted(body);
    if members.is_empty() {
        return Err(super::Error::EmptyWorkspaceMembers);
    }
    Ok(members)
}

fn required_coverage_kinds(policy: &str) -> super::Result<Vec<String>> {
    super::strings::array(super::strings::ParseLookup {
        record: policy,
        ctx: super::scan::FieldCtx {
            context: super::MATRIX_POLICY_PATH,
            field: super::REQUIRED_COVERAGE_KINDS_FIELD,
        },
    })
}

pub(super) fn areas(policy: &str) -> super::Result<Vec<Area>> {
    debug_assert!(policy.is_char_boundary(policy.len()));
    debug_assert!(!super::WORKSPACE_AREAS_FIELD.is_empty());

    let context = super::MATRIX_POLICY_PATH.to_string();
    let body = super::scan::array_body(super::scan::FieldLookup {
        text: policy,
        ctx: super::scan::FieldCtx {
            context: &context,
            field: super::WORKSPACE_AREAS_FIELD,
        },
    })?;
    let area_blocks = super::scan::record_blocks(super::scan::BlockLookup {
        body,
        ctx: super::scan::FieldCtx {
            context: &context,
            field: super::WORKSPACE_AREAS_FIELD,
        },
    })?;
    if area_blocks.is_empty() {
        return Err(super::Error::EmptyWorkspaceAreas);
    }

    area_blocks.into_iter().map(area).collect()
}

fn area(area_record: &str) -> super::Result<Area> {
    debug_assert!(area_record.is_char_boundary(area_record.len()));
    debug_assert!(!super::AREA_FIELD.is_empty());

    let name = super::strings::field(super::strings::ParseLookup {
        record: area_record,
        ctx: super::scan::FieldCtx {
            context: "workspace area",
            field: super::AREA_FIELD,
        },
    })?;
    let members = super::strings::array(super::strings::ParseLookup {
        record: area_record,
        ctx: super::scan::FieldCtx {
            context: &name,
            field: super::MEMBERS_FIELD,
        },
    })?;
    let rails_body = super::scan::array_body(super::scan::FieldLookup {
        text: area_record,
        ctx: super::scan::FieldCtx {
            context: &name,
            field: super::RAILS_FIELD,
        },
    })?;
    let rail_blocks = super::scan::record_blocks(super::scan::BlockLookup {
        body: rails_body,
        ctx: super::scan::FieldCtx {
            context: &name,
            field: super::RAILS_FIELD,
        },
    })?;
    if rail_blocks.is_empty() {
        return Err(super::Error::EmptyField {
            context: name,
            field: super::RAILS_FIELD,
        });
    }

    let rails = rails(RailRecords {
        blocks: &rail_blocks,
        owner_context: &name,
    })?;

    Ok(Area {
        positive_cases: super::strings::array(super::strings::ParseLookup {
            record: area_record,
            ctx: super::scan::FieldCtx {
                context: &name,
                field: super::POSITIVE_CASES_FIELD,
            },
        })?,
        negative_cases: super::strings::array(super::strings::ParseLookup {
            record: area_record,
            ctx: super::scan::FieldCtx {
                context: &name,
                field: super::NEGATIVE_CASES_FIELD,
            },
        })?,
        failure_handoff: super::strings::field(super::strings::ParseLookup {
            record: area_record,
            ctx: super::scan::FieldCtx {
                context: &name,
                field: super::FAILURE_HANDOFF_FIELD,
            },
        })?,
        name,
        members,
        rails,
    })
}

struct RailRecords<'a> {
    blocks: &'a [&'a str],
    owner_context: &'a str,
}

fn rails(records: RailRecords<'_>) -> super::Result<Vec<Rail>> {
    debug_assert!(!records.owner_context.is_empty());
    debug_assert!(!records.blocks.is_empty());

    let mut rails = Vec::with_capacity(records.blocks.len());
    for rail_record in records.blocks {
        rails.push(rail(rail_record, records.owner_context)?);
    }
    Ok(rails)
}

fn rail(rail_record: &str, owner_context: &str) -> super::Result<Rail> {
    debug_assert!(rail_record.is_char_boundary(rail_record.len()));
    debug_assert!(!owner_context.is_empty());

    let rail_context = format!("{owner_context} rail");
    Ok(Rail {
        name: super::strings::field(super::strings::ParseLookup {
            record: rail_record,
            ctx: super::scan::FieldCtx {
                context: &rail_context,
                field: super::NAME_FIELD,
            },
        })?,
        command: super::strings::field(super::strings::ParseLookup {
            record: rail_record,
            ctx: super::scan::FieldCtx {
                context: &rail_context,
                field: super::COMMAND_FIELD,
            },
        })?,
        kind: super::strings::field(super::strings::ParseLookup {
            record: rail_record,
            ctx: super::scan::FieldCtx {
                context: &rail_context,
                field: super::KIND_FIELD,
            },
        })?,
        default_local: super::strings::bool_field(super::strings::ParseLookup {
            record: rail_record,
            ctx: super::scan::FieldCtx {
                context: &rail_context,
                field: super::DEFAULT_LOCAL_FIELD,
            },
        })?,
        evidence: super::strings::array(super::strings::ParseLookup {
            record: rail_record,
            ctx: super::scan::FieldCtx {
                context: &rail_context,
                field: super::EVIDENCE_FIELD,
            },
        })?,
    })
}

pub(super) fn cross_cutting_rails(policy: &str) -> super::Result<Vec<Rail>> {
    debug_assert!(policy.is_char_boundary(policy.len()));
    debug_assert!(!super::CROSS_CUTTING_RAILS_FIELD.is_empty());

    let context = super::MATRIX_POLICY_PATH.to_string();
    let body = super::scan::array_body(super::scan::FieldLookup {
        text: policy,
        ctx: super::scan::FieldCtx {
            context: &context,
            field: super::CROSS_CUTTING_RAILS_FIELD,
        },
    })?;
    let rail_blocks = super::scan::record_blocks(super::scan::BlockLookup {
        body,
        ctx: super::scan::FieldCtx {
            context: &context,
            field: super::CROSS_CUTTING_RAILS_FIELD,
        },
    })?;
    if rail_blocks.is_empty() {
        return Err(super::Error::EmptyCrossCuttingRails);
    }

    rails(RailRecords {
        blocks: &rail_blocks,
        owner_context: "cross-cutting",
    })
}

pub(super) fn strip_line_comments(text: &str) -> String {
    debug_assert!(text.is_char_boundary(text.len()));
    debug_assert!(text.len() >= text.chars().count());

    let mut stripped = String::with_capacity(text.len());
    let mut is_inside_string = false;
    let mut is_escaped = false;
    let mut is_inside_comment = false;

    for character in text.chars() {
        if is_inside_comment {
            if character == '\n' {
                is_inside_comment = false;
                stripped.push(character);
            }
            continue;
        }

        if is_inside_string {
            stripped.push(character);
            match (is_escaped, character) {
                (true, _) => is_escaped = false,
                (false, '\\') => is_escaped = true,
                (false, '"') => is_inside_string = false,
                (false, _) => {}
            }
            continue;
        }

        match character {
            '#' => is_inside_comment = true,
            '"' => {
                is_inside_string = true;
                stripped.push(character);
            }
            _ => stripped.push(character),
        }
    }

    stripped
}
