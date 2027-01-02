use crate::inventory::StoreError;
use inventory_core::{inventory::EdgeSource, record::FieldId};

pub(in super::super) fn edge_source(value: &str) -> Result<EdgeSource, StoreError> {
    if value == "model" {
        Ok(EdgeSource::Model)
    } else if value == "reviewed-rule" {
        Ok(EdgeSource::ReviewedRule)
    } else if value == "inferred-exact" {
        Ok(EdgeSource::InferredExact)
    } else {
        Err(StoreError::Invalid("unknown stored edge source"))
    }
}

pub(in super::super) fn reference_scope(
    account: &str,
    region: &str,
) -> Result<Vec<u8>, StoreError> {
    let mut bytes = Vec::new();
    put_component(&mut bytes, account)?;
    put_component(&mut bytes, region)?;
    Ok(bytes)
}

pub(super) fn put_component(out: &mut Vec<u8>, text: &str) -> Result<(), StoreError> {
    let len = u32::try_from(text.len())
        .map_err(|_| StoreError::Invalid("reference scope component too long"))?;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    Ok(())
}

pub(in super::super) fn reference_path(path: &[FieldId]) -> Vec<u8> {
    path.iter()
        .flat_map(|field| field.value().to_be_bytes())
        .collect()
}
