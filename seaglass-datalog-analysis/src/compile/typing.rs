//! Variable scopes, typing, and term-level admission.

pub(super) type Admitted<T> = Result<T, crate::errors::Rejection>;

/// Variables of one rule: slot, type, and the atom that binds them.
pub(super) struct Scope<'r> {
    rule: &'r str,
    slots: std::collections::BTreeMap<&'r str, u32>,
    types: Vec<crate::domain::ValueType>,
    bound_at: Vec<u32>,
}

impl<'r> Scope<'r> {
    pub(super) const fn new(rule: &'r str) -> Self {
        Self {
            rule,
            slots: std::collections::BTreeMap::new(),
            types: Vec::new(),
            bound_at: Vec::new(),
        }
    }

    pub(super) fn slot_count(&self) -> Admitted<u32> {
        u32::try_from(self.types.len()).map_err(|_| crate::errors::Rejection::TooLarge)
    }

    pub(super) fn reject_type(&self, variable: &str) -> crate::errors::Rejection {
        crate::errors::Rejection::TypeConflict {
            rule: self.rule.to_string(),
            variable: variable.to_string(),
        }
    }

    /// Bind or check `name` at `column` type inside atom `atom`.
    pub(super) fn occurrence(
        &mut self,
        name: &'r str,
        column: crate::domain::ValueType,
        atom: u32,
    ) -> Admitted<super::TermPlan> {
        if name.is_empty() {
            return Err(crate::errors::Rejection::EmptyName);
        }
        if let Some(slot) = self.slots.get(name).copied() {
            if self.types.get(crate::widen(slot)) != Some(&column) {
                return Err(self.reject_type(name));
            }
            return Ok(super::TermPlan::Check(slot));
        }
        let slot = self.slot_count()?;
        self.slots.insert(name, slot);
        self.types.push(column);
        self.bound_at.push(atom);
        Ok(super::TermPlan::Bind(slot))
    }

    /// A bound variable's slot and type, or an unsafe-variable rejection.
    pub(super) fn bound(&self, name: &str) -> Admitted<(u32, crate::domain::ValueType)> {
        let slot = self.slots.get(name).copied();
        let typed = slot.and_then(|slot| self.types.get(crate::widen(slot)).map(|ty| (slot, *ty)));
        typed.ok_or_else(|| crate::errors::Rejection::UnsafeVariable {
            rule: self.rule.to_string(),
            variable: name.to_string(),
        })
    }

    /// Index of the atom that binds `slot`; slots are only created by atoms.
    pub(super) fn binding_atom(&self, slot: u32) -> Admitted<u32> {
        self.bound_at
            .get(crate::widen(slot))
            .copied()
            .ok_or(crate::errors::Rejection::TooLarge)
    }
}

pub(super) fn rule_rejection(
    rule: &crate::fragment::Rule,
    build: fn(String) -> crate::errors::Rejection,
) -> crate::errors::Rejection {
    build(rule.id.clone())
}

pub(super) const fn head_form(rule: String) -> crate::errors::Rejection {
    crate::errors::Rejection::HeadForm { rule }
}

const fn constant_type(rule: String) -> crate::errors::Rejection {
    crate::errors::Rejection::ConstantType { rule }
}

const fn comparison_type(rule: String) -> crate::errors::Rejection {
    crate::errors::Rejection::ComparisonType { rule }
}

pub(super) fn unsupported(
    rule: &crate::fragment::Rule,
    form: crate::errors::UnsupportedForm,
) -> crate::errors::Rejection {
    crate::errors::Rejection::Unsupported {
        rule: rule.id.clone(),
        form,
    }
}

/// Admit one atom position.
pub(super) fn admit_term<'r>(
    rule: &crate::fragment::Rule,
    term: &'r crate::fragment::Term,
    column: crate::domain::ValueType,
    position: u32,
    scope: &mut Scope<'r>,
) -> Admitted<super::TermPlan> {
    match term {
        crate::fragment::Term::Var(name) => scope.occurrence(name, column, position),
        crate::fragment::Term::Const(value) => {
            constant(rule, value, column)?;
            Ok(super::TermPlan::Const(value.clone()))
        }
        crate::fragment::Term::Ignore => Ok(super::TermPlan::Ignore),
    }
}

