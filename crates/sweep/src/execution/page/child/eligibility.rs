use crate::{SweepError, record};
use inventory_core::{
    catalog::runtime::ArnResourceKind,
    inventory::{AccountId, Region},
    record::{FieldId, RecordRead, Value, ValueRef},
};

pub(super) fn value(
    row: &dyn RecordRead,
    path: &[FieldId],
    expected_service: &str,
    kind: ArnResourceKind,
    scope: (Option<&AccountId>, &Region),
) -> Result<Option<Value>, SweepError> {
    let Some(ValueRef::Text(text)) = record::path_value(row.root(), path)? else {
        return Err(SweepError::Operation(
            "reviewed parent ARN is missing or not text",
        ));
    };
    if matches!(kind, ArnResourceKind::SnsSubscription)
        && matches!(text, "PendingConfirmation" | "Deleted")
    {
        return Ok(None);
    }
    validate(text, expected_service, &kind, scope)?;
    Ok(Some(Value::Text(text.to_owned())))
}

fn validate(
    text: &str,
    expected_service: &str,
    kind: &ArnResourceKind,
    (account, region): (Option<&AccountId>, &Region),
) -> Result<(), SweepError> {
    let Region::Regional(regional_region) = region else {
        return Err(SweepError::Operation(
            "reviewed parent ARN has no trusted request region",
        ));
    };
    let trusted = record::IdentityContext {
        account: account.ok_or(SweepError::Operation(
            "reviewed parent ARN requires caller identity",
        ))?,
        region: regional_region,
    };
    if expected_service != record::trusted_arn::resource_service(kind)
        || record::trusted_arn::validate_resource_arn(text, kind, &trusted, None).is_err()
    {
        return Err(SweepError::Operation(
            "reviewed parent ARN is invalid or outside its trusted scope",
        ));
    }
    Ok(())
}

#[cfg(test)]
use inventory_core::record::Record;
#[cfg(test)]
mod tests;
