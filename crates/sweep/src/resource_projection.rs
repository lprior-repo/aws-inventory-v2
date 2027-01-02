mod trust;
pub(super) use trust::trust_references;

use super::{SweepError, record};
use inventory_core::{
    catalog::runtime::{
        CallablePlan, ExecutionBranch, ReferenceOwnerRule, RelationScope, RelationshipPlan,
        ResourceProjectionPlan,
    },
    inventory::{AccountId, Kind, Region, RegionId},
    record::{FieldId, Key, MapRef, Record, RecordRead, RecordView, Value, ValueRef},
};
use sha2::{Digest, Sha256};

#[cfg(test)]
use inventory_core::inventory::Observation;

pub(super) fn classify(plan: &CallablePlan<'_>, row: &dyn RecordRead) -> Result<Kind, SweepError> {
    plan.classification().map_or_else(
        || Ok(plan.kind().clone()),
        |classification| {
            classification
                .classify(row)
                .cloned()
                .map_err(SweepError::from)
        },
    )
}

#[cfg(test)]
pub(super) fn project(plan: &CallablePlan<'_>, row: &Record) -> Result<Record, SweepError> {
    let Some(projection) = plan.projection() else {
        return Ok(row.clone());
    };
    project_with(projection, row)
}

pub(super) fn select_item(
    plan: &CallablePlan<'_>,
    branch: Option<&ExecutionBranch>,
    row: Record,
    request: &Record,
    response: &Record,
) -> Result<Option<Record>, SweepError> {
    Ok(select_view(plan, branch, row.into(), request, response)?.map(RecordView::into_record))
}

pub(super) fn select_view<'a>(
    plan: &CallablePlan<'_>,
    branch: Option<&ExecutionBranch>,
    row: RecordView<'a>,
    request: &Record,
    response: &Record,
) -> Result<Option<RecordView<'a>>, SweepError> {
    if !crate::row_policy::selected(plan, branch, &row, request, response)? {
        return Ok(None);
    }
    match plan.projection() {
        Some(projection) => project_with(projection, &row).map(|owned| Some(owned.into())),
        None => Ok(Some(row)),
    }
}

pub(super) fn project_with(
    projection: &ResourceProjectionPlan,
    row: &dyn RecordRead,
) -> Result<Record, SweepError> {
    let path = projection.protected_path();
    if path.is_empty() || path.len() > 8 {
        return Err(SweepError::Operation("invalid reviewed projection path"));
    }
    Ok(Record::encode(&project_map(row.root(), path, projection)?)?)
}

fn project_map(
    map: MapRef<'_>,
    path: &[FieldId],
    projection: &ResourceProjectionPlan,
) -> Result<Value, SweepError> {
    let (field, tail) = path
        .split_first()
        .ok_or(SweepError::Operation("empty projection path"))?;
    map.try_iter()?
        .map(|entry| {
            let (key, value) = entry?;
            let replacement = if key != inventory_core::record::KeyRef::Field(*field) {
                value.to_value()?
            } else if tail.is_empty() {
                project_leaf(&value, projection)?
            } else {
                project_child(&value, tail, projection)?
            };
            Ok((key.to_key(), replacement))
        })
        .collect::<Result<_, SweepError>>()
        .map(Value::Map)
}

fn nullable_map<'a>(
    value: &ValueRef<'a>,
    error: &'static str,
) -> Result<Option<MapRef<'a>>, SweepError> {
    match value {
        ValueRef::Map(map) => Ok(Some(*map)),
        ValueRef::Null => Ok(None),
        ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Text(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_)
        | ValueRef::List(_) => Err(SweepError::Operation(error)),
    }
}

fn nullable_text<'a>(
    value: &ValueRef<'a>,
    error: &'static str,
) -> Result<Option<&'a str>, SweepError> {
    match value {
        ValueRef::Text(text) => Ok(Some(*text)),
        ValueRef::Null => Ok(None),
        ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Map(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_)
        | ValueRef::List(_) => Err(SweepError::Operation(error)),
    }
}

fn project_child(
    value: &ValueRef<'_>,
    path: &[FieldId],
    projection: &ResourceProjectionPlan,
) -> Result<Value, SweepError> {
    match nullable_map(value, "projection parent is not a structure")? {
        Some(child) => project_map(child, path, projection),
        None => Ok(Value::Null),
    }
}

fn project_leaf(
    value: &ValueRef<'_>,
    projection: &ResourceProjectionPlan,
) -> Result<Value, SweepError> {
    match projection {
        ResourceProjectionPlan::IamTrustSummary { .. } => trust_summary(value),
        ResourceProjectionPlan::SensitiveDigest { .. } => digest_value(value),
        ResourceProjectionPlan::SensitiveMapDigest { key, .. } => sensitive_map(value, key),
    }
}

fn trust_summary(value: &ValueRef<'_>) -> Result<Value, SweepError> {
    let document = nullable_text(value, "trust document is not text")?;
    let statements = inventory_core::iam_trust::summarize(document)
        .map_err(|_| SweepError::Operation("invalid bounded IAM trust document"))?;
    Ok(Value::Map(
        [
            (
                Key::Name("trust_statements".into()),
                summary_value(&serde_json::Value::Array(statements), 0)?,
            ),
            (
                Key::Name("trust_policy_values_omitted".into()),
                Value::Bool(true),
            ),
        ]
        .into_iter()
        .collect(),
    ))
}

