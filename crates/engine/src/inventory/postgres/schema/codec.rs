use crate::inventory::StoreError;
use inventory_core::{
    inventory::{
        Column, InventoryError, Kind, KindSchema, MAX_INVENTORY_COLUMNS, ScalarType, SqlName,
    },
    record::FieldId,
};

pub(super) fn encode_schema(schema: &KindSchema) -> Result<Vec<u8>, StoreError> {
    let count = u16::try_from(schema.columns().len())
        .map_err(|_| StoreError::Invalid("too many schema columns"))?;
    let mut bytes = count.to_be_bytes().to_vec();
    for column in schema.columns() {
        bytes.push(
            u8::try_from(column.path().len())
                .map_err(|_| StoreError::Invalid("schema path too long"))?,
        );
        for field in column.path() {
            bytes.extend_from_slice(&field.value().to_be_bytes());
        }
        bytes.push(scalar_code(column.scalar()));
    }
    Ok(bytes)
}

pub(super) fn decode_schema(
    kind: &str,
    table: &str,
    bytes: &[u8],
) -> Result<KindSchema, StoreError> {
    let mut cursor = SchemaCursor { bytes, offset: 0 };
    let count = usize::from(cursor.u16()?);
    if count > MAX_INVENTORY_COLUMNS {
        return Err(InventoryError::Columns.into());
    }
    let columns = (0..count)
        .map(|_| decode_column(&mut cursor))
        .collect::<Result<Vec<_>, _>>()?;
    if !cursor.finished() {
        return Err(StoreError::Invalid("trailing schema bytes"));
    }
    Ok(KindSchema::new(
        Kind::parse(kind)?,
        SqlName::parse(table)?,
        columns,
    )?)
}

fn decode_column(cursor: &mut SchemaCursor<'_>) -> Result<Column, StoreError> {
    let len = usize::from(cursor.byte()?);
    if len > 8 {
        return Err(StoreError::Invalid("schema path exceeds bounds"));
    }
    let path = (0..len)
        .map(|_| FieldId::new(cursor.u32()?).map_err(StoreError::from))
        .collect::<Result<Vec<_>, _>>()?;
    let scalar = decode_scalar(cursor.byte()?)?;
    if path.is_empty() {
        return Ok(Column::selected_scalar(scalar));
    }
    Column::new(path, scalar).map_err(StoreError::from)
}

fn scalar_code(scalar: ScalarType) -> u8 {
    match scalar {
        ScalarType::Bool => 0,
        ScalarType::Integer => 1,
        ScalarType::Real => 2,
        ScalarType::Text => 3,
        ScalarType::Blob => 4,
        ScalarType::Timestamp => 5,
    }
}

fn decode_scalar(code: u8) -> Result<ScalarType, StoreError> {
    match code {
        0 => Ok(ScalarType::Bool),
        1 => Ok(ScalarType::Integer),
        2 => Ok(ScalarType::Real),
        3 => Ok(ScalarType::Text),
        4 => Ok(ScalarType::Blob),
        5 => Ok(ScalarType::Timestamp),
        6..=u8::MAX => Err(StoreError::Invalid("unknown schema scalar")),
    }
}

struct SchemaCursor<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl SchemaCursor<'_> {
    fn byte(&mut self) -> Result<u8, StoreError> {
        let value = self
            .bytes
            .get(self.offset)
            .copied()
            .ok_or(StoreError::Invalid("truncated schema definition"))?;
        self.offset = self
            .offset
            .checked_add(1)
            .ok_or(StoreError::Invalid("schema offset overflow"))?;
        Ok(value)
    }

    fn u16(&mut self) -> Result<u16, StoreError> {
        Ok(u16::from_be_bytes([self.byte()?, self.byte()?]))
    }

    fn u32(&mut self) -> Result<u32, StoreError> {
        Ok(u32::from_be_bytes([
            self.byte()?,
            self.byte()?,
            self.byte()?,
            self.byte()?,
        ]))
    }

    fn finished(&self) -> bool {
        self.offset == self.bytes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excessive_count_is_rejected_before_reading_column_bytes() {
        for count in [
            MAX_INVENTORY_COLUMNS.saturating_add(1),
            usize::from(u16::MAX),
        ] {
            let converted_count = u16::try_from(count);
            assert!(converted_count.is_ok());
            if let Ok(resolved_count) = converted_count {
                assert!(matches!(
                    decode_schema(
                        "AWS::EC2::Instance",
                        "instances",
                        &resolved_count.to_be_bytes()
                    ),
                    Err(StoreError::Domain(InventoryError::Columns))
                ));
            }
        }
    }

    #[test]
    fn valid_schema_round_trips_and_truncation_still_fails() -> Result<(), StoreError> {
        let kind = Kind::parse("AWS::EC2::Instance")?;
        let table = SqlName::parse("instances")?;
        let schema = KindSchema::new(kind, table, vec![Column::selected_scalar(ScalarType::Text)])?;
        let bytes = encode_schema(&schema)?;
        assert_eq!(
            decode_schema(schema.kind().as_str(), schema.table().as_str(), &bytes)?,
            schema
        );
        assert!(matches!(
            decode_schema(schema.kind().as_str(), schema.table().as_str(), &[0, 1]),
            Err(StoreError::Invalid("truncated schema definition"))
        ));
        Ok(())
    }
}
