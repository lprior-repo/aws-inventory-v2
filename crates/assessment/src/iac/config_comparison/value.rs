use inventory_core::record::{KeyRef, ListRef, MapRef, RecordError, ValueRef};

use super::super::declared_config::{ConfiguredValue, DeclaredPropertyValue, DeclaredValue};
use super::{ComparisonUnknownReason, PropertyResult, decimal, decision};

pub(super) fn compare_values(
    declared: DeclaredPropertyValue<'_>,
    observed: Option<ValueRef<'_>>,
    depth: usize,
) -> Result<PropertyResult, RecordError> {
    match declared {
        DeclaredPropertyValue::Unknown(reason) => {
            let status = decision::decide(false, observed.is_some(), false, false, false);
            Ok(publish(
                status,
                ComparisonUnknownReason::Declaration(reason.clone()),
            ))
        }
        DeclaredPropertyValue::Absent => {
            let status = decision::decide(false, observed.is_some(), false, false, false);
            Ok(publish(
                status,
                ComparisonUnknownReason::DeclaredPropertyAbsent,
            ))
        }
        DeclaredPropertyValue::ExplicitNull => compare_null(observed),
        DeclaredPropertyValue::Known(DeclaredValue::Sensitive | DeclaredValue::SensitiveNull) => {
            let status = decision::decide(true, observed.is_some(), true, false, true);
            Ok(publish(status, ComparisonUnknownReason::SensitiveValue))
        }
        DeclaredPropertyValue::Known(value) => compare_known(value, observed, depth),
    }
}

fn compare_null(observed: Option<ValueRef<'_>>) -> Result<PropertyResult, RecordError> {
    match observed {
        Some(ValueRef::Null) => Ok(PropertyResult::Match),
        None => Ok(PropertyResult::Unknown(
            ComparisonUnknownReason::MissingInventoryFact,
        )),
        Some(_) => Ok(PropertyResult::Unknown(
            ComparisonUnknownReason::IncomparableType,
        )),
    }
}

fn compare_known(
    declared: &DeclaredValue,
    observed: Option<ValueRef<'_>>,
    depth: usize,
) -> Result<PropertyResult, RecordError> {
    let Some(present_observed) = observed else {
        let status = decision::decide(true, false, false, false, false);
        return Ok(publish(
            status,
            ComparisonUnknownReason::MissingInventoryFact,
        ));
    };
    if depth > super::MAX_COMPARISON_DEPTH {
        let status = decision::decide(true, true, false, false, false);
        return Ok(publish(
            status,
            ComparisonUnknownReason::UnsupportedValueShape,
        ));
    }
    match (declared, present_observed) {
        (DeclaredValue::Boolean(expected), ValueRef::Bool(actual)) => {
            let status = decision::decide_boolean(Some(*expected), Some(actual), false);
            Ok(publish(status, ComparisonUnknownReason::IncomparableType))
        }
        (DeclaredValue::String(expected), ValueRef::Text(actual)) => {
            let status = decision::decide(true, true, true, expected == actual, false);
            Ok(publish(status, ComparisonUnknownReason::IncomparableType))
        }
        (DeclaredValue::Number(expected), ValueRef::Int(actual)) => {
            let comparison = compare_number_to_integer(expected, actual);
            let status = decision::decide_numeric(comparison);
            let unknown_reason = if comparison.is_none() {
                ComparisonUnknownReason::NumericPrecisionAmbiguous
            } else {
                ComparisonUnknownReason::IncomparableType
            };
            Ok(publish(status, unknown_reason))
        }
        (DeclaredValue::Number(expected), ValueRef::Float(actual)) => {
            let comparison = compare_number_to_float(expected, actual.to_f64());
            let status = decision::decide_numeric(comparison);
            Ok(publish(status, ComparisonUnknownReason::IncomparableType))
        }
        (DeclaredValue::Array(expected), ValueRef::List(actual)) => {
            compare_array(expected, actual, depth.saturating_add(1))
        }
        (DeclaredValue::Object(expected), ValueRef::Map(actual)) => {
            compare_object(expected, actual, depth.saturating_add(1))
        }
        (DeclaredValue::Sensitive | DeclaredValue::SensitiveNull, _) => {
            let status = decision::decide(true, true, true, false, true);
            Ok(publish(status, ComparisonUnknownReason::SensitiveValue))
        }
        (DeclaredValue::Null, ValueRef::Null) => Ok(PropertyResult::Match),
        (DeclaredValue::Null, _) => Ok(PropertyResult::Unknown(
            ComparisonUnknownReason::IncomparableType,
        )),
        _ => {
            let status = decision::decide(true, true, false, false, false);
            Ok(publish(status, ComparisonUnknownReason::IncomparableType))
        }
    }
}