fn sensitive_map(value: &ValueRef<'_>, key: &str) -> Result<Value, SweepError> {
    match nullable_map(value, "sensitive projection target is not a map")? {
        None => Ok(Value::Null),
        Some(map) => map
            .try_iter()?
            .map(|entry| {
                let (name, resolved_value) = entry?;
                let inner_value = if name == inventory_core::record::KeyRef::Name(key) {
                    digest_value(&resolved_value)?
                } else {
                    resolved_value.to_value()?
                };
                Ok((name.to_key(), inner_value))
            })
            .collect::<Result<_, SweepError>>()
            .map(Value::Map),
    }
}

fn digest_value(value: &ValueRef<'_>) -> Result<Value, SweepError> {
    use std::fmt::Write;
    const INVALID: &str = "sensitive metadata text exceeds bounds or has invalid shape";
    let Some(inner_value) = nullable_text(value, INVALID)? else {
        return Ok(Value::Null);
    };
    if inner_value.len() > 16_384 {
        return Err(SweepError::Operation(INVALID));
    }
    let hash = Sha256::digest(inner_value.as_bytes());
    let mut text = String::with_capacity(71);
    text.push_str("sha256:");
    hash.iter()
        .try_for_each(|byte| write!(&mut text, "{byte:02x}"))
        .map_err(|_| SweepError::Operation("digest formatting failed"))?;
    Ok(Value::Text(text))
}

fn summary_value(value: &serde_json::Value, depth: usize) -> Result<Value, SweepError> {
    if depth > 8 {
        return Err(SweepError::Operation("trust summary exceeds depth bound"));
    }
    match value {
        serde_json::Value::Null => Ok(Value::Null),
        serde_json::Value::Bool(bool_value) => Ok(Value::Bool(*bool_value)),
        serde_json::Value::String(string_value) => Ok(Value::Text(string_value.clone())),
        serde_json::Value::Array(values) => values
            .iter()
            .map(|item_value| summary_value(item_value, depth.saturating_add(1)))
            .collect::<Result<_, _>>()
            .map(Value::List),
        serde_json::Value::Object(values) => summary_object(values, depth),
        serde_json::Value::Number(_) => Err(SweepError::Operation(
            "trust summary contains unsupported scalar",
        )),
    }
}

fn summary_object(
    values: &serde_json::Map<String, serde_json::Value>,
    depth: usize,
) -> Result<Value, SweepError> {
    values
        .iter()
        .map(|(key, value)| {
            Ok((
                Key::Name(key.clone()),
                summary_value(value, depth.saturating_add(1))?,
            ))
        })
        .collect::<Result<_, SweepError>>()
        .map(Value::Map)
}

pub(super) fn reference_owner(
    relation: &RelationshipPlan,
    observation: &impl AsRef<inventory_core::inventory::ResourceKey>,
    text: &str,
    home: &RegionId,
) -> Result<(AccountId, Region), SweepError> {
    match &relation.owner {
        ReferenceOwnerRule::Arn(rule) => rule
            .owner(text, &observation.as_ref().region)
            .map_err(SweepError::from),
        ReferenceOwnerRule::ExecutionAccount => {
            match relation.scope {
                RelationScope::AccountRegion => Ok((observation.as_ref().account.clone(), observation.as_ref().region.clone())),
                RelationScope::Account => Ok((observation.as_ref().account.clone(), Region::Global)),
                RelationScope::HomeRegion => Ok((observation.as_ref().account.clone(), Region::Regional(home.clone()))),
                RelationScope::ArnRegion => Ok((observation.as_ref().account.clone(), arn_region(text)?)),
                RelationScope::UrlRegion => url_region_owner(text),
            }
        }
    }
}

fn url_region_owner(text: &str) -> Result<(AccountId, Region), SweepError> {
    let mut parts = text.split('/');
    let host = parts.next().ok_or(SweepError::Operation("URL-region relationship value is not a URL"))?;
    let region = host.split('.').nth(1).filter(|r| !r.is_empty()).ok_or(SweepError::Operation("URL-region relationship value has no region"))?;
    let account = parts.next().filter(|a| !a.is_empty()).ok_or(SweepError::Operation("URL-region relationship value has no account"))?;
    Ok((AccountId::parse(account).map_err(|_| SweepError::Operation("URL-region relationship value has an invalid account"))?, Region::Regional(RegionId::parse(region).map_err(|_| SweepError::Operation("URL-region relationship value has an invalid region"))?)))
}

fn arn_region(text: &str) -> Result<Region, SweepError> {
    let region = text
        .strip_prefix("arn:")
        .and_then(|rest| rest.split(':').nth(2))
        .filter(|region| !region.is_empty())
        .ok_or(SweepError::Operation(
            "ARN-region relationship value is not a regional ARN",
        ))?;
    RegionId::parse(region)
        .map(Region::Regional)
        .map_err(|_| SweepError::Operation("ARN-region relationship value names an invalid region"))
}

#[cfg(test)]
mod tests;
