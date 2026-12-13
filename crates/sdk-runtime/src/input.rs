use std::collections::BTreeMap;

use inventory_core::record::{Key, Value};

use crate::SdkServiceError;

/// Validate generated operations' outer input map before any field conversion.
pub fn operation_input_fields<'a>(
    input: &'a Value,
    allowed_field_ids: &[u32],
) -> Result<&'a BTreeMap<Key, Value>, SdkServiceError> {
    let Value::Map(fields) = input else {
        return Err(SdkServiceError::invalid_input(
            "operation input must be a record map",
        ));
    };
    if fields.keys().any(|key| match key {
        Key::Field(id) => !allowed_field_ids.contains(&id.value()),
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
}
