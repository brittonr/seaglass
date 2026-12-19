//! Request, evaluation and report assembly.

/// Caller-supplied revisions bound into every report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revisions {
    /// Pipeline/configuration revision the snapshots were produced under.
    pub pipeline: String,
    /// Revision of the rule set.
    pub rules: String,
}

/// One analysis request over explicitly supplied snapshots.
#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    /// Program to admit and evaluate.
    pub program: &'a crate::fragment::Program,
    /// Revisions to bind.
    pub revisions: &'a Revisions,
    /// One slot per supplied input.
    pub inputs: &'a [crate::snapshot::InputSlot],
    /// Evaluation and explanation bounds.
    pub limits: crate::budget::Limits,
    /// Whether reports carry record values.
    pub disclosure: crate::findings::Disclosure,
}

struct Evaluated<'a> {
    plan: crate::compile::Plan,
    fixpoint: crate::engine::Fixpoint<'a>,
    node_ids: Vec<String>,
}

enum State<'a> {
    Blocked(crate::findings::Outcome),
    Evaluated(Box<Evaluated<'a>>),
}

/// A finished evaluation; explanations are built by [`Evaluation::report`].
pub struct Evaluation<'a> {
    request: Request<'a>,
    binding: crate::findings::Binding,
    inputs: Vec<crate::findings::InputReport>,
    state: State<'a>,
}

/// The binding a report for `request` carries.
pub fn binding(request: &Request<'_>) -> crate::findings::Binding {
    crate::findings::Binding {
        pipeline_revision: request.revisions.pipeline.clone(),
        rule_revision: request.revisions.rules.clone(),
        program_digest: crate::digest::program(request.program),
        fact_schema_version: request.program.schema_version,
        evaluator_semantics: crate::EVALUATOR_SEMANTICS.to_string(),
        inputs: crate::admission::bound_inputs(request.inputs),
    }
}

/// Admit the program and inputs, then evaluate to a fixpoint or a bound.
pub fn evaluate(request: Request<'_>) -> Evaluation<'_> {
    let binding = binding(&request);
    let plan = match crate::compile::admit(request.program) {
        Ok(plan) => plan,
        Err(rejection) => {
            let outcome = crate::findings::Outcome::UnsupportedProgram(rejection);
            return Evaluation {
                request,
                binding,
                inputs: Vec::new(),
                state: State::Blocked(outcome),
            };
        }
    };
    let admitted = crate::admission::admit(&plan, request.program.schema_version, request.inputs);
    debug_assert!(admitted.reports.len() >= request.program.inputs.len());
    let state = match admitted.relations {
        Err(outcome) => State::Blocked(outcome),
        Ok(relations) => State::Evaluated(Box::new(Evaluated {
            fixpoint: crate::engine::evaluate(&plan, relations, request.limits),
            plan,
            node_ids: admitted.node_ids,
        })),
    };
    debug_assert_eq!(binding.inputs.len(), request.inputs.len());
    Evaluation {
        request,
        binding,
        inputs: admitted.reports,
        state,
    }
}

/// Evaluate and report in one call.
pub fn analyze(request: Request<'_>) -> crate::findings::AnalysisReport {
    evaluate(request).report()
}

impl Evaluation<'_> {
    /// Assemble the report, building explanations for listed violations.
    pub fn report(&self) -> crate::findings::AnalysisReport {
        let (outcome, stats, listing) = match &self.state {
            State::Blocked(outcome) => (outcome.clone(), empty_stats(), Listing::default()),
            State::Evaluated(evaluated) => {
                self.evaluated(&evaluated.plan, &evaluated.fixpoint, &evaluated.node_ids)
            }
        };
        crate::findings::AnalysisReport {
            binding: self.binding.clone(),
            inputs: self.inputs.clone(),
            outcome,
            violation_count: listing.count,
            violations: listing.violations,
            omitted_violations: listing.omitted,
            stats,
        }
    }

    pub(crate) fn evaluated(
        &self,
        plan: &crate::compile::Plan,
        fixpoint: &crate::engine::Fixpoint<'_>,
        node_ids: &[String],
    ) -> (crate::findings::Outcome, crate::findings::Stats, Listing) {
        let store = &fixpoint.store;
        let derived = store.derived_count();
        let stats = crate::findings::Stats {
            rounds: fixpoint.rounds,
            input_facts: u64::from(store.fact_count()).saturating_sub(derived),
            derived_tuples: derived,
            work: fixpoint.work,
            estimated_peak_bytes: fixpoint.peak_bytes.max(store.estimated_bytes()),
        };
        let facts = violation_facts(plan, store);
        let count = facts.len() as u64;
        let outcome = match fixpoint.stop {
            Some(crate::engine::Stop::Exhausted(resource)) => crate::findings::Outcome::Exhausted {
                resource,
                violations_so_far: count,
            },
            Some(crate::engine::Stop::Internal(detail)) => {
                crate::findings::Outcome::InternalError {
                    detail: detail.to_string(),
                }
            }
            None if facts.is_empty() => crate::findings::Outcome::NoViolations,
            None => crate::findings::Outcome::Violations,
        };
        if !outcome.is_complete() {
            return (outcome, stats, Listing::default());
        }
        let context = crate::witness::Context {
            plan,
            store,
            node_ids,
            disclosure: self.request.disclosure,
            max_steps: self.request.limits.max_explanation_steps,
        };
        let listed = crate::widen(self.request.limits.max_listed_violations).min(facts.len());
        let violations: Vec<crate::findings::Violation> = facts
            .iter()
            .take(listed)
            .map(|fact| violation(&context, *fact))
            .collect();
        let listing = Listing {
            count,
            omitted: count.saturating_sub(violations.len() as u64),
            violations,
        };
        (outcome, stats, listing)
    }
}

