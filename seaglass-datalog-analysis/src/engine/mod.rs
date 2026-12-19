//! Bounded semi-naive evaluation to a fixpoint over one set of snapshots.
//!
//! Every run starts from the supplied snapshots alone; nothing is carried over
//! from an earlier run, so an edited or deleted record cannot keep supporting a
//! conclusion.

pub(crate) mod facts;
mod join;
mod round;

/// Why evaluation stopped before a fixpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    Exhausted(crate::budget::Resource),
    Internal(&'static str),
}

/// Work, tuple and memory accounting against [`crate::budget::Limits`].
#[derive(Debug)]
pub(crate) struct Meter {
    limits: crate::budget::Limits,
    work: u64,
    peak_bytes: u64,
}

impl Meter {
    const fn new(limits: crate::budget::Limits) -> Self {
        Self {
            limits,
            work: 0,
            peak_bytes: 0,
        }
    }

    const fn charge_work(&mut self) -> Result<(), Stop> {
        self.work = self.work.saturating_add(1);
        if self.work > self.limits.max_work {
            return Err(Stop::Exhausted(crate::budget::Resource::Work));
        }
        Ok(())
    }

    const fn check_derived(&self, derived: u64) -> Result<(), Stop> {
        if derived > self.limits.max_derived_tuples {
            return Err(Stop::Exhausted(crate::budget::Resource::DerivedTuples));
        }
        Ok(())
    }

    const fn check_memory(&mut self, bytes: u64) -> Result<(), Stop> {
        if bytes > self.peak_bytes {
            self.peak_bytes = bytes;
        }
        if bytes > self.limits.max_memory_bytes {
            return Err(Stop::Exhausted(crate::budget::Resource::Memory));
        }
        Ok(())
    }
}

/// Result of one evaluation: the store as far as it got, and why it stopped.
#[derive(Debug)]
pub(crate) struct Fixpoint<'a> {
    pub(crate) store: facts::Store<'a>,
    pub(crate) rounds: u32,
    pub(crate) work: u64,
    pub(crate) peak_bytes: u64,
    /// `None` when the fixpoint was reached.
    pub(crate) stop: Option<Stop>,
}

/// Evaluate `plan` over `inputs` (one relation per plan input, in order).
pub(crate) fn evaluate<'a>(
    plan: &crate::compile::Plan,
    inputs: Vec<&'a crate::snapshot::Relation>,
    limits: crate::budget::Limits,
) -> Fixpoint<'a> {
    debug_assert_eq!(inputs.len(), crate::widen(plan.input_count));
    let mut store = facts::Store::new(plan, inputs);
    let mut meter = Meter::new(limits);
    let mut rounds = 0;
    let outcome = store
        .load_inputs(limits.max_input_facts)
        .and_then(|()| meter.check_memory(store.estimated_bytes()))
        .and_then(|()| run_rounds(plan, &mut store, &mut meter, &mut rounds));
    debug_assert!(meter.work <= limits.max_work.saturating_add(1));
    Fixpoint {
        store,
        rounds,
        work: meter.work,
        peak_bytes: meter.peak_bytes,
        stop: outcome.err(),
    }
}

fn run_rounds(
    plan: &crate::compile::Plan,
    store: &mut facts::Store<'_>,
    meter: &mut Meter,
    rounds: &mut u32,
) -> Result<(), Stop> {
    let mut window = join::Window {
        delta_start: 0,
        delta_end: store.fact_count(),
    };
    for round in 1..=u32::MAX {
        let mut pending = round::Pending::new(plan.relations.len());
        for (rule, rule_id) in plan.rules.iter().zip(0_u32..) {
            apply_rule(rule, rule_id, (store, window), meter, &mut pending)?;
        }
        *rounds = round;
        if pending.is_empty() {
            return Ok(());
        }
        window.delta_start = window.delta_end;
        for fact in pending.into_facts() {
            let origin = facts::Origin::Derived {
                rule: fact.rule,
                premises: fact.premises,
                round,
            };
            store.insert_derived(fact.relation, fact.values, origin)?;
        }
        window.delta_end = store.fact_count();
        debug_assert!(window.delta_end > window.delta_start, "a non-empty round adds facts");
        meter.check_memory(store.estimated_bytes())?;
    }
    Err(Stop::Internal("round counter exhausted"))
}

/// Apply `rule` once per body atom that has facts in the current delta.
fn apply_rule(
    rule: &crate::compile::RulePlan,
    rule_id: u32,
    (store, window): (&facts::Store<'_>, join::Window),
    meter: &mut Meter,
    pending: &mut round::Pending,
) -> Result<(), Stop> {
    debug_assert!(window.delta_start <= window.delta_end);
    for (atom, delta) in rule.atoms.iter().zip(0_u32..) {
        let delta_facts = store.relation_facts(atom.relation);
        let has_delta = delta_facts
            .get(delta_facts.partition_point(|id| *id < window.delta_start))
            .is_some_and(|id| *id < window.delta_end);
        if !has_delta {
            continue;
        }
        let application = join::Application {
            rule,
            rule_id,
            delta,
            window,
            store,
        };
        join::apply(&application, meter, pending)?;
    }
    debug_assert!(meter.work <= meter.limits.max_work);
    Ok(())
}
