use super::terraform_state::{TfCapturedState, TfStateError};
use decision::{PreflightRejection, admit_source, coverage_from_parser_result, reject_preflight};

pub use action::read_state_source;
pub use decision::{
    MAX_STATE_BYTES, MAX_STATE_DEPTH, MAX_STATE_INSTANCES, MAX_STATE_JSON_VALUES,
    StateFileEvidence, UnobservedReason,
};

mod action;
mod decision;
pub(super) mod preflight;
#[cfg(kani)]
mod proofs;

pub type CoverageFailure = decision::CoverageFailure<TfStateError>;
pub type TerraformCoverage = decision::TerraformCoverage<TfCapturedState, TfStateError>;

#[must_use]
pub fn classify_state_source(evidence: StateFileEvidence<'_>) -> TerraformCoverage {
    let bytes = match admit_source(evidence) {
        Ok(bytes) => bytes,
        Err(coverage) => return coverage,
    };
    match preflight::inspect(bytes) {
        Ok(root) => {
            let parsed = TfCapturedState::parse_after_preflight(root);
            coverage_from_parser_result(parsed)
        }
        Err(error) => reject_preflight(map_preflight_rejection(error)),
    }
}

fn map_preflight_rejection(error: preflight::PreflightError) -> PreflightRejection<TfStateError> {
    use preflight::PreflightError;

    match error {
        PreflightError::Malformed => PreflightRejection::Malformed(TfStateError::MalformedState),
        PreflightError::Ambiguous => PreflightRejection::Ambiguous,
        PreflightError::InstanceLimit => PreflightRejection::ExpansionLimit,
        PreflightError::ComplexityLimit => PreflightRejection::ComplexityLimit,
        PreflightError::DepthLimit => PreflightRejection::DepthLimit,
    }
}

#[cfg(kani)]
mod sparse_verification {
    use super::{CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source};
    use crate::iac::terraform_state::{
        TfCapturedState, TfInstanceKey, TfMode, TfResourceLookup, TfStateError,
    };

    macro_rules! sparse_state {
        ($value:literal, $fields:literal) => {
            concat!(
                r#"{"version":4,"serial":0,"lineage":"L","outputs":{"o":{"value":"#,
                $value,
                r#","type":["object",{"x":"string"}]}},"resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"#,
                $fields,
                "}]}]}"
            )
            .as_bytes()
        };
    }

    fn capture_is_exact(capture: &TfCapturedState, id: Option<&str>) -> bool {
        let state = capture.state();
        state.version == 4
            && state.serial == 0
            && state.lineage == "L"
            && matches!(state.resources.as_ref(), [resource]
                if resource.address == "aws_bucket.b[0]"
                    && resource.provider == "hashicorp/aws"
                    && resource.resource_type == "aws_bucket"
                    && resource.mode == TfMode::Managed
                    && resource.instance_key == Some(TfInstanceKey::Index(0))
                    && resource.id.as_deref() == id
                    && resource.deposed.is_none()
                    && capture.lookup_resource("aws_bucket.b[0]") == TfResourceLookup::Managed(resource))
    }

    fn public_capture_is_exact(bytes: &[u8], id: Option<&str>) -> bool {
        assert!(bytes.len() <= 288);
        let outcome = classify_state_source(StateFileEvidence::Readable(bytes));
        matches!(&outcome, TerraformCoverage::Complete(capture) if capture_is_exact(capture, id))
    }