fn compare_number_to_integer(expected: &serde_json::Number, actual: i64) -> Option<bool> {
    if let Some(present_expected) = expected.as_i64() {
        return Some(present_expected == actual);
    }
    if let Some(present_expected) = expected.as_u64() {
        return Some(u64::try_from(actual).ok() == Some(present_expected));
    }
    expected
        .as_f64()
        .map(|item_expected| decimal::float_matches_i64(item_expected, actual))
}

fn compare_number_to_float(expected: &serde_json::Number, actual: f64) -> Option<bool> {
    if !actual.is_finite() {
        return None;
    }
    if let Some(present_expected) = expected.as_i64() {
        return Some(decimal::float_matches_i64(actual, present_expected));
    }
    if let Some(present_expected) = expected.as_u64() {
        return Some(decimal::float_matches_u64(actual, present_expected));
    }
    decimal::equal_display(expected, &actual)
}

fn compare_array(
    expected: &[ConfiguredValue],
    actual: ListRef<'_>,
    depth: usize,
) -> Result<PropertyResult, RecordError> {
    let actual_count = actual.count()?;
    if actual_count > expected.len() {
        let status = decision::decide(true, true, true, false, false);
        return Ok(publish(status, ComparisonUnknownReason::IncomparableType));
    }
    let mut unknown =
        (actual_count < expected.len()).then_some(ComparisonUnknownReason::MissingInventoryFact);
    for (declared, observed) in expected.iter().zip(actual.try_iter()?) {
        let result = compare_configured(declared, &observed?, depth)?;
        match result {
            PropertyResult::Mismatch => return Ok(PropertyResult::Mismatch),
            PropertyResult::Unknown(reason) => unknown = Some(reason),
            PropertyResult::Match => {}
        }
    }
    Ok(unknown.map_or(PropertyResult::Match, PropertyResult::Unknown))
}

fn compare_object(
    expected: &std::collections::BTreeMap<String, ConfiguredValue>,
    actual: MapRef<'_>,
    depth: usize,
) -> Result<PropertyResult, RecordError> {
    let mut unknown = None;
    let mut extra_property = false;
    let mut incomparable_key = false;
    let mut declared = expected.iter().peekable();
    for entry in actual.try_iter()? {
        let (key, observed) = entry?;
        let KeyRef::Name(name_key) = key else {
            incomparable_key = true;
            continue;
        };
        if skip_declared_before(&mut declared, name_key) {
            unknown = Some(ComparisonUnknownReason::MissingInventoryFact);
        }
        let matched = match declared.peek() {
            Some((declared_key, declared_value)) if declared_key.as_str() == name_key => {
                let result = compare_configured(declared_value, &observed, depth)?;
                declared.next();
                Some(result)
            }
            _ => {
                extra_property = true;
                None
            }
        };
        match matched {
            Some(PropertyResult::Mismatch) => return Ok(PropertyResult::Mismatch),
            Some(PropertyResult::Unknown(reason)) => unknown = Some(reason),
            _ => {}
        }
    }
    if declared.next().is_some() {
        unknown = Some(ComparisonUnknownReason::MissingInventoryFact);
    }
    if incomparable_key {
        return Ok(PropertyResult::Unknown(
            ComparisonUnknownReason::IncomparableType,
        ));
    }
    if extra_property {
        let status = decision::decide(true, true, true, false, false);
        return Ok(publish(status, ComparisonUnknownReason::IncomparableType));
    }
    match unknown {
        Some(reason) => Ok(PropertyResult::Unknown(reason)),
        None => Ok(PropertyResult::Match),
    }
}

fn skip_declared_before<'a>(
    declared: &mut std::iter::Peekable<impl Iterator<Item = (&'a String, &'a ConfiguredValue)>>,
    name_key: &str,
) -> bool {
    let mut skipped = false;
    while let Some((declared_key, _)) = declared.peek() {
        if declared_key.as_str() >= name_key {
            break;
        }
        skipped = true;
        declared.next();
    }
    skipped
}

