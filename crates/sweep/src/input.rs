use inventory_core::record::{FieldId, Key, Record, Value};

use super::SweepError;

pub(crate) mod fixed_input;
#[cfg(test)]
mod fixed_input_enum_tests;

const MAX_PATH_FIELDS: usize = 8;

pub(super) struct InputField {
    pub path: Box<[FieldId]>,
    pub value: Value,
}

#[cfg(test)]
pub(super) fn requires_parent(plan: &inventory_core::catalog::runtime::CallablePlan<'_>) -> bool {
    plan.bindings()
        .iter()
        .any(|binding| dependent(&binding.source))
}

pub(crate) fn requires_parent_branch(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    branch: Option<&inventory_core::catalog::runtime::ExecutionBranch>,
) -> bool {
    plan.effective_bindings(branch)
        .any(|binding| dependent(&binding.source))
}

fn dependent(source: &inventory_core::catalog::runtime::BindingSource) -> bool {
    use inventory_core::catalog::runtime::BindingSource;
    let mut current = source;
    while let BindingSource::Transformed {
        source: matched_source,
        ..
    } = current
    {
        current = matched_source;
    }
    match current {
        BindingSource::ParentIdentity { .. }
        | BindingSource::Operation { .. }
        | BindingSource::OperationArn { .. }
        | BindingSource::OperationUrl { .. }
        | BindingSource::Context { .. }
        | BindingSource::Alternatives(_)
        | BindingSource::ContextFromBranch { .. } => true,
        BindingSource::Account
        | BindingSource::AccountList
        | BindingSource::Region
        | BindingSource::RegionList
        | BindingSource::Fixed(_)
        | BindingSource::Transformed { .. } => false,
    }
}

pub(super) fn root_bindings(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    account: Option<&inventory_core::inventory::AccountId>,
    region: Option<&inventory_core::inventory::Region>,
) -> Result<Record, SweepError> {
    root_bindings_branch(plan, None, account, region)
}

pub(crate) fn root_bindings_branch(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    branch: Option<&inventory_core::catalog::runtime::ExecutionBranch>,
    account: Option<&inventory_core::inventory::AccountId>,
    region: Option<&inventory_core::inventory::Region>,
) -> Result<Record, SweepError> {
    let mut fields = Vec::new();
    fields.try_reserve(
        plan.bindings()
            .len()
            .saturating_add(branch.map_or(0, |item_branch| item_branch.bindings.len())),
    )?;
    for binding in plan.effective_bindings(branch) {
        let value = binding_value(&binding.source, account, region)?.ok_or(
            SweepError::Operation("dependent input binding requires a reviewed parent"),
        )?;
        fields.push(InputField {
            path: binding.path.clone(),
            value,
        });
    }
    merge_input(&empty_record()?, &fields)
}

pub(crate) fn empty_record() -> Result<Record, SweepError> {
    Record::encode(&Value::Map(std::collections::BTreeMap::new())).map_err(SweepError::from)
}

fn binding_value(
    source: &inventory_core::catalog::runtime::BindingSource,
    account: Option<&inventory_core::inventory::AccountId>,
    region: Option<&inventory_core::inventory::Region>,
) -> Result<Option<Value>, SweepError> {
    use inventory_core::catalog::runtime::BindingSource;
    let mut current = source;
    let mut transforms = Vec::new();
    while let BindingSource::Transformed {
        source: matched_source,
        transform,
    } = current
    {
        transforms.push(transform);
        current = matched_source;
    }
    let mut value = match current {
        BindingSource::Account => account_value(account),
        BindingSource::AccountList => account_value(account)
            .map(|value| value.map(|list_value| Value::List(vec![list_value]))),
        BindingSource::Region => region_value(region),
        BindingSource::RegionList => region_list(region),
        BindingSource::Fixed(value) => fixed_input::value(value).map(Some),
        BindingSource::ParentIdentity { .. }
        | BindingSource::Operation { .. }
        | BindingSource::OperationArn { .. }
        | BindingSource::OperationUrl { .. }
        | BindingSource::Context { .. }
        | BindingSource::Alternatives(_)
        | BindingSource::ContextFromBranch { .. } => Ok(None),
        BindingSource::Transformed { .. } => Ok(None),
    }?;
    for transform in transforms.into_iter().rev() {
        value = value
            .map(|inner_value| transform_value(inner_value, transform))
            .transpose()?;
    }
    Ok(value)
}

fn account_value(
    account: Option<&inventory_core::inventory::AccountId>,
) -> Result<Option<Value>, SweepError> {
    bootstrap_text(
        account.map(inventory_core::inventory::AccountId::as_str),
        "account binding unavailable during bootstrap",
    )
}

fn region_value(
    region: Option<&inventory_core::inventory::Region>,
) -> Result<Option<Value>, SweepError> {
    bootstrap_text(
        region.map(inventory_core::inventory::Region::as_str),
        "region binding unavailable during bootstrap",
    )
}

