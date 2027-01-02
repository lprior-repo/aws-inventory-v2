use super::*;
use crate::smithy::model::Shape;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn default_client_optional_and_mixin_payloads_are_retained() -> TestResult {
    let shape: Shape = serde_json::from_str(
        r#"{"type":"string","traits":{"smithy.api#default":"AQI=","smithy.api#clientOptional":{},"smithy.api#mixin":{"localTraits":["example#local"]}}}"#,
    )?;
    assert_eq!(
        shape.traits.get("smithy.api#default"),
        Some(&serde_json::json!("AQI="))
    );
    assert_eq!(
        shape.traits.get("smithy.api#clientOptional"),
        Some(&serde_json::json!({}))
    );
    validate_shape(&shape)?;
    Ok(())
}

#[test]
fn client_optional_rejects_malformed_values() -> TestResult {
    let shape: Shape =
        serde_json::from_str(r#"{"type":"string","traits":{"smithy.api#clientOptional":"true"}}"#)?;
    assert_eq!(
        validate_shape(&shape),
        Err("smithy.api#clientOptional".into())
    );
    Ok(())
}

#[test]
fn duplicate_trait_keys_are_rejected_with_the_key_name() -> TestResult {
    let error = serde_json::from_str::<Shape>(
        r#"{"type":"string","traits":{"smithy.api#sensitive":{},"smithy.api#sensitive":{}}}"#,
    )
    .err()
    .ok_or("duplicate trait keys were accepted")?;
    assert!(error.to_string().contains("smithy.api#sensitive"));
    Ok(())
}

#[test]
fn conflicting_duplicate_trait_payloads_are_rejected() -> TestResult {
    let error = serde_json::from_str::<Shape>(
        r#"{"type":"string","traits":{"smithy.api#mediaType":"text/plain","smithy.api#mediaType":"application/json"}}"#,
    )
    .err()
    .ok_or("conflicting duplicate trait keys were accepted")?;
    assert!(error.to_string().contains("smithy.api#mediaType"));
    Ok(())
}

#[test]
fn unique_trait_entries_are_all_retained() -> TestResult {
    let shape: Shape = serde_json::from_str(
        r#"{"type":"string","traits":{"smithy.api#sensitive":{},"smithy.api#mediaType":"text/plain"}}"#,
    )?;
    assert_eq!(shape.traits.len(), 2);
    validate_shape(&shape)?;
    Ok(())
}