fn compare_configured(
    declared: &ConfiguredValue,
    observed: &ValueRef<'_>,
    depth: usize,
) -> Result<PropertyResult, RecordError> {
    match declared {
        ConfiguredValue::Absent => Ok(PropertyResult::Unknown(
            ComparisonUnknownReason::DeclaredPropertyAbsent,
        )),
        ConfiguredValue::ExplicitNull => compare_null(Some(*observed)),
        ConfiguredValue::Known(value) => compare_known(value, Some(*observed), depth),
        ConfiguredValue::Unknown(reason) => Ok(PropertyResult::Unknown(
            ComparisonUnknownReason::Declaration(reason.clone()),
        )),
    }
}

fn publish(
    status: decision::ComparisonStatus,
    unknown_reason: ComparisonUnknownReason,
) -> PropertyResult {
    match status {
        decision::ComparisonStatus::Match => PropertyResult::Match,
        decision::ComparisonStatus::Mismatch => PropertyResult::Mismatch,
        decision::ComparisonStatus::Unknown => PropertyResult::Unknown(unknown_reason),
    }
}

#[cfg(test)]
mod tests {
    use super::compare_values;
    use crate::iac::config_comparison::{ComparisonUnknownReason, PropertyResult};
    use crate::iac::declared_config::{ConfiguredValue, DeclaredPropertyValue, DeclaredValue};
    use inventory_core::record::{Float, Key, Record, RecordError, Value, ValueRef};
    use std::collections::BTreeMap;

    fn nested_values(depth: usize) -> (DeclaredValue, Value) {
        let mut declared = DeclaredValue::Boolean(true);
        let mut observed = Value::Bool(true);
        for _ in 0..depth {
            declared = DeclaredValue::Object(BTreeMap::from([(
                "nested".to_owned(),
                ConfiguredValue::Known(declared),
            )]));
            observed = Value::Map(BTreeMap::from([(Key::Name("nested".to_owned()), observed)]));
        }
        (declared, observed)
    }

    #[test]
    fn nested_comparison_accepts_depth_eight_and_rejects_depth_nine() -> Result<(), RecordError> {
        let (at_limit, observed_at_limit) = nested_values(8);
        let record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Name("value".to_owned()),
            observed_at_limit,
        )])))?;
        assert_eq!(
            compare_values(
                DeclaredPropertyValue::Known(&at_limit),
                record.root().get_name("value")?,
                0,
            )?,
            PropertyResult::Match,
        );

        let (over_limit, observed_over_limit) = nested_values(9);
        let converted_record = Record::encode(&Value::Map(BTreeMap::from([(
            Key::Name("value".to_owned()),
            observed_over_limit,
        )])))?;
        assert_eq!(
            compare_values(
                DeclaredPropertyValue::Known(&over_limit),
                converted_record.root().get_name("value")?,
                0,
            )?,
            PropertyResult::Unknown(ComparisonUnknownReason::UnsupportedValueShape),
        );
        Ok(())
    }

    #[test]
    fn numeric_comparison_preserves_integer_and_fractional_precision() -> Result<(), RecordError> {
        let large_integer =
            DeclaredValue::Number(serde_json::Number::from(9_007_199_254_740_993_u64));
        let observed_integer =
            DeclaredValue::Number(serde_json::Number::from(9_007_199_254_740_992_u64));
        assert_eq!(
            compare_values(
                DeclaredPropertyValue::Known(&large_integer),
                Some(ValueRef::Int(9_007_199_254_740_992)),
                0,
            )?,
            PropertyResult::Mismatch,
        );
        assert_eq!(
            compare_values(
                DeclaredPropertyValue::Known(&observed_integer),
                Some(ValueRef::Float(Float::new(9_007_199_254_740_992.0))),
                0,
            )?,
            PropertyResult::Match,
        );

        let exact_fraction = DeclaredValue::Number(
            serde_json::Number::from_f64(1.25).ok_or(RecordError::SizeLimit)?,
        );
        assert_eq!(
            compare_values(
                DeclaredPropertyValue::Known(&exact_fraction),
                Some(ValueRef::Float(Float::new(1.25))),
                0,
            )?,
            PropertyResult::Match,
        );
        assert_eq!(
            compare_values(
                DeclaredPropertyValue::Known(&exact_fraction),
                Some(ValueRef::Float(Float::new(1.2500000000000002))),
                0,
            )?,
            PropertyResult::Mismatch,
        );
        Ok(())
    }
}