fn bootstrap_text(value: Option<&str>, error: &'static str) -> Result<Option<Value>, SweepError> {
    value
        .map(|text_value| Some(Value::Text(text_value.to_owned())))
        .ok_or(SweepError::Operation(error))
}

fn region_list(
    region: Option<&inventory_core::inventory::Region>,
) -> Result<Option<Value>, SweepError> {
    match region {
        Some(inventory_core::inventory::Region::Regional(regional_region)) => Ok(Some(
            Value::List(vec![Value::Text(regional_region.as_str().to_owned())]),
        )),
        _ => Err(SweepError::Operation(
            "region list binding requires the routed request region",
        )),
    }
}

pub(crate) fn transform_value(
    value: Value,
    transform: &inventory_core::catalog::runtime::BindingTransform,
) -> Result<Value, SweepError> {
    use inventory_core::catalog::runtime::BindingTransform;
    let Value::Text(mut text) = value else {
        return Err(SweepError::Operation(
            "reviewed binding transform requires text",
        ));
    };
    match transform {
        BindingTransform::StripPrefix(prefix) => {
            if text.starts_with(prefix.as_ref()) {
                text.drain(..prefix.len());
            }
            if text.is_empty() || text.contains('/') {
                return Err(SweepError::Operation(
                    "reviewed binding transform requires a nonempty bare identifier",
                ));
            }
            Ok(Value::Text(text))
        }
        BindingTransform::FilterList {
            name,
            name_field,
            values_field,
        } => {
            if text.is_empty() {
                return Ok(Value::Text(text));
            }
            let filter = std::collections::BTreeMap::from([
                (Key::Field(*name_field), Value::Text(name.to_string())),
                (
                    Key::Field(*values_field),
                    Value::List(vec![Value::Text(text)]),
                ),
            ]);
            Ok(Value::List(vec![Value::Map(filter)]))
        }
    }
}

pub(super) fn merge_input(base: &Record, fields: &[InputField]) -> Result<Record, SweepError> {
    Record::encode(&merge_input_value(base, fields)?).map_err(SweepError::from)
}

pub(super) fn merge_input_value(base: &Record, fields: &[InputField]) -> Result<Value, SweepError> {
    let mut root = std::collections::BTreeMap::new();
    for entry in base.root().try_iter()? {
        let (key, value) = entry?;
        root.insert(key.to_key(), value.to_value()?);
    }
    fields
        .iter()
        .try_for_each(|field| insert_path(&mut root, field))?;
    Ok(Value::Map(root))
}

fn insert_path(
    root: &mut std::collections::BTreeMap<Key, Value>,
    field: &InputField,
) -> Result<(), SweepError> {
    if field.path.is_empty() || field.path.len() > MAX_PATH_FIELDS {
        return Err(SweepError::Operation(
            "input binding path exceeds compiled bounds",
        ));
    }
    let parents = field.path.len().saturating_sub(1);
    let target = parent_map(root, field.path.iter().take(parents))?;
    let leaf = field
        .path
        .last()
        .copied()
        .ok_or(SweepError::Operation("input binding path is empty"))?;
    target.insert(Key::Field(leaf), field.value.clone());
    Ok(())
}

fn parent_map<'a, 'b>(
    root: &'a mut std::collections::BTreeMap<Key, Value>,
    parents: impl Iterator<Item = &'b FieldId>,
) -> Result<&'a mut std::collections::BTreeMap<Key, Value>, SweepError> {
    let mut target = root;
    for id in parents {
        let value = target
            .entry(Key::Field(*id))
            .or_insert_with(|| Value::Map(std::collections::BTreeMap::new()));
        target = match value {
            Value::Map(children) => children,
            Value::Null
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::Bytes(_)
            | Value::Time(_)
            | Value::List(_) => return Err(SweepError::Operation("input binding paths collide")),
        };
    }
    Ok(target)
}

#[cfg(test)]
mod transform_tests {
    use super::*;
    use inventory_core::catalog::runtime::BindingTransform;

    #[test]
    fn reviewed_prefix_removes_only_one_exact_type_prefix() -> Result<(), SweepError> {
        let transform = BindingTransform::StripPrefix("/hostedzone/".into());
        for text in ["Z123", "/hostedzone/Z123"] {
            assert_eq!(
                transform_value(Value::Text(text.to_owned()), &transform)?,
                Value::Text("Z123".to_owned())
            );
        }
        for text in [
            "",
            "/hostedzone/",
            "/hostedzone//Z123",
            "/delegationset/N123",
            "Z/123",
        ] {
            assert!(
                transform_value(Value::Text(text.to_owned()), &transform).is_err(),
                "{text}"
            );
        }
        assert!(transform_value(Value::Int(1), &transform).is_err());
        Ok(())
    }
}