    #[kani::proof]
    #[kani::unwind(384)]
    fn public_sparse_coverage_distinguishes_missing_null_and_invalid_object_fields() {
        let case: u8 = kani::any();
        let bytes = match case {
            0 => sparse_state!("{}", r#""id":"bucket""#),
            1 => sparse_state!(r#"{"x":null}"#, r#""id":"bucket""#),
            2 => sparse_state!(r#"{"x":"v"}"#, r#""id":"bucket""#),
            3 => sparse_state!(r#"{"x":{}}"#, r#""id":"bucket""#),
            _ => sparse_state!(r#"{"y":"v"}"#, r#""id":"bucket""#),
        };
        assert!(bytes.len() <= 288);
        let outcome = classify_state_source(StateFileEvidence::Readable(bytes));
        let exact = matches!(&outcome, TerraformCoverage::Complete(capture)
            if capture_is_exact(capture, Some("bucket")));
        let malformed = outcome
            == TerraformCoverage::Failed(CoverageFailure::InvalidState(
                TfStateError::MalformedState,
            ));
        if case <= 2 {
            assert!(exact);
        } else {
            assert!(malformed);
        }
        kani::cover!(
            case == 0 && exact,
            "omitted field retains the exact capture"
        );
        kani::cover!(
            case == 1 && exact,
            "explicit typed null retains the exact capture"
        );
        kani::cover!(
            case == 2 && exact,
            "present string retains the exact capture"
        );
        kani::cover!(
            case == 3 && malformed,
            "known field with wrong value type fails"
        );
        kani::cover!(case > 3 && malformed, "unknown field fails");
    }

    #[kani::proof]
    #[kani::unwind(384)]
    fn public_sparse_coverage_validates_explicit_ids_before_redaction() {
        let case: u8 = kani::any();
        let redacted = sparse_state!("{}", r#""id":"bucket","sensitive_attributes":[[]]"#);
        let (bytes, expected_error) = match case {
            0 => (redacted, None),
            1 => (
                sparse_state!("{}", r#""id":"","sensitive_attributes":[[]]"#),
                Some(TfStateError::InvalidIdentity),
            ),
            2 => (
                sparse_state!("{}", r#""id":42,"sensitive_attributes":[[]]"#),
                Some(TfStateError::MalformedState),
            ),
            _ => (sparse_state!("{}", r#""attributes":{"id":42}"#), None),
        };
        if let Some(error) = expected_error {
            assert!(public_capture_is_exact(
                sparse_state!("{}", r#""id":"public""#),
                Some("public"),
            ));
            assert!(bytes.len() <= 288);
            assert_eq!(
                classify_state_source(StateFileEvidence::Readable(bytes)),
                TerraformCoverage::Failed(CoverageFailure::InvalidState(error)),
            );
            let recovered = public_capture_is_exact(redacted, None);
            assert!(recovered);
            kani::cover!(
                case == 1 && recovered,
                "recovery after rejecting empty explicit ID"
            );
            kani::cover!(
                case == 2 && recovered,
                "recovery after rejecting numeric explicit ID"
            );
        } else {
            let exact = public_capture_is_exact(bytes, None);
            assert!(exact);
            kani::cover!(case == 0 && exact, "valid sensitive ID is redacted");
            kani::cover!(
                case > 2 && exact,
                "provider-defined numeric attribute is not an ID"
            );
        }
    }

    macro_rules! sensitive_numeric_state {
        (typed, $number:literal) => {
            sensitive_numeric_state!(r#"{"type":"number","value":"#, $number, "}")
        };
        (quoted, $number:literal) => {
            sensitive_numeric_state!(r#"{"type":"number","value":""#, $number, "\"}")
        };
        (form $form:expr, $number:literal) => {
            match $form {
                0 => sensitive_numeric_state!($number),
                1 => sensitive_numeric_state!(typed, $number),
                _ => sensitive_numeric_state!(quoted, $number),
            }
        };
        ($($value:literal),+) => {
            concat!(
                r#"{"version":4,"serial":0,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"id":"bucket","sensitive_attributes":[[{"type":"index","value":"#,
                $($value,)+
                "}]]}]}]}"
            )
            .as_bytes()
        };
    }

    fn sensitive_numeric_coverage_is_exact(bytes: &[u8], overflow: bool) -> bool {
        if !overflow {
            return public_capture_is_exact(bytes, Some("bucket"));
        }
        assert!(bytes.len() <= 288);
        classify_state_source(StateFileEvidence::Readable(bytes))
            == TerraformCoverage::Failed(CoverageFailure::InvalidState(
                TfStateError::MalformedState,
            ))
    }

    #[kani::proof]
    #[kani::unwind(384)]
    fn public_coverage_checks_bare_and_typed_sensitive_numeric_indices() {
        let typed: bool = kani::any();
        let overflow: bool = kani::any();
        let bytes = match (typed, overflow) {
            (false, false) => sensitive_numeric_state!("1e646456992"),
            (false, true) => sensitive_numeric_state!("1e646456993"),
            (true, false) => sensitive_numeric_state!(typed, "1e646456992"),
            (true, true) => sensitive_numeric_state!(typed, "1e646456993"),
        };
        let exact = sensitive_numeric_coverage_is_exact(bytes, overflow);
        assert!(exact);
        kani::cover!(
            !typed && !overflow && exact,
            "bare number preserves the exact capture"
        );
        kani::cover!(
            !typed && overflow && exact,
            "bare numeric overflow fails as malformed"
        );
        kani::cover!(
            typed && !overflow && exact,
            "typed number preserves the exact capture"
        );
        kani::cover!(
            typed && overflow && exact,
            "typed numeric overflow fails as malformed"
        );
    }

    #[kani::proof]
    #[kani::unwind(384)]
    fn public_coverage_checks_cty_significand_boundary_and_zero_in_all_number_forms() {
        let form: u8 = kani::any();
        let case: u8 = kani::any();
        let bytes = match case {
            0 => sensitive_numeric_state!(form form, "8e646456992"),
            1 => sensitive_numeric_state!(form form, "9e646456992"),
            _ => sensitive_numeric_state!(form form, "0e1000000000"),
        };
        let exact = sensitive_numeric_coverage_is_exact(bytes, case == 1);
        assert!(exact);
        kani::cover!(form == 0 && case == 0 && exact, "bare boundary accepted");
        kani::cover!(form == 0 && case == 1 && exact, "bare overflow rejected");
        kani::cover!(form == 0 && case > 1 && exact, "bare zero accepted");
        kani::cover!(form == 1 && case == 0 && exact, "typed boundary accepted");
        kani::cover!(form == 1 && case == 1 && exact, "typed overflow rejected");
        kani::cover!(form == 1 && case > 1 && exact, "typed zero accepted");
        kani::cover!(form > 1 && case == 0 && exact, "quoted boundary accepted");
        kani::cover!(form > 1 && case == 1 && exact, "quoted overflow rejected");
        kani::cover!(form > 1 && case > 1 && exact, "quoted zero accepted");
    }
}
