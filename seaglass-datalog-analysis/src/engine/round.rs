//! Tuples derived in the current round, visible to the next round only.

/// One newly derived tuple with its first derivation.
#[derive(Debug)]
pub(super) struct PendingFact {
    pub(super) relation: u32,
    pub(super) values: super::facts::Tuple,
    pub(super) rule: u32,
    pub(super) premises: Box<[u32]>,
}

/// Round-local buffer of new tuples in derivation order.
#[derive(Debug)]
pub(super) struct Pending {
    facts: Vec<PendingFact>,
    seen: Vec<std::collections::HashSet<super::facts::Tuple>>,
    estimated_bytes: u64,
}

impl Pending {
    pub(super) fn new(relation_count: usize) -> Self {
        Self {
            facts: Vec::new(),
            seen: vec![std::collections::HashSet::new(); relation_count],
            estimated_bytes: 0,
        }
    }

    pub(super) fn contains(&self, relation: u32, tuple: &[crate::domain::Value]) -> bool {
        self.seen
            .get(crate::widen(relation))
            .is_some_and(|known| known.contains(tuple))
    }

    pub(super) fn count(&self) -> u64 {
        self.facts.len() as u64
    }

    pub(super) const fn estimated_bytes(&self) -> u64 {
        self.estimated_bytes
    }

    pub(super) fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    /// Record a new tuple; returns whether it was new to this round.
    pub(super) fn add(&mut self, fact: PendingFact) -> bool {
        let Some(seen) = self.seen.get_mut(crate::widen(fact.relation)) else {
            return false;
        };
        if !seen.insert(fact.values.clone()) {
            return false;
        }
        let tuple_bytes = super::facts::tuple_bytes(&fact.values);
        let premise_bytes = (fact.premises.len() as u64).saturating_mul(std::mem::size_of::<u32>() as u64);
        self.estimated_bytes = self
            .estimated_bytes
            .saturating_add(tuple_bytes.saturating_mul(2))
            .saturating_add(premise_bytes)
            .saturating_add(std::mem::size_of::<PendingFact>() as u64);
        self.facts.push(fact);
        true
    }

    pub(super) fn into_facts(self) -> Vec<PendingFact> {
        self.facts
    }
}
