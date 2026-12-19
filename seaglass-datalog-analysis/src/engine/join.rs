//! Semi-naive rule application with an explicit frame stack.
//!
//! For delta atom `d`, atoms before `d` read facts older than the current delta,
//! atom `d` reads the delta, and atoms after `d` read every fact up to the delta
//! end. Each premise combination containing a delta fact is visited exactly once.

/// Fact-identifier window of one semi-naive round.
#[derive(Debug, Clone, Copy)]
pub(super) struct Window {
    pub(super) delta_start: u32,
    pub(super) delta_end: u32,
}

/// One rule application request.
pub(super) struct Application<'p, 's, 'a> {
    pub(super) rule: &'p crate::compile::RulePlan,
    pub(super) rule_id: u32,
    pub(super) delta: u32,
    pub(super) window: Window,
    pub(super) store: &'s super::facts::Store<'a>,
}

/// Scratch buffers reused across one rule application.
struct Scratch {
    slots: Vec<crate::domain::Value>,
    premises: Vec<u32>,
    key: Vec<crate::domain::Value>,
    head: Vec<crate::domain::Value>,
}

/// Apply one rule for one delta atom, adding new head tuples to `pending`.
pub(super) fn apply(
    application: &Application<'_, '_, '_>,
    meter: &mut super::Meter,
    pending: &mut super::round::Pending,
) -> Result<(), super::Stop> {
    let rule = application.rule;
    let atom_count = rule.atoms.len();
    debug_assert!(crate::widen(application.delta) < atom_count);
    let mut scratch = Scratch {
        slots: vec![crate::domain::Value::Null; crate::widen(rule.slots)],
        premises: vec![0; atom_count],
        key: Vec::with_capacity(atom_count),
        head: Vec::with_capacity(rule.head.len()),
    };
    let mut frames: Vec<(&[u32], usize)> = Vec::with_capacity(atom_count);
    frames.push((candidates(application, 0, &mut scratch), 0));
    while let Some(depth) = frames.len().checked_sub(1) {
        let Some(top) = frames.last_mut() else {
            break;
        };
        let Some(fact) = top.0.get(top.1).copied() else {
            frames.pop();
            continue;
        };
        top.1 = top.1.saturating_add(1);
        meter.charge_work()?;
        let Some(atom) = rule.atoms.get(depth) else {
            return Err(super::Stop::Internal("frame depth exceeds rule atoms"));
        };
        if !bind_atom(application.store, atom, fact, &mut scratch.slots) {
            continue;
        }
        if let Some(premise) = scratch.premises.get_mut(depth) {
            *premise = fact;
        }
        let next = depth.saturating_add(1);
        if next < atom_count {
            frames.push((candidates(application, next, &mut scratch), 0));
            continue;
        }
        emit(application, &mut scratch, meter, pending)?;
    }
    debug_assert_eq!(frames.len(), 0);
    Ok(())
}

/// Candidate facts for atom `depth`, restricted to its semi-naive window.
fn candidates<'s>(
    application: &Application<'_, 's, '_>,
    depth: usize,
    scratch: &mut Scratch,
) -> &'s [u32] {
    let Some(atom) = application.rule.atoms.get(depth) else {
        return &[];
    };
    let store = application.store;
    let all = match atom.index {
        Some(index) => {
            scratch.key.clear();
            for (_, operand) in &atom.key {
                scratch
                    .key
                    .push(operand_value(operand, &scratch.slots).clone());
            }
            store.indexed(index, &scratch.key)
        }
        None => store.relation_facts(atom.relation),
    };
    let window = application.window;
    let (low, high) = match depth.cmp(&crate::widen(application.delta)) {
        std::cmp::Ordering::Less => (0, window.delta_start),
        std::cmp::Ordering::Equal => (window.delta_start, window.delta_end),
        std::cmp::Ordering::Greater => (0, window.delta_end),
    };
    let start = all.partition_point(|id| *id < low);
    let end = all.partition_point(|id| *id < high);
    debug_assert!(start <= end);
    debug_assert!(all.first() <= all.last(), "index lists are sorted");
    all.get(start..end).unwrap_or(&[])
}

/// Value of a bound slot or constant operand.
pub(super) fn operand_value<'v>(
    operand: &'v crate::compile::Operand,
    slots: &'v [crate::domain::Value],
) -> &'v crate::domain::Value {
    match operand {
        crate::compile::Operand::Slot(slot) => slots
            .get(crate::widen(*slot))
            .unwrap_or(&crate::domain::Value::Null),
        crate::compile::Operand::Const(value) => value,
    }
}

/// Match one fact against an atom, binding first occurrences, then apply the
/// comparisons that become decidable after this atom.
pub(super) fn bind_atom(
    store: &super::facts::Store<'_>,
    atom: &crate::compile::AtomPlan,
    fact: u32,
    slots: &mut [crate::domain::Value],
) -> bool {
    let values = store.values(fact);
    debug_assert_eq!(values.len(), atom.terms.len());
    let is_match = atom
        .terms
        .iter()
        .zip(values)
        .all(|(term, value)| bind_term(term, value, slots));
    if !is_match {
        return false;
    }
    if let Some(term) = &atom.record {
        let origin = store.fact(fact).map(|item| &item.origin);
        let Some(super::facts::Origin::Input(record)) = origin else {
            return false;
        };
        if !bind_term(term, &crate::domain::Value::Record(*record), slots) {
            return false;
        }
    }
    atom.filters.iter().all(|filter| {
        let is_equal = operand_value(&filter.left, slots) == operand_value(&filter.right, slots);
        is_equal == filter.is_equality
    })
}

/// Match one cell; `Null` and `Unavailable` match only `Ignore`.
pub(super) fn bind_term(
    term: &crate::compile::TermPlan,
    value: &crate::domain::Value,
    slots: &mut [crate::domain::Value],
) -> bool {
    if !value.is_matchable() {
        return matches!(term, crate::compile::TermPlan::Ignore);
    }
    match term {
        crate::compile::TermPlan::Ignore => true,
        crate::compile::TermPlan::Const(expected) => expected == value,
        crate::compile::TermPlan::Check(slot) => slots.get(crate::widen(*slot)) == Some(value),
        crate::compile::TermPlan::Bind(slot) => {
            slots.get_mut(crate::widen(*slot)).is_some_and(|target| {
                target.clone_from(value);
                true
            })
        }
    }
}

fn emit(
    application: &Application<'_, '_, '_>,
    scratch: &mut Scratch,
    meter: &mut super::Meter,
    pending: &mut super::round::Pending,
) -> Result<(), super::Stop> {
    let rule = application.rule;
    scratch.head.clear();
    for operand in &rule.head {
        scratch
            .head
            .push(operand_value(operand, &scratch.slots).clone());
    }
    let store = application.store;
    if store.contains(rule.relation, &scratch.head)
        || pending.contains(rule.relation, &scratch.head)
    {
        return Ok(());
    }
    let derived = store
        .derived_count()
        .saturating_add(pending.count())
        .saturating_add(1);
    meter.check_derived(derived)?;
    let is_added = pending.add(super::round::PendingFact {
        relation: rule.relation,
        values: scratch.head.as_slice().into(),
        rule: application.rule_id,
        premises: scratch.premises.as_slice().into(),
    });
    meter.check_memory(
        store
            .estimated_bytes()
            .saturating_add(pending.estimated_bytes()),
    )?;
    debug_assert!(
        is_added,
        "pending insertion must follow the containment check"
    );
    Ok(())
}
