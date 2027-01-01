use super::{InventoryError, Kind, SqlName};

use crate::record::FieldId;
use std::fmt::Write;

pub const MAX_INVENTORY_COLUMNS: usize = 256;
const BASE_COLUMNS: usize = 7;

const _: () = assert!(MAX_INVENTORY_COLUMNS > BASE_COLUMNS);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarType {
    Bool,
    Integer,
    Real,
    Text,
    Blob,
    Timestamp,
}

impl ScalarType {
    #[must_use]
    pub const fn physical_columns(self) -> usize {
        match self {
            Self::Real | Self::Timestamp => 2,
            Self::Bool | Self::Integer | Self::Text | Self::Blob => 1,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct Column {
    name: String,
    path: Box<[FieldId]>,
    scalar: ScalarType,
}

impl Column {
    pub fn new(path: Vec<FieldId>, scalar: ScalarType) -> Result<Self, InventoryError> {
        if path.is_empty() || path.len() > 8 {
            return Err(InventoryError::Path);
        }
        let name = path.iter().try_fold(String::from("f"), |mut name, field| {
            write!(&mut name, "_{}", field.value())?;
            Ok::<_, std::fmt::Error>(name)
        })?;
        Ok(Self {
            name: super::shorten_sql_name(name)?,
            path: path.into_boxed_slice(),
            scalar,
        })
    }

    #[must_use]
    pub fn selected_scalar(scalar: ScalarType) -> Self {
        Self {
            name: "value".to_owned(),
            path: Box::new([]),
            scalar,
        }
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
    #[must_use]
    pub fn path(&self) -> &[FieldId] {
        &self.path
    }
    #[must_use]
    pub const fn scalar(&self) -> ScalarType {
        self.scalar
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct KindSchema {
    kind: Kind,
    table: SqlName,
    columns: Box<[Column]>,
}

impl KindSchema {
    pub fn new(kind: Kind, table: SqlName, columns: Vec<Column>) -> Result<Self, InventoryError> {
        Ok(Self {
            kind,
            table,
            columns: canonical_columns(columns)?,
        })
    }

    #[must_use]
    pub const fn kind(&self) -> &Kind {
        &self.kind
    }
    #[must_use]
    pub const fn table(&self) -> &SqlName {
        &self.table
    }
    #[must_use]
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }
}

fn canonical_columns(mut columns: Vec<Column>) -> Result<Box<[Column]>, InventoryError> {
    columns.sort_unstable_by(|left, right| left.path.cmp(&right.path));
    validate_column_budget(&columns)?;
    let mut names = std::collections::BTreeSet::new();
    if columns.iter().any(|column| !names.insert(column.name())) {
        return Err(InventoryError::DuplicateColumn);
    }
    Ok(columns.into_boxed_slice())
}

fn validate_column_budget(columns: &[Column]) -> Result<(), InventoryError> {
    let count = columns.iter().try_fold(BASE_COLUMNS, |count, column| {
        count
            .checked_add(column.scalar.physical_columns())
            .ok_or(InventoryError::Columns)
    })?;
    if count > MAX_INVENTORY_COLUMNS {
        return Err(InventoryError::Columns);
    }
    Ok(())
}
