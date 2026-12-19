//! Fact store: input occurrences, derived tuples, derivations and indexes.
//!
//! Fact identifiers grow with insertion, so a fact's identifier orders it by
//! round and every index list is sorted. Hash maps are used for lookups only;
//! nothing iterates them, so evaluation order never depends on hashing.

pub(crate) type Tuple = Box<[crate::domain::Value]>;

/// Retained bytes of one hash-map entry header and its id list, estimated.
const INDEX_ENTRY_BYTES: u64 = 48;
/// Bytes of one stored fact identifier.
const ID_BYTES: u64 = 4;

/// How a fact entered the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    /// One supplied row occurrence.
    Input(crate::domain::RecordId),
    /// First derivation found, in deterministic evaluation order.
    Derived {
        rule: u32,
        premises: Box<[u32]>,
        round: u32,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct Fact {
    pub(crate) relation: u32,
    /// Derived tuple values; empty for input facts, whose cells stay in the snapshot.
    values: Tuple,
    pub(crate) origin: Origin,
}

/// All facts of one evaluation.
#[derive(Debug)]
pub(crate) struct Store<'a> {
    inputs: Vec<&'a crate::snapshot::Relation>,
    facts: Vec<Fact>,
    by_relation: Vec<Vec<u32>>,
    seen: Vec<std::collections::HashMap<Tuple, u32>>,
    indexes: Vec<std::collections::HashMap<Tuple, Vec<u32>>>,
    index_positions: Vec<Vec<u32>>,
    relation_indexes: Vec<Vec<u32>>,
    derived_count: u64,
    estimated_bytes: u64,
    next_id: u32,
}

impl<'a> Store<'a> {
    pub(crate) fn new(plan: &crate::compile::Plan, inputs: Vec<&'a crate::snapshot::Relation>) -> Self {
        let relation_count = plan.relations.len();
        Self {
            inputs,
            facts: Vec::new(),
            by_relation: vec![Vec::new(); relation_count],
            seen: vec![std::collections::HashMap::new(); relation_count],
            indexes: vec![std::collections::HashMap::new(); plan.indexes.len()],
            index_positions: plan.indexes.iter().map(|spec| spec.positions.clone()).collect(),
            relation_indexes: plan.relations.iter().map(|relation| relation.indexes.clone()).collect(),
            derived_count: 0,
            estimated_bytes: 0,
            next_id: 0,
        }
    }

    pub(crate) fn fact(&self, id: u32) -> Option<&Fact> {
        self.facts.get(crate::widen(id))
    }

    /// Cell values of a fact.
    pub(crate) fn values(&self, id: u32) -> &[crate::domain::Value] {
        let Some(fact) = self.fact(id) else {
            return &[];
        };
        let crate::engine::facts::Origin::Input(record) = fact.origin else {
            return &fact.values;
        };
        self.input_row(record).map_or(&[], |row| row.values.as_slice())
    }

