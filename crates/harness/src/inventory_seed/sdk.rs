use super::{config::{MutationPermit, SeedError}, model::SeedOperation};
use inventory_core::record::{FieldId, Key, Record, Value};
use inventory_sdk_runtime::{Context, SdkServiceError};
use std::collections::BTreeMap;

pub(super) fn input_value(
    fields: impl IntoIterator<Item = (Vec<FieldId>, Value)>,
) -> Result<Value, SeedError> {
    let mut values = BTreeMap::new();
    for (path, value) in fields {
        insert_path(&mut values, &path, value)?;
    }
    Ok(Value::Map(values))
}

pub(super) fn input_record(
    fields: impl IntoIterator<Item = (Vec<FieldId>, Value)>,
) -> Result<Record, SeedError> {
    Ok(Record::encode(&input_value(fields)?)?)
}

fn insert_path(
    map: &mut BTreeMap<Key, Value>,
    path: &[FieldId],
    value: Value,
) -> Result<(), SeedError> {
    let Some((field, rest)) = path.split_first() else {
        return Err(SeedError::Invalid("seed input field path is empty"));
    };
    let key = Key::Field(*field);
    if rest.is_empty() {
        return map
            .insert(key, value)
            .is_none()
            .then_some(())
            .ok_or(SeedError::Invalid("seed input field path is duplicated"));
    }
    let nested = map
        .entry(key)
        .or_insert_with(|| Value::Map(BTreeMap::new()));
    match nested {
        Value::Map(nested) => insert_path(nested, rest, value),
        _ => Err(SeedError::Invalid("seed input field paths conflict")),
    }
}

pub(super) async fn call_mutation(
    _permit: &MutationPermit,
    context: &Context,
    operation: SeedOperation<'_>,
    input: Value,
) -> Result<Record, SeedError> {
    let service = operation.service.name()?;
    let name = operation.operation.name()?;
    inventory_sdk_services_harness::invoke(context, service, name, input)
        .await
        .map(|page| page.record)
        .map_err(service_error)
}

pub(super) async fn call(
    context: &Context,
    operation: SeedOperation<'_>,
    input: Value,
) -> Result<Record, SeedError> {
    let service = operation.service.name()?;
    let name = operation.operation.name()?;
    inventory_sdk_services::invoke(context, service, name, input)
        .await
        .map(|page| page.record)
        .map_err(service_error)
}

fn service_error(error: SdkServiceError) -> SeedError {
    match error.service_code {
        Some(code) => SeedError::Rejected {
            code,
            message: error.message,
        },
        None => SeedError::Message(format!("{:?}: {}", error.kind, error.message)),
    }
}
