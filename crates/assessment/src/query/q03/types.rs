use super::{
    MAX_ELAPSED_MS, MAX_OUTPUT_BYTES, MAX_OUTPUT_CELLS, MAX_OUTPUT_COLUMNS, MAX_OUTPUT_ROWS,
    QueryReject,
};
use std::{collections::BTreeSet, sync::Arc};

pub const MAX_TABLES: usize = 64;
pub const MAX_INPUT_ROWS: usize = 16_384;
pub const MAX_INPUT_CELLS: usize = 1_000_000;
pub const MAX_VALUE_BYTES: usize = 65_536;
pub const MAX_WORK_ROWS: usize = 1_000_000;
pub const MAX_WORK_CELLS: usize = 4_000_000;
pub const MAX_WORK_BYTES: usize = 67_108_864;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScalarType {
    Boolean,
    Integer,
    Text,
    TimestampMillis,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnSchema {
    pub name: String,
    pub scalar_type: ScalarType,
    pub nullable: bool,
}

impl ColumnSchema {
    pub fn new(name: impl Into<String>, scalar_type: ScalarType, nullable: bool) -> Self {
        Self {
            name: name.into(),
            scalar_type,
            nullable,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelationSchema {
    pub name: String,
    pub columns: Vec<ColumnSchema>,
}

impl RelationSchema {
    pub fn new(name: impl Into<String>, columns: Vec<ColumnSchema>) -> Self {
        Self {
            name: name.into(),
            columns,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotSchema {
    relations: Vec<RelationSchema>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SchemaError {
    #[error("schema exceeds table or column limits")]
    Limit,
    #[error("duplicate or invalid relation name")]
    RelationName,
    #[error("duplicate or invalid column name")]
    ColumnName,
}

fn validate_relation(
    relation: &RelationSchema,
    relation_names: &mut BTreeSet<String>,
) -> Result<(), SchemaError> {
    if !valid_identifier(&relation.name)
        || !relation_names.insert(relation.name.to_ascii_lowercase())
    {
        return Err(SchemaError::RelationName);
    }
    if relation.columns.len() > MAX_OUTPUT_COLUMNS {
        return Err(SchemaError::Limit);
    }
    let mut column_names = BTreeSet::new();
    for column in &relation.columns {
        if !valid_identifier(&column.name) || !column_names.insert(column.name.to_ascii_lowercase())
        {
            return Err(SchemaError::ColumnName);
        }
    }
    Ok(())
}

impl SnapshotSchema {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            relations: Vec::new(),
        }
    }
    pub fn new(relations: Vec<RelationSchema>) -> Result<Self, SchemaError> {
        if relations.len() > MAX_TABLES {
            return Err(SchemaError::Limit);
        }
        let mut relation_names = BTreeSet::new();
        for relation in &relations {
            validate_relation(relation, &mut relation_names)?;
        }
        Ok(Self { relations })
    }

    #[must_use]
    pub fn relations(&self) -> &[RelationSchema] {
        &self.relations
    }

    #[must_use]
    pub fn relation(&self, name: &str) -> Option<&RelationSchema> {
        self.relations
            .iter()
            .find(|relation| relation.name.eq_ignore_ascii_case(name))
    }
}

pub(super) fn valid_identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scalar {
    Null,
    Boolean(bool),
    Integer(i64),
    Text(Arc<str>),
    TimestampMillis(i64),
}

impl Scalar {
    pub(super) fn scalar_type(&self) -> Option<ScalarType> {
        match self {
            Self::Null => None,
            Self::Boolean(_) => Some(ScalarType::Boolean),
            Self::Integer(_) => Some(ScalarType::Integer),
            Self::Text(_) => Some(ScalarType::Text),
            Self::TimestampMillis(_) => Some(ScalarType::TimestampMillis),
        }
    }

    pub(super) fn encoded_bytes(&self) -> Option<usize> {
        match self {
            Self::Null => Some(1),
            Self::Boolean(_) => Some(1),
            Self::Integer(_) | Self::TimestampMillis(_) => Some(8),
            Self::Text(value) => 5usize.checked_add(value.len()),
        }
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct SnapshotTable {
        name: String => borrow &str,
        rows: Vec<Vec<Scalar>> => borrow &[Vec<Scalar>],
    }
}

impl SnapshotTable {
    pub fn new(name: impl Into<String>, rows: Vec<Vec<Scalar>>) -> Self {
        Self {
            name: name.into(),
            rows,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryProvenance {
    pub revision_id: String,
    pub revision_time_ms: i64,
    pub catalog_digest: [u8; 32],
}

impl QueryProvenance {
    pub fn new(
        revision_id: impl Into<String>,
        revision_time_ms: i64,
        catalog_digest: [u8; 32],
    ) -> Self {
        Self {
            revision_id: revision_id.into(),
            revision_time_ms,
            catalog_digest,
        }
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct SnapshotTables {
        schema: Arc<SnapshotSchema>,
        tables: Arc<[SnapshotTable]>,
        provenance: QueryProvenance => borrow &QueryProvenance,
        identity: Arc<u8>,
        input_rows: usize => value,
        input_cells: usize => value,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SnapshotError {
    #[error("snapshot exceeds table, row, cell, or value byte limits")]
    Limit,
    #[error("snapshot data does not conform to schema")]
    SchemaMismatch,
    #[error("duplicate snapshot table")]
    DuplicateTable,
}

fn validate_provenance(
    table_count: usize,
    provenance: &QueryProvenance,
) -> Result<(), SnapshotError> {
    if table_count > MAX_TABLES
        || provenance.revision_id.is_empty()
        || provenance.revision_id.len() > 128
    {
        return Err(SnapshotError::Limit);
    }
    Ok(())
}

fn validate_table_rows(
    table: &SnapshotTable,
    relation: &RelationSchema,
    mut input_cells: usize,
) -> Result<usize, SnapshotError> {
    for row in &table.rows {
        if row.len() != relation.columns.len() {
            return Err(SnapshotError::SchemaMismatch);
        }
        input_cells = input_cells
            .checked_add(row.len())
            .filter(|count| *count <= MAX_INPUT_CELLS)
            .ok_or(SnapshotError::Limit)?;
        for (cell, column) in row.iter().zip(&relation.columns) {
            validate_cell(cell, column)?;
        }
    }
    Ok(input_cells)
}

fn validate_cell(cell: &Scalar, column: &ColumnSchema) -> Result<(), SnapshotError> {
    if matches!(cell, Scalar::Null) {
        if !column.nullable {
            return Err(SnapshotError::SchemaMismatch);
        }
    } else if cell.scalar_type() != Some(column.scalar_type) {
        return Err(SnapshotError::SchemaMismatch);
    }
    if cell
        .encoded_bytes()
        .filter(|bytes| *bytes <= MAX_VALUE_BYTES)
        .is_none()
    {
        return Err(SnapshotError::Limit);
    }
    Ok(())
}

impl SnapshotTables {
    pub fn new(
        schema: SnapshotSchema,
        tables: Vec<SnapshotTable>,
        provenance: QueryProvenance,
    ) -> Result<Self, SnapshotError> {
        validate_provenance(tables.len(), &provenance)?;
        let mut names = BTreeSet::new();
        let mut input_rows = 0usize;
        let mut input_cells = 0usize;
        for table in &tables {
            if !names.insert(table.name.to_ascii_lowercase()) {
                return Err(SnapshotError::DuplicateTable);
            }
            let relation = schema
                .relation(&table.name)
                .ok_or(SnapshotError::SchemaMismatch)?;
            input_rows = input_rows
                .checked_add(table.rows.len())
                .filter(|count| *count <= MAX_INPUT_ROWS)
                .ok_or(SnapshotError::Limit)?;
            input_cells = validate_table_rows(table, relation, input_cells)?;
        }
        Ok(Self {
            schema: Arc::new(schema),
            tables: tables.into(),
            provenance,
            identity: Arc::new(0),
            input_rows,
            input_cells,
        })
    }

    #[must_use]
    pub fn schema(&self) -> &SnapshotSchema {
        self.schema.as_ref()
    }
    #[must_use]
    pub fn tables(&self) -> &[SnapshotTable] {
        self.tables.as_ref()
    }
    pub(super) fn identity_token(&self) -> &Arc<u8> {
        &self.identity
    }

    pub(super) fn table(&self, name: &str) -> Option<&SnapshotTable> {
        self.tables
            .iter()
            .find(|table| table.name.eq_ignore_ascii_case(name))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryBudget {
    pub max_rows: usize,
    pub max_bytes: usize,
    pub max_columns: usize,
    pub max_cells: usize,
    pub elapsed_ms: u64,
    pub max_work_rows: usize,
}

impl Default for QueryBudget {
    fn default() -> Self {
        Self {
            max_rows: MAX_OUTPUT_ROWS,
            max_bytes: MAX_OUTPUT_BYTES,
            max_columns: MAX_OUTPUT_COLUMNS,
            max_cells: MAX_OUTPUT_CELLS,
            elapsed_ms: MAX_ELAPSED_MS,
            max_work_rows: MAX_WORK_ROWS,
        }
    }
}

impl QueryBudget {
    pub fn validate(&self) -> Result<(), QueryReject> {
        if self.max_rows == 0
            || self.max_rows > MAX_OUTPUT_ROWS
            || self.max_bytes == 0
            || self.max_bytes > MAX_OUTPUT_BYTES
            || self.max_columns == 0
            || self.max_columns > MAX_OUTPUT_COLUMNS
            || self.max_cells == 0
            || self.max_cells > MAX_OUTPUT_CELLS
            || self.elapsed_ms == 0
            || self.elapsed_ms > MAX_ELAPSED_MS
            || self.max_work_rows == 0
            || self.max_work_rows > MAX_WORK_ROWS
        {
            return Err(QueryReject::InvalidBudget);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TruncationReason {
    RowLimit,
    ByteLimit,
    CellLimit,
    WorkLimit,
    ElapsedTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvalRow(pub Vec<Scalar>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryOutcome {
    Complete {
        columns: Vec<ColumnSchema>,
        rows: Vec<EvalRow>,
        provenance: QueryProvenance,
    },
    Truncated {
        columns: Vec<ColumnSchema>,
        rows: Vec<EvalRow>,
        reason: TruncationReason,
        provenance: QueryProvenance,
    },
    Cancelled,
    Rejected(QueryReject),
    Unavailable(AsOfError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AsOfError {
    #[error("no committed snapshot exists at or before the requested time")]
    NoRevisionAtOrBefore,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotArchive {
    revisions: Vec<ArchivedRevision>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ArchivedRevision {
    revision_id: String,
    revision_time_ms: i64,
    tables: SnapshotTables,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ArchiveError {
    #[error("archive revision metadata does not match snapshot provenance")]
    ProvenanceMismatch,
    #[error("duplicate revision identity")]
    DuplicateRevision,
}

impl SnapshotArchive {
    pub fn new(revisions: Vec<SnapshotTables>) -> Result<Self, ArchiveError> {
        let mut archived = Vec::new();
        for tables in revisions {
            let provenance = tables.provenance();
            if archived
                .iter()
                .any(|revision: &ArchivedRevision| revision.revision_id == provenance.revision_id)
            {
                return Err(ArchiveError::DuplicateRevision);
            }
            archived.push(ArchivedRevision {
                revision_id: provenance.revision_id.clone(),
                revision_time_ms: provenance.revision_time_ms,
                tables,
            });
        }
        Ok(Self {
            revisions: archived,
        })
    }

    pub fn select_as_of(&self, as_of_ms: i64) -> Result<&SnapshotTables, AsOfError> {
        self.revisions
            .iter()
            .filter(|revision| revision.revision_time_ms <= as_of_ms)
            .max_by(|left, right| {
                left.revision_time_ms
                    .cmp(&right.revision_time_ms)
                    .then_with(|| left.revision_id.cmp(&right.revision_id))
            })
            .map(|revision| &revision.tables)
            .ok_or(AsOfError::NoRevisionAtOrBefore)
    }
}