/// Listed violations of a completed evaluation.
#[derive(Default)]
pub(crate) struct Listing {
    count: u64,
    omitted: u64,
    violations: Vec<crate::findings::Violation>,
}

const fn empty_stats() -> crate::findings::Stats {
    crate::findings::Stats {
        rounds: 0,
        input_facts: 0,
        derived_tuples: 0,
        work: 0,
        estimated_peak_bytes: 0,
    }
}

/// Violation facts in program violation order, then by tuple value.
fn violation_facts(
    plan: &crate::compile::Plan,
    store: &crate::engine::facts::Store<'_>,
) -> Vec<u32> {
    let mut facts = Vec::new();
    for relation in &plan.violations {
        let start = facts.len();
        facts.extend_from_slice(store.relation_facts(*relation));
        if let Some(group) = facts.get_mut(start..) {
            group.sort_by(|left, right| store.values(*left).cmp(store.values(*right)));
        }
    }
    facts
}

pub(crate) fn violation(
    context: &crate::witness::Context<'_, '_>,
    fact: u32,
) -> crate::findings::Violation {
    let relation = context
        .store
        .fact(fact)
        .and_then(|stored| context.plan.relations.get(crate::widen(stored.relation)))
        .map(|plan| plan.name.clone())
        .unwrap_or_default();
    let records = context
        .store
        .values(fact)
        .iter()
        .filter_map(|value| match value {
            crate::domain::Value::Record(record) => Some(context.record_ref(*record)),
            crate::domain::Value::Null
            | crate::domain::Value::Unavailable
            | crate::domain::Value::Int(_)
            | crate::domain::Value::Text(_)
            | crate::domain::Value::Bool(_) => None,
        })
        .collect::<Vec<_>>();
    debug_assert_ne!(relation, "", "violation facts belong to declared relations");
    debug_assert!(records.len() <= context.store.values(fact).len());
    crate::findings::Violation {
        relation,
        records,
        values: context.disclosed(fact),
        explanation: crate::witness::explanation(context, fact),
    }
}
