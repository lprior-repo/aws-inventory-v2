use std::collections::BTreeMap;

use inventory_core::record::{Key, Value};

use crate::SdkServiceError;

/// Consume the private input of one invocation with a single String setter.
/// Retries and pagination provide fresh inputs to each invocation.
pub fn operation_text_input(
    input: Value,
    field_id: u32,
    shape: &str,
) -> Result<Option<String>, SdkServiceError> {
    let Value::Map(mut fields) = input else {
        return Err(SdkServiceError::invalid_input(
            "operation input must be a record map",
        ));
    };
    validate_keys(&fields, |id| id == field_id)?;
    // Keep the same validation order as the generated fields.get(...) path.
    inventory_core::record::FieldId::new(field_id).map_err(SdkServiceError::from_record_error)?;
    match fields.values_mut().next() {
        Some(Value::Text(text)) => Ok(Some(std::mem::take(text))),
        Some(_) => Err(SdkServiceError::invalid_input(shape)),
        None => Ok(None),
    }
}

/// Validate generated operations' outer input map before any field conversion.
pub fn operation_input_fields<'a>(
    input: &'a Value,
    allowed_field_ids: &[u32],
) -> Result<&'a BTreeMap<Key, Value>, SdkServiceError> {
    validate_operation_input_fields(input, |id| allowed_field_ids.contains(&id))
}

/// Validate an operation input against generated, sorted field IDs.
///
/// Generated operations can use binary search for wider inputs while retaining a
/// cheaper linear scan for the small field sets that make up most operations.
pub fn operation_input_fields_sorted<'a>(
    input: &'a Value,
    sorted_allowed_field_ids: &[u32],
) -> Result<&'a BTreeMap<Key, Value>, SdkServiceError> {
    validate_operation_input_fields(input, |id| {
        if sorted_allowed_field_ids.len() < 8 {
            sorted_allowed_field_ids.contains(&id)
        } else {
            sorted_allowed_field_ids.binary_search(&id).is_ok()
        }
    })
}

fn validate_operation_input_fields(
    input: &Value,
    allowed: impl Fn(u32) -> bool,
) -> Result<&BTreeMap<Key, Value>, SdkServiceError> {
    let Value::Map(fields) = input else {
        return Err(SdkServiceError::invalid_input(
            "operation input must be a record map",
        ));
    };
    validate_keys(fields, allowed)?;
    Ok(fields)
}

fn validate_keys(
    fields: &BTreeMap<Key, Value>,
    allowed: impl Fn(u32) -> bool,
) -> Result<(), SdkServiceError> {
    if fields.keys().any(|key| match key {
        Key::Field(id) => !allowed(id.value()),
        Key::Name(_) => true,
    }) {
        return Err(SdkServiceError::invalid_input(
            "operation input contains an unknown field",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use inventory_core::record::FieldId;

    use super::*;

    #[test]
    fn single_text_moves_the_string_after_validating_all_keys()
    -> Result<(), Box<dyn std::error::Error>> {
        let key = Key::Field(FieldId::new(41)?);
        let original = "page-2".to_owned();
        let pointer = original.as_ptr();
        let input = Value::Map(BTreeMap::from([(key.clone(), Value::Text(original))]));
        let text = operation_text_input(input, 41, "Token")?.ok_or("token missing")?;
        crate::check_eq(text.as_ptr(), pointer)?;
        crate::check_eq(text.as_str(), "page-2")?;
        crate::check_eq(
            operation_text_input(Value::Map(BTreeMap::new()), 41, "Token")?,
            None,
        )?;
        crate::check_eq(
            operation_text_input(Value::Map(BTreeMap::new()), 0, "Token"),
            Err(SdkServiceError::from_record_error(
                inventory_core::record::RecordError::FieldIdZero { offset: 0 },
            )),
        )?;
        for invalid in [
            Value::Null,
            Value::Map(BTreeMap::from([
                (key.clone(), Value::Null),
                (Key::Name("Token".into()), Value::Null),
            ])),
            Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(42)?),
                Value::Null,
            )])),
        ] {
            crate::check_eq(
                operation_input_fields(&invalid, &[41]).err(),
                operation_text_input(invalid, 41, "Token").err(),
            )?;
        }
        crate::check_eq(
            operation_text_input(
                Value::Map(BTreeMap::from([(key, Value::Null)])),
                41,
                "Token",
            ),
            Err(SdkServiceError::invalid_input("Token")),
        )?;
        Ok(())
    }

    #[test]
    fn validates_keys_without_converting_or_cloning_values()
    -> Result<(), Box<dyn std::error::Error>> {
        let fields = BTreeMap::from([(Key::Field(FieldId::new(41)?), Value::Null)]);
        let input = Value::Map(fields);
        let Value::Map(original) = &input else {
            return Err("fixture must be a map".into());
        };
        crate::check_eq(
            std::ptr::eq(operation_input_fields(&input, &[41])?, original),
            true,
        )?;
        crate::check_eq(
            operation_input_fields(&Value::Map(BTreeMap::new()), &[])?.is_empty(),
            true,
        )?;

        let named = Value::Map(BTreeMap::from([(Key::Name("41".into()), Value::Null)]));
        let known: &[u32] = &[41];
        let other: &[u32] = &[42];
        let unsorted_known: &[u32] = &[99, 41, 7];
        crate::check_eq(
            std::ptr::eq(operation_input_fields(&input, unsorted_known)?, original),
            true,
        )?;
        for (input, allowed, message) in [
            (&Value::Null, known, "operation input must be a record map"),
            (&input, other, "operation input contains an unknown field"),
            (&input, &[], "operation input contains an unknown field"),
            (&named, known, "operation input contains an unknown field"),
        ] {
            let error = operation_input_fields(input, allowed)
                .err()
                .ok_or("expected rejection")?;
            crate::check_eq(error, SdkServiceError::invalid_input(message))?;
        }
        Ok(())
    }

    #[test]
    fn sorted_validation_handles_sparse_and_wide_field_sets()
    -> Result<(), Box<dyn std::error::Error>> {
        let allowed = [4, 12, 20, 28, 36, 44, 52, 60, 68];
        let full = Value::Map(
            allowed
                .iter()
                .map(|id| Ok((Key::Field(FieldId::new(*id)?), Value::Null)))
                .collect::<Result<BTreeMap<_, _>, inventory_core::record::RecordError>>()?,
        );
        crate::check_eq(
            operation_input_fields_sorted(&full, &allowed)?.len(),
            allowed.len(),
        )?;

        let sparse = Value::Map(BTreeMap::from([
            (Key::Field(FieldId::new(4)?), Value::Null),
            (Key::Field(FieldId::new(68)?), Value::Null),
        ]));
        crate::check_eq(operation_input_fields_sorted(&sparse, &allowed)?.len(), 2)?;
        crate::check_eq(
            operation_input_fields_sorted(&sparse, &[4, 12, 20]).err(),
            Some(SdkServiceError::invalid_input(
                "operation input contains an unknown field",
            )),
        )?;

        let tiny = [41, 7, 12];
        let tiny_input = Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(7)?),
            Value::Null,
        )]));
        crate::check_eq(operation_input_fields_sorted(&tiny_input, &tiny)?.len(), 1)?;
        Ok(())
    }
}
