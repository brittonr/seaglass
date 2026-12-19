//! Per-rule admission: head, body atoms, comparisons and slot assignment.

type Names<'a> = std::collections::BTreeMap<&'a str, u32>;
type Admitted<T> = super::typing::Admitted<T>;

/// Admit one rule against the declared relations.
pub(super) fn admit_rule(
    rule: &crate::fragment::Rule,
    relations: &[super::RelationPlan],
    names: &Names<'_>,
) -> Admitted<super::RulePlan> {
    if rule.id.is_empty() {
        return Err(crate::errors::Rejection::EmptyName);
    }
    let (relation, head_plan) = lookup(rule, &rule.head, relations, names)?;
    if head_plan.is_input {
        return Err(crate::errors::Rejection::HeadIsInput {
            rule: rule.id.clone(),
            relation: rule.head.relation.clone(),
        });
    }
    if rule.head.record.is_some() {
        return Err(super::typing::rule_rejection(
            rule,
            super::typing::head_form,
        ));
    }
    let mut scope = super::typing::Scope::new(&rule.id);
    let context = AtomContext {
        rule,
        relations,
        names,
    };
    let atoms = admit_literals(&context, &mut scope)?;
    let head = super::typing::admit_head(rule, &scope, &head_plan.columns)?;
    let slots = scope.slot_count()?;
    debug_assert_ne!(atoms.len(), 0);
    debug_assert_eq!(head.len(), head_plan.columns.len());
    Ok(super::RulePlan {
        id: rule.id.clone(),
        relation,
        head,
        atoms,
        slots,
    })
}

/// Shared inputs of every atom admission within one rule.
struct AtomContext<'r, 'p, 'n> {
    rule: &'r crate::fragment::Rule,
    relations: &'p [super::RelationPlan],
    names: &'n Names<'n>,
}

fn admit_literals<'r>(
    context: &AtomContext<'r, '_, '_>,
    scope: &mut super::typing::Scope<'r>,
) -> Admitted<Vec<super::AtomPlan>> {
    let rule = context.rule;
    let mut atoms = Vec::with_capacity(rule.body.len());
    let mut comparisons = Vec::with_capacity(rule.body.len());
    for literal in &rule.body {
        match literal {
            crate::fragment::Literal::Atom(atom) => {
                let position =
                    u32::try_from(atoms.len()).map_err(|_| crate::errors::Rejection::TooLarge)?;
                atoms.push(admit_atom(context, atom, position, scope)?);
            }
            crate::fragment::Literal::Equal(left, right) => comparisons.push((left, right, true)),
            crate::fragment::Literal::NotEqual(left, right) => {
                comparisons.push((left, right, false));
            }
            crate::fragment::Literal::Negated(_) => {
                return Err(super::typing::unsupported(
                    rule,
                    crate::errors::UnsupportedForm::Negation,
                ));
            }
        }
    }
    if atoms.is_empty() {
        return Err(crate::errors::Rejection::NoPositiveAtom {
            rule: rule.id.clone(),
        });
    }
    for (left, right, is_equality) in comparisons {
        let (filter, after) =
            super::typing::admit_comparison(rule, scope, (left, right), is_equality)?;
        if let Some(atom) = atoms.get_mut(crate::widen(after)) {
            atom.filters.push(filter);
        }
    }
    debug_assert!(atoms.len() <= rule.body.len());
    debug_assert!(atoms
        .iter()
        .all(|atom| !atom.terms.is_empty() || atom.key.is_empty()));
    Ok(atoms)
}

fn lookup<'p>(
    rule: &crate::fragment::Rule,
    atom: &crate::fragment::Atom,
    relations: &'p [super::RelationPlan],
    names: &Names<'_>,
) -> Admitted<(u32, &'p super::RelationPlan)> {
    debug_assert_ne!(rule.id, "");
    debug_assert_ne!(atom.relation, "");
    let found = names
        .get(atom.relation.as_str())
        .and_then(|id| relations.get(crate::widen(*id)).map(|plan| (*id, plan)));
    let Some((id, plan)) = found else {
        return Err(crate::errors::Rejection::UnknownRelation {
            rule: rule.id.clone(),
            relation: atom.relation.clone(),
        });
    };
    if plan.columns.len() == atom.terms.len() {
        return Ok((id, plan));
    }
    let too_large = |_| crate::errors::Rejection::TooLarge;
    Err(crate::errors::Rejection::ArityMismatch {
        rule: rule.id.clone(),
        relation: atom.relation.clone(),
        expected: u32::try_from(plan.columns.len()).map_err(too_large)?,
        found: u32::try_from(atom.terms.len()).map_err(too_large)?,
    })
}

fn admit_atom<'r>(
    context: &AtomContext<'r, '_, '_>,
    atom: &'r crate::fragment::Atom,
    position: u32,
    scope: &mut super::typing::Scope<'r>,
) -> Admitted<super::AtomPlan> {
    let rule = context.rule;
    let (relation, plan) = lookup(rule, atom, context.relations, context.names)?;
    if atom.record.is_some() && !plan.is_input {
        return Err(crate::errors::Rejection::RecordOnDerived {
            rule: rule.id.clone(),
            relation: atom.relation.clone(),
        });
    }
    let mut terms = Vec::with_capacity(atom.terms.len());
    let mut key = Vec::with_capacity(atom.terms.len());
    for ((term, column), column_id) in atom.terms.iter().zip(&plan.columns).zip(0_u32..) {
        let planned = super::typing::admit_term(rule, term, *column, position, scope)?;
        if let Some(operand) = super::typing::key_operand(&planned, scope, position)? {
            key.push((column_id, operand));
        }
        terms.push(planned);
    }
    let record = match &atom.record {
        Some(name) => Some(scope.occurrence(name, crate::domain::ValueType::Record, position)?),
        None => None,
    };
    debug_assert_eq!(terms.len(), plan.columns.len());
    debug_assert!(key.len() <= terms.len());
    Ok(super::AtomPlan {
        relation,
        terms,
        record,
        key,
        index: None,
        filters: Vec::new(),
    })
}
