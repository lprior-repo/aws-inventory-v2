use std::collections::BTreeMap;

use inventory_core::record::{Key, Value};

use crate::SdkServiceError;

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

fn validate_operation_input_fields<'a>(
    input: &'a Value,
    allowed: impl Fn(u32) -> bool,
) -> Result<&'a BTreeMap<Key, Value>, SdkServiceError> {
    let Value::Map(fields) = input else {
        return Err(SdkServiceError::invalid_input(
            "operation input must be a record map",
        ));
    };
    if fields.keys().any(|key| match key {
        Key::Field(id) => !allowed(id.value()),
        Key::Name(_) => true,
    }) {
        return Err(SdkServiceError::invalid_input(
            "operation input contains an unknown field",
        ));
    }
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use inventory_core::record::FieldId;

    use super::*;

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
        assert!(operation_input_fields(&input, unsorted_known).is_ok());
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
        assert_eq!(
            operation_input_fields_sorted(&full, &allowed)?.len(),
            allowed.len()
        );

        let sparse = Value::Map(BTreeMap::from([
            (Key::Field(FieldId::new(4)?), Value::Null),
            (Key::Field(FieldId::new(68)?), Value::Null),
        ]));
        assert_eq!(operation_input_fields_sorted(&sparse, &allowed)?.len(), 2);
        assert!(operation_input_fields_sorted(&sparse, &[4, 12, 20]).is_err());

        let tiny = [41, 7, 12];
        let tiny_input = Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(7)?),
            Value::Null,
        )]));
        assert!(operation_input_fields_sorted(&tiny_input, &tiny).is_ok());
        Ok(())
    }
}
