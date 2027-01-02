use super::{
    config::{MutationPermit, SeedError},
    model::SeedOperation,
};
use inventory_core::record::{FieldId, Key, Record, Value};
use inventory_sdk_runtime::{Context, SdkServiceError};
use inventory_wire::Services;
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

#[cfg(test)]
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
    if path.is_empty() {
        return Err(SeedError::Invalid("seed input field path is empty"));
    }
    let mut current = map;
    for field in path.iter().take(path.len().saturating_sub(1)) {
        let key = Key::Field(*field);
        let nested = current
            .entry(key)
            .or_insert_with(|| Value::Map(BTreeMap::new()));
        match nested {
            Value::Map(map_nested) => current = map_nested,
            Value::Null
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::Bytes(_)
            | Value::Time(_)
            | Value::List(_) => {
                return Err(SeedError::Invalid("seed input field paths conflict"));
            }
        }
    }
    let Some(field) = path.last() else {
        return Err(SeedError::Invalid("seed input field path is empty"));
    };
    let key = Key::Field(*field);
    if current.insert(key, value).is_some() {
        return Err(SeedError::Invalid("seed input field path is duplicated"));
    }
    Ok(())
}

pub(super) async fn call(
    _permit: &MutationPermit,
    services: &Services<'_>,
    context: &Context,
    operation: SeedOperation<'_>,
    input: Value,
) -> Result<Record, SeedError> {
    let service = operation.service.name()?;
    let name = operation.operation.name()?;
    inventory_wire::invoke(
        services,
        context,
        inventory_wire::OperationTarget {
            service,
            operation: name,
            signing_name: None,
        },
        input,
    )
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
        None => {
            let code = error.status.map_or_else(
                || format!("{:?}", error.kind),
                |status| status.as_str().to_owned(),
            );
            SeedError::Rejected {
                code,
                message: error.message,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_sdk_error_without_service_code_when_reported_then_status_or_kind_is_rejected_code()
    -> Result<(), Box<dyn std::error::Error>> {
        let status_error = SdkServiceError::new(
            Some(http::StatusCode::SERVICE_UNAVAILABLE),
            None,
            "temporarily unavailable",
            http::HeaderMap::new(),
        );
        match service_error(status_error) {
            SeedError::Rejected { code, message } => {
                assert_eq!(code, "503");
                assert_eq!(message, "temporarily unavailable");
            }
            _ => return Err("status fallback must be a rejected seed".into()),
        }
        let kind_error =
            SdkServiceError::from_api_error(inventory_engine::limiter::ApiError::EndpointAbsent);
        match service_error(kind_error) {
            SeedError::Rejected { code, message } => {
                assert_eq!(code, "EndpointAbsent");
                assert_eq!(
                    message,
                    "The system resolver returned no address for the AWS service endpoint"
                );
            }
            _ => return Err("kind fallback must be a rejected seed".into()),
        }
        Ok(())
    }
}
