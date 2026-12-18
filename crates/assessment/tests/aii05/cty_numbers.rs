use super::*;

fn numeric_output_state(token: &str) -> Vec<u8> {
    json!({
        "version": 4,
        "serial": 83,
        "lineage": "lineage-cty-boundaries",
        "outputs": {"number": {"value": token, "type": "number"}},
        "resources": []
    })
    .to_string()
    .into_bytes()
}

fn assert_number_accepted(token: &str) {
    let bytes = numeric_output_state(token);
    let parsed = parse_tf_state(&bytes).expect("valid CTY number parses");
    assert_state_header(&parsed, 4, 83, "lineage-cty-boundaries");
    assert!(parsed.resources().is_empty());
    assert!(matches!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        TerraformCoverage::Complete(captured)
            if captured.state() == &parsed
    ));
}

fn assert_number_rejected_after_success(token: &str) {
    let accepted_bytes = numeric_output_state("1p0");
    let accepted = classify_state_source(StateFileEvidence::Readable(&accepted_bytes));
    assert!(matches!(&accepted, TerraformCoverage::Complete(_)));
    let bytes = numeric_output_state(token);
    assert_eq!(
        parse_tf_state(&bytes),
        Err(TfStateError::MalformedState),
        "out-of-range CTY number {token:?} must be rejected"
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&bytes)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
    );
    let recovered = numeric_output_state("1p0");
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(&recovered)),
        accepted
    );
}

#[test]
fn cty_binary_exponent_upper_boundary_distinguishes_representable_values() {
    for token in [
        "1.9p2147483646",
        "0.499999999999999999999p2147483648",
        "0p9223372036854775807",
    ] {
        assert_number_accepted(token);
    }
    for token in [
        "2.1p2147483646",
        "15p2147483644",
        "0.5p2147483648",
        "1p9223372036854775807",
    ] {
        assert_number_rejected_after_success(token);
    }
}

#[test]
fn cty_binary_exponent_lower_boundary_distinguishes_representable_values() {
    for token in [
        "2.1p-2147483649",
        "1.9p-2147483649",
        "1p-2147483649",
        "2.1p-2147483650",
    ] {
        assert_number_accepted(token);
    }
    for token in [
        "1.9p-2147483650",
        "0.999999999999999999999p-2147483649",
        "1p-9223372036854775808",
    ] {
        assert_number_rejected_after_success(token);
    }
}

#[test]
fn long_decimal_mantissa_preserves_the_last_digit_at_the_binary_limit() {
    let exact = "1606938044258990275541962092341162602522202993782792835301376";
    let below = "1606938044258990275541962092341162602522202993782792835301375";
    assert_number_accepted(&format!("{below}p2147483447"));
    assert_number_rejected_after_success(&format!("{exact}p2147483447"));
    assert_number_accepted(&format!("{exact}p-2147483849"));
    assert_number_rejected_after_success(&format!("{below}p-2147483849"));
}

#[test]
fn cty_signed_exponent_grammar_accepts_signs_and_rejects_incomplete_or_repeated_signs() {
    for token in [
        "1e+0", "1e-0", "1E+0", "1p+0", "1p-0", "1P-0", "-1e+2", "+1p-2",
    ] {
        assert_number_accepted(token);
    }
    for token in ["1e", "1p", "1e+", "1e-", "1e++1", "1e+-1", "1p--1", "1p-+1"] {
        assert_number_rejected_after_success(token);
    }
}