/// The key operand of a position whose value is known before the atom is matched.
pub(super) fn key_operand(
    planned: &super::TermPlan,
    scope: &Scope<'_>,
    position: u32,
) -> Admitted<Option<super::Operand>> {
    match planned {
        super::TermPlan::Check(slot) if scope.binding_atom(*slot)? < position => {
            Ok(Some(super::Operand::Slot(*slot)))
        }
        super::TermPlan::Const(value) => Ok(Some(super::Operand::Const(value.clone()))),
        super::TermPlan::Check(_) | super::TermPlan::Bind(_) | super::TermPlan::Ignore => Ok(None),
    }
}

/// A rule constant must be a typed domain value of its position's type.
pub(super) fn constant(
    rule: &crate::fragment::Rule,
    value: &crate::domain::Value,
    column: crate::domain::ValueType,
) -> Admitted<()> {
    let is_domain_value = value
        .value_type()
        .is_some_and(|ty| ty != crate::domain::ValueType::Record);
    if is_domain_value && value.fits_column(column) {
        return Ok(());
    }
    Err(rule_rejection(rule, constant_type))
}

/// Comparison operand with its type and the atom after which it is bound.
fn operand(
    rule: &crate::fragment::Rule,
    scope: &Scope<'_>,
    term: &crate::fragment::Term,
) -> Admitted<(super::Operand, crate::domain::ValueType, u32)> {
    let crate::fragment::Term::Const(value) = term else {
        let crate::fragment::Term::Var(name) = term else {
            return Err(unsupported(rule, crate::errors::UnsupportedForm::IgnoreInComparison));
        };
        let (slot, ty) = scope.bound(name)?;
        return Ok((super::Operand::Slot(slot), ty, scope.binding_atom(slot)?));
    };
    let typed = value
        .value_type()
        .filter(|ty| *ty != crate::domain::ValueType::Record);
    let Some(ty) = typed else {
        return Err(rule_rejection(rule, constant_type));
    };
    Ok((super::Operand::Const(value.clone()), ty, 0))
}

/// Admit a comparison; returns the filter and the atom after which it applies.
pub(super) fn admit_comparison(
    rule: &crate::fragment::Rule,
    scope: &Scope<'_>,
    (left, right): (&crate::fragment::Term, &crate::fragment::Term),
    is_equality: bool,
) -> Admitted<(super::FilterPlan, u32)> {
    let (left, left_type, left_after) = operand(rule, scope, left)?;
    let (right, right_type, right_after) = operand(rule, scope, right)?;
    if matches!((&left, &right), (super::Operand::Const(_), super::Operand::Const(_))) {
        return Err(unsupported(rule, crate::errors::UnsupportedForm::ConstantComparison));
    }
    if left_type != right_type {
        return Err(rule_rejection(rule, comparison_type));
    }
    let filter = super::FilterPlan {
        left,
        right,
        is_equality,
    };
    Ok((filter, left_after.max(right_after)))
}

/// Admit head terms against the head relation's columns.
pub(super) fn admit_head(
    rule: &crate::fragment::Rule,
    scope: &Scope<'_>,
    columns: &[crate::domain::ValueType],
) -> Admitted<Vec<super::Operand>> {
    rule.head
        .terms
        .iter()
        .zip(columns)
        .map(|(term, column)| head_operand(rule, scope, term, *column))
        .collect()
}

fn head_operand(
    rule: &crate::fragment::Rule,
    scope: &Scope<'_>,
    term: &crate::fragment::Term,
    column: crate::domain::ValueType,
) -> Admitted<super::Operand> {
    match term {
        crate::fragment::Term::Var(name) => {
            let (slot, ty) = scope.bound(name)?;
            if ty != column {
                return Err(scope.reject_type(name));
            }
            Ok(super::Operand::Slot(slot))
        }
        crate::fragment::Term::Const(value) => {
            constant(rule, value, column)?;
            Ok(super::Operand::Const(value.clone()))
        }
        crate::fragment::Term::Ignore => Err(rule_rejection(rule, head_form)),
    }
}