    pub(crate) fn input_row(&self, record: crate::domain::RecordId) -> Option<&'a crate::snapshot::Row> {
        let relation = self.inputs.get(crate::widen(record.input))?;
        relation.rows().get(crate::widen(record.position))
    }

    pub(crate) const fn fact_count(&self) -> u32 {
        self.next_id
    }

    pub(crate) const fn derived_count(&self) -> u64 {
        self.derived_count
    }

    pub(crate) const fn estimated_bytes(&self) -> u64 {
        self.estimated_bytes
    }

    /// Facts of `relation` in insertion order.
    pub(crate) fn relation_facts(&self, relation: u32) -> &[u32] {
        self.by_relation.get(crate::widen(relation)).map_or(&[], Vec::as_slice)
    }

    /// Facts of an index entry in insertion order.
    pub(crate) fn indexed(&self, index: u32, key: &[crate::domain::Value]) -> &[u32] {
        self.indexes
            .get(crate::widen(index))
            .and_then(|entries| entries.get(key))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether `relation` already holds the derived tuple.
    pub(crate) fn contains(&self, relation: u32, tuple: &[crate::domain::Value]) -> bool {
        self.seen
            .get(crate::widen(relation))
            .is_some_and(|known| known.contains_key(tuple))
    }

    /// Admit every row of every input, in input then row order.
    pub(crate) fn load_inputs(&mut self, max_input_facts: u64) -> Result<(), super::Stop> {
        let total: u64 = self.inputs.iter().map(|relation| relation.row_count()).sum();
        if total > max_input_facts {
            return Err(super::Stop::Exhausted(crate::budget::Resource::InputFacts));
        }
        let inputs = self.inputs.clone();
        for (relation, input) in inputs.iter().zip(0_u32..) {
            for (_, position) in relation.rows().iter().zip(0_u32..) {
                let record = crate::domain::RecordId { input, position };
                self.insert(input, Box::new([]), Origin::Input(record))?;
            }
        }
        debug_assert_eq!(u64::from(self.next_id), total);
        Ok(())
    }

    /// Insert one derived tuple with its first derivation.
    pub(crate) fn insert_derived(&mut self, relation: u32, values: Tuple, origin: Origin) -> Result<(), super::Stop> {
        let id = self.insert(relation, values.clone(), origin)?;
        if let Some(seen) = self.seen.get_mut(crate::widen(relation)) {
            self.estimated_bytes = self.estimated_bytes.saturating_add(tuple_bytes(&values));
            seen.insert(values, id);
        }
        self.derived_count = self.derived_count.saturating_add(1);
        Ok(())
    }

    fn insert(&mut self, relation: u32, values: Tuple, origin: Origin) -> Result<u32, super::Stop> {
        let resource = if matches!(origin, Origin::Input(_)) {
            crate::budget::Resource::InputFacts
        } else {
            crate::budget::Resource::DerivedTuples
        };
        let id = self.next_id;
        let next_id = id.checked_add(1).ok_or(super::Stop::Exhausted(resource))?;
        let premise_bytes = match &origin {
            Origin::Derived { premises, .. } => (premises.len() as u64).saturating_mul(ID_BYTES),
            Origin::Input(_) => 0,
        };
        let fact_bytes = (std::mem::size_of::<Fact>() as u64)
            .saturating_add(tuple_bytes(&values))
            .saturating_add(premise_bytes)
            .saturating_add(ID_BYTES);
        self.estimated_bytes = self.estimated_bytes.saturating_add(fact_bytes);
        self.facts.push(Fact { relation, values, origin });
        self.next_id = next_id;
        if let Some(list) = self.by_relation.get_mut(crate::widen(relation)) {
            list.push(id);
        }
        self.index_fact(id);
        debug_assert_eq!(self.facts.len(), crate::widen(self.next_id));
        Ok(id)
    }

    /// Add fact `id` to every index over its relation.
    fn index_fact(&mut self, id: u32) {
        let Some(relation) = self.fact(id).map(|fact| fact.relation) else {
            return;
        };
        let count = self.relation_indexes.get(crate::widen(relation)).map_or(0, Vec::len);
        for slot in 0..count {
            let index_id = self
                .relation_indexes
                .get(crate::widen(relation))
                .and_then(|ids| ids.get(slot))
                .copied();
            let positions = index_id.and_then(|index| self.index_positions.get(crate::widen(index)));
            let Some(key) = positions.and_then(|positions| key_at(positions, self.values(id))) else {
                continue;
            };
            let key_bytes = tuple_bytes(&key);
            let Some(entries) = index_id.and_then(|index| self.indexes.get_mut(crate::widen(index))) else {
                continue;
            };
            let list = entries.entry(key).or_default();
            let entry_bytes = if list.is_empty() { key_bytes.saturating_add(INDEX_ENTRY_BYTES) } else { 0 };
            list.push(id);
            self.estimated_bytes = self.estimated_bytes.saturating_add(entry_bytes).saturating_add(ID_BYTES);
        }
    }
}

/// Index key at `positions`, or `None` when a key cell cannot match
/// (`Null`, `Unavailable`).
fn key_at(positions: &[u32], values: &[crate::domain::Value]) -> Option<Tuple> {
    positions
        .iter()
        .map(|position| {
            values
                .get(crate::widen(*position))
                .filter(|value| value.is_matchable())
                .cloned()
        })
        .collect()
}

/// Estimated retained bytes of a tuple.
pub(crate) fn tuple_bytes(values: &[crate::domain::Value]) -> u64 {
    let inline = (values.len() as u64).saturating_mul(std::mem::size_of::<crate::domain::Value>() as u64);
    values
        .iter()
        .fold(inline, |total, value| total.saturating_add(value.heap_bytes()))
}
