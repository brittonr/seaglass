/// Ternary Logic Partitioning: partition a query by P, NOT P, and P IS NULL.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TlpMutation {
    None,
    DropNullClass,
}

pub struct TlpQueries {
    pub original: String,
    pub truthy: String,
    pub falsey: String,
    pub nullish: String,
}

pub fn build_tlp_queries(plan: &OraclePlan) -> TlpQueries {
    let projection = plan.projection_sql();
    let subject = &plan.subject_predicate;
    let tail = |truth_class: &str| match &plan.base_predicate {
        Some(base) => {
            format!("SELECT {projection} FROM {FIXTURE_TABLE} WHERE ({base}) AND ({truth_class})")
        }
        None => format!("SELECT {projection} FROM {FIXTURE_TABLE} WHERE {truth_class}"),
    };
    TlpQueries {
        original: plan.base_sql(),
        truthy: tail(&format!("({subject})")),
        falsey: tail(&format!("NOT ({subject})")),
        nullish: tail(&format!("({subject}) IS NULL")),
    }
}

#[derive(Debug)]
pub struct TlpOutcome {
    pub partition_count: usize,
    pub original_rows: usize,
    pub partition_rows: usize,
    pub null_rows: usize,
}

pub fn run_tlp_case(
    engine: &mut seaglass_sql::engine::WasmEngine,
    plan: &OraclePlan,
    mutation: TlpMutation,
) -> Result<TlpOutcome, String> {
    let queries = build_tlp_queries(plan);
    let original = execute_oracle_rows(engine, &queries.original)?;
    let truthy = execute_oracle_rows(engine, &queries.truthy)?;
    let falsey = execute_oracle_rows(engine, &queries.falsey)?;
    let nullish = execute_oracle_rows(engine, &queries.nullish)?;

    let mut partition_union = Vec::new();
    partition_union.extend(truthy);
    partition_union.extend(falsey);
    if mutation == TlpMutation::None {
        partition_union.extend(nullish.clone());
    }

    if !multisets_match(&original, &partition_union) {
        let mutation_name = match mutation {
            TlpMutation::None => "none",
            TlpMutation::DropNullClass => "dropped null class",
        };
        return Err(format!(
            "TLP divergence ({mutation_name}) for query {:?}: original {} rows, partition union {} rows; null class {} rows",
            queries.original,
            original.len(),
            partition_union.len(),
            nullish.len()
        ));
    }

    Ok(TlpOutcome {
        partition_count: 3usize,
        original_rows: original.len(),
        partition_rows: partition_union.len(),
        null_rows: nullish.len(),
    })
}
