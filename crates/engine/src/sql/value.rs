use super::{Budget, SqlError};
use sqlx::{
    Column, Row, TypeInfo, ValueRef,
    postgres::{PgRow, PgValueFormat},
};
pub(crate) mod binary;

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

pub(super) fn decode(row: &PgRow, index: usize, budget: &mut Budget) -> Result<SqlValue, SqlError> {
    let column = row
        .columns()
        .get(index)
        .ok_or(binary::BinaryError::InvalidValue("missing column"))
        .map_err(SqlError::from)?;
    let raw = row.try_get_raw(index)?;
    let kind = binary::Kind::parse(column.name(), column.type_info().name()).map_err(SqlError::from)?;
    if raw.is_null() {
        return Ok(SqlValue::Null);
    }
    if raw.format() != PgValueFormat::Binary {
        return Err(binary::BinaryError::InvalidValue("expected binary protocol").into());
    }
    let bytes = raw
        .as_bytes()
        .map_err(|_| binary::BinaryError::InvalidValue("missing binary payload"))
        .map_err(SqlError::from)?;
    budget.charge_bytes(bytes.len()).map_err(SqlError::from)?;
    kind.decode(bytes).map_err(SqlError::from)
}
