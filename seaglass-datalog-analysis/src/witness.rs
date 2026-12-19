//! Bounded, deterministic derivation witnesses.
//!
//! Each derived fact keeps the first derivation found in evaluation order.
//! Its round is the fact's minimal derivation height, so following stored
//! premises always reaches supplied records and never cycles.

/// Inputs to explanation building.
pub(crate) struct Context<'r, 'a> {
    pub(crate) plan: &'r crate::compile::Plan,
    pub(crate) store: &'r crate::engine::facts::Store<'a>,
    pub(crate) node_ids: &'r [String],
    pub(crate) disclosure: crate::findings::Disclosure,
    pub(crate) max_steps: u32,
}

impl Context<'_, '_> {
    fn relation_name(&self, relation: u32) -> String {
        self.plan
            .relations
            .get(crate::widen(relation))
            .map(|plan| plan.name.clone())
            .unwrap_or_default()
    }

    /// Reference to one supplied row occurrence.
    pub(crate) fn record_ref(&self, record: crate::domain::RecordId) -> crate::findings::RecordRef {
        crate::findings::RecordRef {
            relation: self.relation_name(record.input),
            node_id: self.node_ids.get(crate::widen(record.input)).cloned().unwrap_or_default(),
            position: u64::from(record.position),
            original_row: self.store.input_row(record).and_then(|row| row.original_row),
        }
    }

    /// Values of a fact, only under disclosure.
    pub(crate) fn disclosed(&self, fact: u32) -> Option<Vec<crate::domain::Value>> {
        let is_disclosed = self.disclosure == crate::findings::Disclosure::Included;
        is_disclosed.then(|| self.store.values(fact).to_vec())
    }
}

/// Initial step buffer reservation; explanations grow up to the step bound.
const INITIAL_STEP_RESERVATION: u32 = 16;

/// Caller-supplied explanation step bound, named so it cannot be swapped with a
/// record index at a call site.
#[derive(Debug, Clone, Copy)]
struct StepBound(u32);

impl StepBound {
    const fn of(steps: u32) -> Self {
        Self(steps)
    }

    const fn get(self) -> u32 {
        self.0
    }
}

/// Breadth-first step assignment under the step bound.
struct Steps {
    order: Vec<u32>,
    assigned: std::collections::HashMap<u32, u32>,
    max_steps: u32,
    is_truncated: bool,
}

impl Steps {
    fn new(root: u32, bound: StepBound) -> Self {
        let max_steps = bound.get();
        let mut order = Vec::with_capacity(crate::widen(max_steps.min(INITIAL_STEP_RESERVATION)));
        order.push(root);
        let mut assigned = std::collections::HashMap::new();
        assigned.insert(root, 0);
        Self {
            order,
            assigned,
            max_steps,
            is_truncated: false,
        }
    }

    /// Step index of `fact`, assigning a new one while the bound allows.
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "the method mutates a HashMap and a Vec, neither of which is const-callable"
        )
    )]
    fn assign(&mut self, fact: u32) -> Option<u32> {
        if let Some(step) = self.assigned.get(&fact) {
            return Some(*step);
        }
        let step = u32::try_from(self.order.len())
            .ok()
            .filter(|step| *step < self.max_steps);
        let Some(step) = step else {
            self.is_truncated = true;
            return None;
        };
        self.order.push(fact);
        self.assigned.insert(fact, step);
        Some(step)
    }
}

/// Explain one derived fact.
pub(crate) fn explanation(context: &Context<'_, '_>, root: u32) -> crate::findings::Explanation {
    let max_steps = context.max_steps.max(1);
    let mut assignment = Steps::new(root, StepBound::of(max_steps));
    let mut steps = Vec::with_capacity(crate::widen(max_steps.min(INITIAL_STEP_RESERVATION)));
    let mut cursor = 0;
    while let Some(fact) = assignment.order.get(cursor).copied() {
        cursor = cursor.saturating_add(1);
        let Some(stored) = context.store.fact(fact) else {
            break;
        };
        let (derivation, premise_facts) = derivation(context, &stored.origin);
        let premises = premise_facts.iter().map(|premise| assignment.assign(*premise)).collect();
        steps.push(crate::findings::Step {
            relation: context.relation_name(stored.relation),
            derivation,
            premises,
            values: context.disclosed(fact),
        });
    }
    debug_assert_eq!(steps.len(), assignment.order.len());
    debug_assert!(steps.len() <= crate::widen(max_steps));
    finish(steps, assignment.is_truncated, max_steps)
}

pub(crate) fn derivation<'s>(
    context: &Context<'_, '_>,
    origin: &'s crate::engine::facts::Origin,
) -> (crate::findings::Derivation, &'s [u32]) {
    match origin {
        crate::engine::facts::Origin::Input(record) => {
            (crate::findings::Derivation::Record(context.record_ref(*record)), &[])
        }
        crate::engine::facts::Origin::Derived {
            rule,
            premises,
            round,
        } => {
            let rule = context
                .plan
                .rules
                .get(crate::widen(*rule))
                .map(|plan| plan.id.clone())
                .unwrap_or_default();
            let derivation = crate::findings::Derivation::Rule { rule, round: *round };
            (derivation, premises)
        }
    }
}

pub(crate) fn finish(
    steps: Vec<crate::findings::Step>,
    is_truncated: bool,
    max_steps: u32,
) -> crate::findings::Explanation {
    let mut records: Vec<crate::findings::RecordRef> = steps
        .iter()
        .filter_map(|step| match &step.derivation {
            crate::findings::Derivation::Record(record) => Some(record.clone()),
            crate::findings::Derivation::Rule { .. } => None,
        })
        .collect();
    records.sort();
    records.dedup();
    let completeness = if is_truncated {
        crate::findings::ExplanationCompleteness::Truncated { max_steps }
    } else {
        crate::findings::ExplanationCompleteness::Complete
    };
    debug_assert!(records.len() <= steps.len());
    debug_assert!(is_truncated || steps.iter().flat_map(|step| &step.premises).all(Option::is_some));
    crate::findings::Explanation {
        steps,
        records,
        completeness,
    }
}
