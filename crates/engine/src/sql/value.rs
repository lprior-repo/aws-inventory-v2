use super::{Budget, SqlDomainError};
use sqlx::{
    Column, Row, TypeInfo, ValueRef,
    postgres::{PgRow, PgValueFormat},
};
mod binary;

#[derive(Clone, Debug, PartialEq)]
pub enum SqlValue {
    Null,
    Bool(bool),
    Int(i64),
    Real(f64),
    Text(String),
    Bytes(Vec<u8>),
    Timestamp { seconds: i64, micros: u32 },
    Json(String),
}

pub(super) fn decode(row: &PgRow, index: usize, budget: &mut Budget) -> Result<SqlValue, SqlDomainError> {
    let column = row
        .columns()
        .get(index)
        .ok_or(SqlDomainError::InvalidValue("missing column"))?;
    let raw = row.try_get_raw(index)?;
    let kind = binary::Kind::parse(column.name(), column.type_info().name())?;
    if raw.is_null() {
        return Ok(SqlValue::Null);
    }
    if raw.format() != PgValueFormat::Binary {
        return Err(SqlDomainError::InvalidValue("expected binary protocol"));
    }
    let bytes = raw
        .as_bytes()
        .map_err(|_| SqlDomainError::InvalidValue("missing binary payload"))?;
    budget.charge_bytes(bytes.len())?;
    kind.decode(bytes)
}
