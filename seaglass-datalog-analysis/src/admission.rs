//! Input admission: match supplied slots to declared input relations and
//! classify each one before any evaluation starts.

/// Admission result.
pub(crate) struct Admitted<'a> {
    pub(crate) reports: Vec<crate::findings::InputReport>,
    /// One relation per declared input, in declaration order, when every input
    /// is usable; otherwise the blocking outcome.
    pub(crate) relations: Result<Vec<&'a crate::snapshot::Relation>, crate::findings::Outcome>,
    /// Producing node per declared input, in declaration order.
    pub(crate) node_ids: Vec<String>,
}

/// Bound identities of every supplied slot, in slot order.
pub(crate) fn bound_inputs(slots: &[crate::snapshot::InputSlot]) -> Vec<crate::findings::BoundInput> {
    slots
        .iter()
        .map(|slot| crate::findings::BoundInput {
            relation: slot.relation.clone(),
            node_id: slot.node_id.clone(),
            fact_digest: match &slot.supplied {
                crate::snapshot::Supplied::Complete(relation) => Some(relation.digest().to_string()),
                crate::snapshot::Supplied::Partial { .. } | crate::snapshot::Supplied::Unavailable(_) => None,
            },
        })
        .collect()
}

/// Classify every declared input and every undeclared slot.
pub(crate) fn admit<'a>(
    plan: &crate::compile::Plan,
    schema_version: u32,
    slots: &'a [crate::snapshot::InputSlot],
) -> Admitted<'a> {
    let inputs = plan.relations.iter().take(crate::widen(plan.input_count));
    let mut reports = Vec::with_capacity(slots.len().max(crate::widen(plan.input_count)));
    let mut relations = Vec::with_capacity(crate::widen(plan.input_count));
    let mut node_ids = Vec::with_capacity(crate::widen(plan.input_count));
    for relation_plan in inputs {
        let mut matching = slots.iter().filter(|slot| slot.relation == relation_plan.name);
        let first = matching.next();
        let is_duplicate = matching.next().is_some();
        let (status, usable) = match first {
            None => (crate::findings::InputStatus::Missing, None),
            Some(_) if is_duplicate => (crate::findings::InputStatus::Duplicate, None),
            Some(slot) => classify(slot, relation_plan, schema_version),
        };
        node_ids.push(first.map(|slot| slot.node_id.clone()).unwrap_or_default());
        relations.extend(usable);
        reports.push(crate::findings::InputReport {
            relation: relation_plan.name.clone(),
            node_id: first.map(|slot| slot.node_id.clone()),
            status,
        });
    }
    reports.extend(undeclared(plan, slots));
    let blocking = blocking_outcome(&reports);
    debug_assert!(blocking.is_some() || relations.len() == crate::widen(plan.input_count));
    debug_assert_eq!(node_ids.len(), crate::widen(plan.input_count));
    Admitted {
        reports,
        relations: blocking.map_or(Ok(relations), Err),
        node_ids,
    }
}

pub(crate) fn undeclared<'s>(
    plan: &'s crate::compile::Plan,
    slots: &'s [crate::snapshot::InputSlot],
) -> impl Iterator<Item = crate::findings::InputReport> + 's {
    let inputs = plan.relations.get(..crate::widen(plan.input_count)).unwrap_or(&[]);
    slots
        .iter()
        .filter(|slot| inputs.iter().all(|relation| relation.name != slot.relation))
        .map(|slot| crate::findings::InputReport {
            relation: slot.relation.clone(),
            node_id: Some(slot.node_id.clone()),
            status: crate::findings::InputStatus::Undeclared,
        })
}

