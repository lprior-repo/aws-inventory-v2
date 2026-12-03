use std::collections::BTreeSet;

use crate::model::{CodegenError, OperationModel, ServiceModel};

pub(super) fn render(services: &[&ServiceModel]) -> Result<String, CodegenError> {
    let mut rows = String::from("service\toperation\tsdk_crate\tsdk_operation\taccepted_aliases\n");
    services.iter().try_for_each(|service| {
        service.operations.iter().try_for_each(|operation| {
            let aliases = operation_aliases(operation);
            validate_token(&service.catalog_name, &service.catalog_name)?;
            validate_token(&service.catalog_name, &operation.operation)?;
            validate_token(&service.catalog_name, &operation.sdk_crate)?;
            validate_token(&service.catalog_name, &operation.method)?;
            aliases
                .iter()
                .try_for_each(|alias| validate_token(&service.catalog_name, alias))?;
            rows.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                service.catalog_name,
                operation.operation,
                operation.sdk_crate,
                operation.method,
                aliases.join("|")
            ));
            Ok::<(), CodegenError>(())
        })
    })?;
    Ok(rows)
}

pub(super) fn accepted_operation_names(operation: &OperationModel) -> Vec<&str> {
    std::iter::once(operation.operation.as_str())
        .chain(operation_aliases(operation))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn operation_aliases(operation: &OperationModel) -> Vec<&str> {
    operation
        .aliases
        .iter()
        .map(String::as_str)
        .chain(std::iter::once(operation.method.as_str()))
        .filter(|alias| *alias != operation.operation.as_str())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn validate_token(service: &str, token: &str) -> Result<(), CodegenError> {
    if token.is_empty()
        || token
            .chars()
            .any(|character| matches!(character, '\t' | '\n' | '\r' | '|'))
        || !token.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' || byte == b'.'
        })
    {
        return Err(CodegenError::InvalidModel {
            service: service.to_owned(),
            detail: format!("dispatch manifest contains invalid token {token:?}"),
        });
    }
    Ok(())
}
