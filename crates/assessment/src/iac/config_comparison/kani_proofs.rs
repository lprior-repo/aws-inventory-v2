use super::{ComparisonUnknownReason, PropertyResult, value::compare_values};
use crate::iac::declared_config::{DeclaredPropertyValue, DeclaredValue};
use inventory_core::record::ValueRef;

#[kani::proof]
#[kani::unwind(8)]
fn known_sensitive_known_comparison_replay_has_no_stale_output() {
    let known = DeclaredValue::Boolean(true);
    let accepted = compare_values(
        DeclaredPropertyValue::Known(&known),
        Some(ValueRef::Bool(true)),
        0,
    );
    assert_eq!(accepted, Ok(PropertyResult::Match));
    kani::cover!(
        matches!(accepted, Ok(PropertyResult::Match)),
        "known equal declaration is reachable"
    );

    let secret = "aii14-sensitive-marker";
    let sensitive = DeclaredValue::Sensitive;
    let adverse = compare_values(
        DeclaredPropertyValue::Known(&sensitive),
        Some(ValueRef::Text(secret)),
        0,
    );
    assert_eq!(
        adverse,
        Ok(PropertyResult::Unknown(
            ComparisonUnknownReason::SensitiveValue
        )),
    );
    kani::cover!(
        matches!(
            adverse,
            Ok(PropertyResult::Unknown(
                ComparisonUnknownReason::SensitiveValue
            ))
        ),
        "sensitive input is withheld by production comparator",
    );

    let recovered = compare_values(
        DeclaredPropertyValue::Known(&known),
        Some(ValueRef::Bool(true)),
        0,
    );
    assert_eq!(recovered, Ok(PropertyResult::Match));
    kani::cover!(
        matches!(recovered, Ok(PropertyResult::Match)),
        "known comparison recovers after sensitive input"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn missing_fact_after_match_is_unknown_and_recovery_is_independent() {
    let known = DeclaredValue::Boolean(true);
    let accepted = compare_values(
        DeclaredPropertyValue::Known(&known),
        Some(ValueRef::Bool(true)),
        0,
    );
    assert_eq!(accepted, Ok(PropertyResult::Match));

    let missing = compare_values(DeclaredPropertyValue::Known(&known), None, 0);
    assert_eq!(
        missing,
        Ok(PropertyResult::Unknown(
            ComparisonUnknownReason::MissingInventoryFact
        )),
    );
    kani::cover!(
        matches!(
            missing,
            Ok(PropertyResult::Unknown(
                ComparisonUnknownReason::MissingInventoryFact
            ))
        ),
        "absent inventory fact returns Unknown immediately after a valid input",
    );

    let recovered = compare_values(
        DeclaredPropertyValue::Known(&known),
        Some(ValueRef::Bool(true)),
        0,
    );
    assert_eq!(recovered, Ok(PropertyResult::Match));
}
