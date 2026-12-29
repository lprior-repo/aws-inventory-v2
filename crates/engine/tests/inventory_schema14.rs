#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_core::{
    inventory::{
        Column, InventoryError, Kind, KindSchema, MAX_INVENTORY_COLUMNS, ScalarType, SqlName,
    },
    record::FieldId,
};

#[test]
fn given_inventory_column_budget_when_exceeded_then_schema_admission_rejects_it()
-> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(MAX_INVENTORY_COLUMNS, 256);
    let schema = |count| {
        let columns = (1..=count)
            .map(|field| Ok(Column::new(vec![FieldId::new(field)?], ScalarType::Text)?))
            .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
        Ok::<_, Box<dyn std::error::Error>>(KindSchema::new(
            Kind::parse("AWS::Test::Oversized")?,
            SqlName::parse("test_oversized")?,
            columns,
        ))
    };

    schema(249)??;
    assert!(matches!(schema(250)?, Err(InventoryError::Columns)));
    assert!(matches!(schema(256)?, Err(InventoryError::Columns)));
    Ok(())
}
