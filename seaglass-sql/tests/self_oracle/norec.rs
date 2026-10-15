/// NoREC-style equivalent variants over the supported generated surface.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NorecMutation {
    None,
    Contradiction,
}

pub struct NorecQueries {
    pub original: String,
    pub tautology: String,
    pub false_disjunct: String,
    pub wrapper: String,
}

pub fn build_norec_queries(plan: &OraclePlan) -> NorecQueries {
    let original = plan.filtered_sql();
    let projection = plan.projection_sql();
    let subject = &plan.subject_predicate;
    let filtered_predicate = match &plan.base_predicate {
        Some(base) => format!("({base}) AND ({subject})"),
        None => subject.clone(),
    };
    NorecQueries {
        original,
        tautology: format!(
            "SELECT {projection} FROM {FIXTURE_TABLE} WHERE ({filtered_predicate}) AND 1 = 1"
        ),
        false_disjunct: format!(
            "SELECT {projection} FROM {FIXTURE_TABLE} WHERE ({filtered_predicate}) OR 1 = 0"
        ),
        wrapper: format!(
            "SELECT * FROM (SELECT {projection} FROM {FIXTURE_TABLE} WHERE {filtered_predicate}) q"
        ),
    }
}

#[derive(Debug)]
pub struct NorecOutcome {
    pub variant_count: usize,
}

pub fn run_norec_case(
    engine: &mut seaglass_sql::engine::WasmEngine,
    plan: &OraclePlan,
    mutation: NorecMutation,
) -> Result<NorecOutcome, String> {
    let queries = build_norec_queries(plan);
    let original = execute_oracle_rows(engine, &queries.original)?;

    let tautology_sql = match mutation {
        NorecMutation::None => queries.tautology.clone(),
        NorecMutation::Contradiction => queries.tautology.replace("1 = 1", "1 = 2"),
    };
    let variants = [
        ("tautological-conjunct", tautology_sql),
        ("false-disjunct", queries.false_disjunct),
        ("subquery-wrapper", queries.wrapper),
    ];
    for (name, sql) in variants {
        let rows = execute_oracle_rows(engine, &sql)?;
        if !multisets_match(&original, &rows) {
            return Err(format!(
                "NoREC divergence in {name} for query {:?}: expected {} rows, got {} rows; rewritten SQL: {sql}",
                queries.original,
                original.len(),
                rows.len()
            ));
        }
    }
    Ok(NorecOutcome {
        variant_count: 3usize,
    })
}
