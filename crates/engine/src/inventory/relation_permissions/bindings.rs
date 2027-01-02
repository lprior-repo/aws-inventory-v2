use super::{PermissionError, scalar, unreviewed};
use inventory_core::{
    catalog::runtime::{
        BindingSource, BindingTransform, BindingValue, CallablePlan, ExecutionBranch,
    },
    record::{FieldId, Key, KeyRef, MapRef, ValueRef},
};

#[derive(Clone, Debug)]
pub(super) struct FixedBinding {
    path: Box<[FieldId]>,
    value: BindingValue,
}

pub(super) fn compile(
    plan: &CallablePlan<'_>,
    branch: Option<&ExecutionBranch>,
) -> Result<Vec<FixedBinding>, PermissionError> {
    plan.effective_bindings(branch)
        .filter_map(|binding| match fixed_value(&binding.source) {
            Ok(Some(mut value)) => {
                normalize(&mut value);
                Some(Ok(FixedBinding {
                    path: binding.path.clone(),
                    value,
                }))
            }
            Ok(None) => None,
            Err(error) => Some(Err(error)),
        })
        .collect()
}

pub(super) fn validate(bindings: &[FixedBinding], request: &[u8]) -> Result<(), PermissionError> {
    if bindings.is_empty() {
        return Ok(());
    }
    let root = if request.is_empty() {
        MapRef::from_bytes_bounded(&[0xA0])?
    } else {
        MapRef::from_bytes_bounded(request)?
    };
    for binding in bindings {
        let Some(value) = scalar(root, &binding.path)? else {
            return Err(unreviewed());
        };
        if !same(&binding.value, &value)? {
            return Err(unreviewed());
        }
    }
    Ok(())
}

fn fixed_value(source: &BindingSource) -> Result<Option<BindingValue>, PermissionError> {
    match source {
        BindingSource::Fixed(value) => Ok(Some(value.clone())),
        BindingSource::Transformed {
            source: matched_source,
            transform,
        } => {
            let Some(value) = fixed_value(matched_source)? else {
                return Ok(None);
            };
            let BindingValue::String(mut string_value) = value else {
                return Err(unreviewed());
            };
            match transform {
                BindingTransform::StripPrefix(prefix) => {
                    if string_value.starts_with(prefix.as_ref()) {
                        string_value.drain(..prefix.len());
                    }
                }
                BindingTransform::FilterList { .. } => return Err(unreviewed()),
            }
            if string_value.is_empty() || string_value.contains('/') {
                return Err(unreviewed());
            }
            Ok(Some(BindingValue::String(string_value)))
        }
        BindingSource::Account
        | BindingSource::AccountList
        | BindingSource::Region
        | BindingSource::RegionList
        | BindingSource::Alternatives(_)
        | BindingSource::ContextFromBranch { .. }
        | BindingSource::ParentIdentity { .. }
        | BindingSource::Operation { .. }
        | BindingSource::OperationArn { .. }
        | BindingSource::OperationUrl { .. }
        | BindingSource::Context { .. } => Ok(None),
    }
}

fn normalize(value: &mut BindingValue) {
    match value {
        BindingValue::List(values) => values.iter_mut().for_each(normalize),
        BindingValue::Object(values) => {
            values.sort_unstable_by(|left, right| left.0.cmp(&right.0));
            values
                .iter_mut()
                .for_each(|(_, item_value)| normalize(item_value));
        }
        BindingValue::String(_)
        | BindingValue::Integer(_)
        | BindingValue::Boolean(_)
        | BindingValue::Float(_)
        | BindingValue::Bytes(_)
        | BindingValue::Timestamp(_)
        | BindingValue::Strings(_) => {}
    }
}

fn same(expected: &BindingValue, actual: &ValueRef<'_>) -> Result<bool, PermissionError> {
    let equal = match (expected, actual) {
        (BindingValue::String(string_expected), ValueRef::Text(text_actual)) => {
            string_expected.as_str() == *text_actual
        }
        (BindingValue::Integer(integer_expected), ValueRef::Int(int_actual)) => {
            integer_expected == int_actual
        }
        (BindingValue::Boolean(boolean_expected), ValueRef::Bool(bool_actual)) => {
            boolean_expected == bool_actual
        }
        (BindingValue::Float(float_expected), ValueRef::Float(float_actual)) => {
            float_expected == float_actual
        }
        (BindingValue::Bytes(bytes_expected), ValueRef::Bytes(bytes_actual)) => {
            bytes_expected.as_ref() == *bytes_actual
        }
        (BindingValue::Timestamp(timestamp_expected), ValueRef::Time(time_actual)) => {
            timestamp_expected == time_actual
        }
        (BindingValue::Strings(strings_expected), ValueRef::List(list_actual)) => {
            if list_actual.count()? != strings_expected.len() {
                return Ok(false);
            }
            for (current_expected, current_actual) in
                strings_expected.iter().zip(list_actual.try_iter()?)
            {
                if !matches!(current_actual?, ValueRef::Text(text_actual) if text_actual == current_expected.as_str())
                {
                    return Ok(false);
                }
            }
            true
        }
        (BindingValue::List(list_expected), ValueRef::List(list_actual)) => {
            if list_actual.count()? != list_expected.len() {
                return Ok(false);
            }
            for (current_expected, current_actual) in
                list_expected.iter().zip(list_actual.try_iter()?)
            {
                if !same(current_expected, &current_actual?)? {
                    return Ok(false);
                }
            }
            true
        }
        (BindingValue::Object(object_expected), ValueRef::Map(map_actual)) => {
            if map_actual.count()? != object_expected.len() {
                return Ok(false);
            }
            for ((expected_key, current_expected), current_actual) in
                object_expected.iter().zip(map_actual.try_iter()?)
            {
                let (actual_key, resolved_actual) = current_actual?;
                let inner_expected_key = match expected_key {
                    Key::Field(field) => KeyRef::Field(*field),
                    Key::Name(name) => KeyRef::Name(name),
                };
                if inner_expected_key != actual_key || !same(current_expected, &resolved_actual)? {
                    return Ok(false);
                }
            }
            true
        }
        (BindingValue::String(_), _) => false,
        (BindingValue::Integer(_), _) => false,
        (BindingValue::Boolean(_), _) => false,
        (BindingValue::Float(_), _) => false,
        (BindingValue::Bytes(_), _) => false,
        (BindingValue::Timestamp(_), _) => false,
        (BindingValue::Strings(_), _) => false,
        (BindingValue::List(_), _) => false,
        (BindingValue::Object(_), _) => false,
    };
    Ok(equal)
}