pub(crate) fn classify<'a>(
    slot: &'a crate::snapshot::InputSlot,
    relation_plan: &crate::compile::RelationPlan,
    schema_version: u32,
) -> (crate::findings::InputStatus, Option<&'a crate::snapshot::Relation>) {
    let relation = match &slot.supplied {
        crate::snapshot::Supplied::Complete(relation) => relation,
        crate::snapshot::Supplied::Partial {
            chunks_received,
            chunks_total,
        } => {
            let status = crate::findings::InputStatus::Partial {
                chunks_received: *chunks_received,
                chunks_total: *chunks_total,
            };
            return (status, None);
        }
        crate::snapshot::Supplied::Unavailable(reason) => {
            return (crate::findings::InputStatus::Unavailable(*reason), None);
        }
    };
    if let Some(status) = complete_status(slot, relation, relation_plan, schema_version) {
        return (status, None);
    }
    debug_assert_eq!(relation.columns(), relation_plan.columns.as_slice());
    debug_assert_eq!(relation.digest(), slot.expected_digest);
    let rows = relation.row_count();
    if rows == 0 {
        return (crate::findings::InputStatus::CompleteEmpty, Some(relation));
    }
    (crate::findings::InputStatus::Complete { rows }, Some(relation))
}

/// The blocking status of a complete snapshot, if any.
pub(crate) fn complete_status(
    slot: &crate::snapshot::InputSlot,
    relation: &crate::snapshot::Relation,
    relation_plan: &crate::compile::RelationPlan,
    schema_version: u32,
) -> Option<crate::findings::InputStatus> {
    if relation.schema_version() != schema_version {
        return Some(crate::findings::InputStatus::SchemaVersion {
            expected: schema_version,
            supplied: relation.schema_version(),
        });
    }
    if relation.columns() != relation_plan.columns.as_slice() {
        return Some(crate::findings::InputStatus::ColumnMismatch);
    }
    if relation.digest() != slot.expected_digest {
        return Some(crate::findings::InputStatus::Stale {
            expected_digest: slot.expected_digest.clone(),
        });
    }
    first_unavailable_read(relation, &relation_plan.read)
}

/// The first read column holding `Unavailable` cells, with its cell count.
pub(crate) fn first_unavailable_read(
    relation: &crate::snapshot::Relation,
    read: &[bool],
) -> Option<crate::findings::InputStatus> {
    read.iter().zip(0_u32..).filter(|(is_read, _)| **is_read).find_map(|(_, column)| {
        let cells = relation
            .rows()
            .iter()
            .filter(|row| row.values.get(crate::widen(column)) == Some(&crate::domain::Value::Unavailable))
            .count() as u64;
        (cells > 0).then_some(crate::findings::InputStatus::UnavailableValues { column, cells })
    })
}

/// Outcome that prevents evaluation, by severity: unsupported, stale, unavailable.
fn blocking_outcome(reports: &[crate::findings::InputReport]) -> Option<crate::findings::Outcome> {
    let has = |predicate: fn(&crate::findings::InputStatus) -> bool| {
        reports.iter().any(|report| predicate(&report.status))
    };
    if has(is_unsupported) {
        return Some(crate::findings::Outcome::UnsupportedInputs);
    }
    if has(|status| matches!(status, crate::findings::InputStatus::Stale { .. })) {
        return Some(crate::findings::Outcome::StaleInputs);
    }
    if has(is_unavailable) {
        return Some(crate::findings::Outcome::UnavailableInputs);
    }
    None
}

const fn is_unsupported(status: &crate::findings::InputStatus) -> bool {
    matches!(
        status,
        crate::findings::InputStatus::SchemaVersion { .. }
            | crate::findings::InputStatus::ColumnMismatch
            | crate::findings::InputStatus::Duplicate
            | crate::findings::InputStatus::Undeclared
    )
}

const fn is_unavailable(status: &crate::findings::InputStatus) -> bool {
    matches!(
        status,
        crate::findings::InputStatus::Missing
            | crate::findings::InputStatus::Unavailable(_)
            | crate::findings::InputStatus::Partial { .. }
            | crate::findings::InputStatus::UnavailableValues { .. }
    )
}
