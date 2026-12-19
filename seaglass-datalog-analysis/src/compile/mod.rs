//! Admission of a [`crate::fragment::Program`] into an evaluation plan.
//!
//! Admission fails closed: anything outside the typed, function-free,
//! positive, range-restricted fragment is rejected before any input is read.

mod clauses;
mod typing;

/// One declared relation in plan order: inputs first, then derived relations.
#[derive(Debug, Clone)]
pub(crate) struct RelationPlan {
    pub(crate) name: String,
    pub(crate) columns: Vec<crate::domain::ValueType>,
    pub(crate) is_input: bool,
    /// Columns some rule reads (non-`Ignore` positions).
    pub(crate) read: Vec<bool>,
    /// Indexes over this relation, by id in [`Plan::indexes`].
    pub(crate) indexes: Vec<u32>,
}

/// Hash index over a relation, keyed by the values at `positions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IndexSpec {
    pub(crate) relation: u32,
    pub(crate) positions: Vec<u32>,
}

/// How an atom position is matched.
#[derive(Debug, Clone)]
pub(crate) enum TermPlan {
    /// First occurrence: binds the slot.
    Bind(u32),
    /// Later occurrence: must equal the slot.
    Check(u32),
    /// Must equal the constant.
    Const(crate::domain::Value),
    /// Reads nothing.
    Ignore,
}

/// A bound slot or a constant.
#[derive(Debug, Clone)]
pub(crate) enum Operand {
    Slot(u32),
    Const(crate::domain::Value),
}

/// Comparison applied once both operands are bound.
#[derive(Debug, Clone)]
pub(crate) struct FilterPlan {
    pub(crate) left: Operand,
    pub(crate) right: Operand,
    pub(crate) is_equality: bool,
}

/// Compiled body atom.
#[derive(Debug, Clone)]
pub(crate) struct AtomPlan {
    pub(crate) relation: u32,
    pub(crate) terms: Vec<TermPlan>,
    pub(crate) record: Option<TermPlan>,
    /// Positions known before this atom is matched, with their key operand.
    pub(crate) key: Vec<(u32, Operand)>,
    pub(crate) index: Option<u32>,
    /// Comparisons whose operands are all bound after this atom.
    pub(crate) filters: Vec<FilterPlan>,
}

/// Compiled rule.
#[derive(Debug, Clone)]
pub(crate) struct RulePlan {
    pub(crate) id: String,
    pub(crate) relation: u32,
    pub(crate) head: Vec<Operand>,
    pub(crate) atoms: Vec<AtomPlan>,
    pub(crate) slots: u32,
}

/// Admitted program.
#[derive(Debug, Clone)]
pub(crate) struct Plan {
    pub(crate) relations: Vec<RelationPlan>,
    pub(crate) input_count: u32,
    pub(crate) rules: Vec<RulePlan>,
    pub(crate) indexes: Vec<IndexSpec>,
    pub(crate) violations: Vec<u32>,
}

type Admitted<T> = Result<T, crate::errors::Rejection>;

/// Admit `program` or reject it with the first violated fragment rule.
pub(crate) fn admit(program: &crate::fragment::Program) -> Admitted<Plan> {
    let mut relations = declare_relations(program)?;
    let names: std::collections::BTreeMap<&str, u32> = relations
        .iter()
        .zip(0_u32..)
        .map(|(relation, id)| (relation.name.as_str(), id))
        .collect();
    let mut rules = Vec::with_capacity(program.rules.len());
    let mut rule_ids = std::collections::BTreeSet::new();
    for rule in &program.rules {
        if !rule_ids.insert(rule.id.as_str()) {
            return Err(crate::errors::Rejection::DuplicateRule {
                rule: rule.id.clone(),
            });
        }
        rules.push(clauses::admit_rule(rule, &relations, &names)?);
    }
    let violations = resolve_violations(program, &relations, &names)?;
    let indexes = assign_indexes(&mut rules, &mut relations)?;
    mark_read_columns(&rules, &mut relations);
    let input_count =
        u32::try_from(program.inputs.len()).map_err(|_| crate::errors::Rejection::TooLarge)?;
    debug_assert!(relations.len() >= program.inputs.len());
    debug_assert_eq!(rules.len(), program.rules.len());
    Ok(Plan {
        relations,
        input_count,
        rules,
        indexes,
        violations,
    })
}

