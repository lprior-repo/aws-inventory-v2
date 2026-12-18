use super::super::{CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source};
use super::{
    MAX_STATE_DEPTH, MAX_STATE_INSTANCES, MAX_STATE_JSON_VALUES, PreflightError, Value, inspect,
};
use crate::iac::terraform_state::TfCapturedState;
use std::borrow::Cow;

#[test]
fn public_parsers_preserve_escaped_fields_and_validate_unknown_fields() {
    let bytes = br#"{"\u0076ersion":4,"serial":18446744073709551615,"lineage":"caf\u00e9-\uD83D\uDE00","resources":[],"extra":{"n":-1.20e+99999}}"#;
    assert!(matches!(
        TfCapturedState::parse(bytes),
        Ok(capture) if capture.state().version() == 4
            && capture.state().serial() == u64::MAX
            && capture.state().lineage().as_str() == "café-😀"
            && capture.state().resources().is_empty()
    ));
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(bytes)),
        TerraformCoverage::Complete(capture) if capture.state().version() == 4
            && capture.state().serial() == u64::MAX
            && capture.state().lineage().as_str() == "café-😀"
            && capture.state().resources().is_empty()
    ));
    let duplicate =
        br#"{"version":4,"serial":1,"lineage":"L","resources":[],"extra":{"a":0,"\u0061":1}}"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(duplicate)),
        TerraformCoverage::Failed(CoverageFailure::AmbiguousState),
    );
    assert!(TfCapturedState::parse(duplicate).is_err());

    let malformed =
        br#"{"version":4,"serial":1,"lineage":"L","resources":[],"extra":["\uD800"]}"#;
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(malformed)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(
            crate::iac::terraform_state::TfStateError::MalformedState,
        )),
    );
    assert!(TfCapturedState::parse(malformed).is_err());
}

#[test]
fn unescaped_strings_and_raw_numbers_borrow_from_the_input() {
    assert!(matches!(
        inspect("\"café\"".as_bytes()),
        Ok(Value::String(Cow::Borrowed("café")))
    ));
    assert!(matches!(
        inspect(b"-1.20e+99999"),
        Ok(Value::Number(Cow::Borrowed("-1.20e+99999")))
    ));
    assert!(matches!(
        inspect(br#""a\"\\\/\b\f\n\r\t\u0000z""#),
        Ok(Value::String(Cow::Owned(text))) if text == "a\"\\/\u{8}\u{c}\n\r\t\0z"
    ));
}

#[test]
fn invalid_framing_numbers_and_strings_do_not_produce_a_value() {
    let cases: &[&[u8]] = &[
        b"null null",
        b"[0,]",
        b"[false true]",
        b"[}",
        br#"{"a" 0}"#,
        br#"{"a":0,}"#,
        b"\x0bnull",
        b"01",
        b"-01",
        b"+1",
        b"-.1",
        b"1.",
        b"1e+",
        b"1e--2",
        b"\"\xff\"",
        b"\"\\n\xc3\"",
        b"\"\x1f\"",
        br#""\q""#,
        br#""\u+123""#,
        br#""\uDC00""#,
        br#""\uD800""#,
        br#""\uD800\u0041""#,
    ];
    for &bytes in cases {
        assert!(matches!(inspect(bytes), Err(PreflightError::Malformed)));
    }
}

#[test]
fn value_budget_is_applied_before_decoding_an_extra_key_or_value() {
    let padding = "null,".repeat(MAX_STATE_JSON_VALUES.saturating_sub(3));
    let full_array = format!("[{padding}null,null]");
    assert!(matches!(
        inspect(full_array.as_bytes()),
        Ok(Value::Array(items)) if items.len() == MAX_STATE_JSON_VALUES.saturating_sub(1)
    ));
    let overflow_value = format!(r#"[{padding}null,null,"\q"]"#);
    assert!(matches!(
        inspect(overflow_value.as_bytes()),
        Err(PreflightError::ComplexityLimit)
    ));
    let overflow_key = format!(r#"{{"extra":[{padding}null],"\q":0}}"#);
    assert!(matches!(
        inspect(overflow_key.as_bytes()),
        Err(PreflightError::ComplexityLimit)
    ));
}

#[test]
fn instance_budget_applies_to_decoded_role_keys_before_decoding_an_extra_instance() {
    let padding = "null,".repeat(MAX_STATE_INSTANCES.saturating_sub(1));
    let full = format!(r#"{{"\u0072esources":[{{"\u0069nstances":[{padding}null]}}]}}"#);
    assert!(inspect(full.as_bytes()).is_ok());
    let overflow = format!(
        r#"{{"\u0072esources":[{{"\u0069nstances":[{padding}null]}},{{"instances":["\q"]}}]}}"#
    );
    assert!(matches!(
        inspect(overflow.as_bytes()),
        Err(PreflightError::InstanceLimit)
    ));
    let unrelated = format!(r#"{{"other":[{{"instances":[{padding}null,"\u0061"]}}]}}"#);
    assert!(inspect(unrelated.as_bytes()).is_ok());
}

#[test]
fn depth_limit_rejects_one_more_container_without_rejecting_the_exact_limit() {
    let open = "[".repeat(MAX_STATE_DEPTH);
    let close = "]".repeat(MAX_STATE_DEPTH);
    let exact = format!("{open}{close}");
    assert!(inspect(exact.as_bytes()).is_ok());
    let overflow = format!("[{open}{close}]");
    assert!(matches!(
        inspect(overflow.as_bytes()),
        Err(PreflightError::DepthLimit)
    ));
}
