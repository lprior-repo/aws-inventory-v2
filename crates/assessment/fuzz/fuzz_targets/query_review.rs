#![no_main]
#![forbid(unsafe_code)]

use inventory_assessment::query::q11::{ProviderFact, ProviderField, MAX_PROVIDER_FACT_BYTES, MAX_PROVIDER_FIELDS, MAX_PROVIDER_VALUE_BYTES};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    if input.len() <= MAX_PROVIDER_FACT_BYTES {
        if let Ok(fact) = ProviderFact::decode(input) {
            assert_eq!(fact.identifier().len(), 64);
            assert!(fact.identifier().bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)));
            assert!(fact.fields().len() <= MAX_PROVIDER_FIELDS);
            assert!(fact.fields().iter().enumerate().all(|(index, (field, value))| {
                let field_limit = match field {
                    ProviderField::Region | ProviderField::Status => 64,
                    ProviderField::InstanceType | ProviderField::Engine => MAX_PROVIDER_VALUE_BYTES,
                };
                value.len() <= field_limit
                    && !value.chars().any(char::is_control)
                    && !fact.fields().get(..index).is_some_and(|prior| {
                        prior.iter().any(|(prior_field, _)| prior_field == field)
                    })
            }));
        }
    }
});
