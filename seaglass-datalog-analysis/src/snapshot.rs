//! Backend-neutral finite snapshot contract.
//!
//! A snapshot is one node output as an ordered list of row occurrences with
//! typed cells. Row positions are occurrence identities: two rows with equal
//! payloads stay distinct facts. Snapshots are supplied explicitly; this crate
//! never loads pipelines, materializes nodes, or invokes connectors.

/// One supplied row occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Cells in declared column order.
    pub values: Vec<crate::domain::Value>,
    /// Row index in the node's original input, when the backend tracks it.
    pub original_row: Option<u64>,
}

/// A complete, typed relation extracted from one node output.
///
/// Construction checks every row against the declared columns and computes the
/// canonical fact digest that binds reports to exactly these facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    columns: Vec<crate::domain::ValueType>,
    schema_version: u32,
    rows: Vec<Row>,
    digest: String,
}

impl Relation {
    /// Check `rows` against `columns` and seal the relation.
    pub fn new(
        columns: Vec<crate::domain::ValueType>,
        schema_version: u32,
        rows: Vec<Row>,
    ) -> Result<Self, crate::errors::ShapeError> {
        if u32::try_from(rows.len()).is_err() {
            return Err(crate::errors::ShapeError::TooManyRows);
        }
        let record_column = columns
            .iter()
            .zip(0_u32..)
            .find(|(column, _)| **column == crate::domain::ValueType::Record);
        if let Some((_, column)) = record_column {
            return Err(crate::errors::ShapeError::RecordColumn { column });
        }
        for (row, position) in rows.iter().zip(0_u64..) {
            check_row(&columns, row, position)?;
        }
        let digest = facts_digest(&columns, schema_version, &rows);
        Ok(Self {
            columns,
            schema_version,
            rows,
            digest,
        })
    }

    /// Declared column types.
    pub fn columns(&self) -> &[crate::domain::ValueType] {
        &self.columns
    }

    /// Fact-schema version the relation was extracted under.
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// Row occurrences in snapshot order.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Number of row occurrences.
    pub fn row_count(&self) -> u64 {
        self.rows.len() as u64
    }

    /// Canonical BLAKE3 digest of the schema version, columns and rows.
    pub fn digest(&self) -> &str {
        &self.digest
    }
}

fn check_row(
    columns: &[crate::domain::ValueType],
    row: &Row,
    position: u64,
) -> Result<(), crate::errors::ShapeError> {
    if row.values.len() != columns.len() {
        let too_many = |_| crate::errors::ShapeError::TooManyRows;
        return Err(crate::errors::ShapeError::RowArity {
            position,
            expected: u32::try_from(columns.len()).map_err(too_many)?,
            found: u32::try_from(row.values.len()).map_err(too_many)?,
        });
    }
    let mismatch = row
        .values
        .iter()
        .zip(columns)
        .zip(0_u32..)
        .find(|((value, column), _)| !value.fits_column(**column));
    debug_assert_eq!(row.values.len(), columns.len());
    debug_assert!(!columns.contains(&crate::domain::ValueType::Record));
    mismatch.map_or(Ok(()), |(_, column)| Err(crate::errors::ShapeError::CellType { position, column }))
}

fn facts_digest(columns: &[crate::domain::ValueType], schema_version: u32, rows: &[Row]) -> String {
    let mut encoder = crate::digest::Encoder::new(crate::digest::FACTS_CANONICALIZATION);
    encoder.number(u64::from(schema_version));
    encoder.number(columns.len() as u64);
    for column in columns {
        encoder.column_type(*column);
    }
    encoder.number(rows.len() as u64);
    for row in rows {
        encoder.optional(row.original_row);
        for value in &row.values {
            encoder.value(value);
        }
    }
    encoder.finish()
}

/// Why a node's snapshot could not be supplied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum UnavailableReason {
    /// The node output was not materialized for this run.
    NotMaterialized,
    /// The backend could not extract the node output.
    ExtractionFailed,
}

/// What the caller supplies for one input relation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Supplied {
    /// Every row of the node output.
    Complete(Relation),
    /// Only some chunks of a chunked node output were available.
    Partial {
        chunks_received: u32,
        chunks_total: Option<u32>,
    },
    /// No rows could be supplied.
    Unavailable(UnavailableReason),
}

/// One input binding: which node supplies a relation, the exact fact digest the
/// caller expects, and what was actually supplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSlot {
    /// Input relation name declared by the program.
    pub relation: String,
    /// Pipeline node that produced the snapshot.
    pub node_id: String,
    /// Fact digest recorded when the snapshot was taken.
    pub expected_digest: String,
    /// Supplied snapshot state.
    pub supplied: Supplied,
}

/// Which input relation a slot supplies and which node produced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotTarget<'a> {
    /// Input relation name declared by the program.
    pub relation: &'a str,
    /// Pipeline node that produced the snapshot.
    pub node_id: &'a str,
}

impl InputSlot {
    /// Slot for a complete relation, expecting exactly its own digest.
    pub fn complete(target: SlotTarget<'_>, snapshot: Relation) -> Self {
        Self {
            relation: target.relation.to_string(),
            node_id: target.node_id.to_string(),
            expected_digest: snapshot.digest().to_string(),
            supplied: Supplied::Complete(snapshot),
        }
    }
}