fn declare_relations(program: &crate::fragment::Program) -> Admitted<Vec<RelationPlan>> {
    let total = program.inputs.len().saturating_add(program.derived.len());
    if u32::try_from(total).is_err() {
        return Err(crate::errors::Rejection::TooLarge);
    }
    let declared: Vec<(&crate::fragment::RelationDecl, bool)> = program
        .inputs
        .iter()
        .map(|decl| (decl, true))
        .chain(program.derived.iter().map(|decl| (decl, false)))
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    for (decl, is_input) in &declared {
        check_declaration(decl, *is_input, &mut seen)?;
    }
    debug_assert_eq!(seen.len(), total);
    Ok(declared
        .into_iter()
        .map(|(decl, is_input)| RelationPlan {
            name: decl.name.clone(),
            columns: decl.columns.clone(),
            is_input,
            read: vec![false; decl.columns.len()],
            indexes: Vec::new(),
        })
        .collect())
}

fn check_declaration<'p>(
    decl: &'p crate::fragment::RelationDecl,
    is_input: bool,
    seen: &mut std::collections::BTreeSet<&'p str>,
) -> Admitted<()> {
    if decl.name.is_empty() {
        return Err(crate::errors::Rejection::EmptyName);
    }
    if !seen.insert(decl.name.as_str()) {
        return Err(crate::errors::Rejection::DuplicateRelation {
            relation: decl.name.clone(),
        });
    }
    let has_record = decl.columns.contains(&crate::domain::ValueType::Record);
    if is_input && has_record {
        return Err(crate::errors::Rejection::RecordColumnInInput {
            relation: decl.name.clone(),
        });
    }
    Ok(())
}

fn resolve_violations(
    program: &crate::fragment::Program,
    relations: &[RelationPlan],
    names: &std::collections::BTreeMap<&str, u32>,
) -> Admitted<Vec<u32>> {
    let mut violations = Vec::with_capacity(program.violations.len());
    for name in &program.violations {
        let derived = names.get(name.as_str()).copied().filter(|id| {
            relations
                .get(crate::widen(*id))
                .is_some_and(|plan| !plan.is_input)
        });
        let Some(id) = derived else {
            return Err(crate::errors::Rejection::ViolationNotDerived {
                relation: name.clone(),
            });
        };
        if !violations.contains(&id) {
            violations.push(id);
        }
    }
    if violations.is_empty() {
        return Err(crate::errors::Rejection::NoViolationRelation);
    }
    debug_assert!(violations.len() <= program.violations.len());
    debug_assert!(violations.iter().all(|id| crate::widen(*id) < relations.len()));
    Ok(violations)
}

fn assign_indexes(rules: &mut [RulePlan], relations: &mut [RelationPlan]) -> Admitted<Vec<IndexSpec>> {
    let atom_count: usize = rules.iter().map(|rule| rule.atoms.len()).sum();
    let mut indexes: Vec<IndexSpec> = Vec::with_capacity(atom_count);
    for atom in rules.iter_mut().flat_map(|rule| rule.atoms.iter_mut()) {
        if atom.key.is_empty() {
            continue;
        }
        let positions: Vec<u32> = atom.key.iter().map(|(position, _)| *position).collect();
        let existing = indexes
            .iter()
            .zip(0_u32..)
            .find(|(known, _)| known.relation == atom.relation && known.positions == positions);
        let id = match existing {
            Some((_, id)) => id,
            None => {
                let id = u32::try_from(indexes.len()).map_err(|_| crate::errors::Rejection::TooLarge)?;
                if let Some(relation) = relations.get_mut(crate::widen(atom.relation)) {
                    relation.indexes.push(id);
                }
                indexes.push(IndexSpec {
                    relation: atom.relation,
                    positions,
                });
                id
            }
        };
        atom.index = Some(id);
    }
    debug_assert!(indexes.len() <= atom_count);
    debug_assert!(indexes.iter().all(|spec| !spec.positions.is_empty()));
    Ok(indexes)
}

fn mark_read_columns(rules: &[RulePlan], relations: &mut [RelationPlan]) {
    for atom in rules.iter().flat_map(|rule| rule.atoms.iter()) {
        let Some(relation) = relations.get_mut(crate::widen(atom.relation)) else {
            continue;
        };
        for (read, term) in relation.read.iter_mut().zip(&atom.terms) {
            *read |= !matches!(term, TermPlan::Ignore);
        }
    }
}
