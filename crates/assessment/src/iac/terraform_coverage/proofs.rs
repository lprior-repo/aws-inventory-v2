use super::{CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source};
use crate::iac::terraform_state::{TfCapturedState, TfResourceLookup, TfStateError};

#[kani::proof]
fn public_coverage_publishes_typed_output_only_after_state_parse_succeeds() {
    let accepted = br#"{"version":4,"serial":42,"lineage":"kani-lineage","outputs":{"optional":{"value":{},"type":["object",{"name":"string"},["name"]]}},"resources":[{"mode":"managed","type":"aws_s3_bucket","name":"z","provider":"hashicorp/aws","instances":[{"id":"bucket-z"}]},{"mode":"managed","type":"aws_s3_bucket","name":"a","provider":"hashicorp/aws","instances":[{"id":"bucket-a"}]}]}"#;
    let coverage = classify_state_source(StateFileEvidence::Readable(accepted));
    let exact = match coverage {
        TerraformCoverage::Complete(state) => {
            state.state().serial == 42
                && state.state().lineage == "kani-lineage"
                && matches!(state.state().resources.as_ref(), [z, a]
                    if z.address == "aws_s3_bucket.z" && a.address == "aws_s3_bucket.a")
                && matches!(state.lookup_resource("aws_s3_bucket.z"),
                    TfResourceLookup::Managed(item) if item.id.as_deref() == Some("bucket-z"))
                && matches!(state.lookup_resource("aws_s3_bucket.a"),
                    TfResourceLookup::Managed(item) if item.id.as_deref() == Some("bucket-a"))
        }
        _ => false,
    };
    assert!(exact);
    kani::cover!(exact, "typed output acceptance preserves the ordered capture");
}

#[kani::proof]
fn public_coverage_rejects_invalid_typed_output_without_stale_success() {
    let accepted = br#"{"version":4,"serial":42,"lineage":"kani-lineage","outputs":{"coerced":{"value":true,"type":"string"}},"resources":[]}"#;
    let accepted_coverage = classify_state_source(StateFileEvidence::Readable(accepted));
    assert!(matches!(&accepted_coverage, TerraformCoverage::Complete(state)
        if state.state().serial == 42
            && state.state().lineage == "kani-lineage"
            && state.state().resources.is_empty()));

    let invalid_output = br#"{"version":4,"serial":43,"lineage":"kani-lineage","outputs":{"coerced":{"value":{},"type":"string"}},"resources":[]}"#;
    assert_eq!(
        TfCapturedState::parse(invalid_output),
        Err(TfStateError::MalformedState)
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(invalid_output)),
        TerraformCoverage::Failed(CoverageFailure::InvalidState(
            TfStateError::MalformedState
        ))
    );
    assert_eq!(
        classify_state_source(StateFileEvidence::Readable(accepted)),
        accepted_coverage
    );
}

#[kani::proof]
fn public_coverage_requires_lineage_and_serial_from_the_parsed_artifact() {
    let missing_lineage = br#"{"version":4,"serial":1,"resources":[]}"#;
    let missing_serial = br#"{"version":4,"lineage":"kani-lineage","resources":[]}"#;

    for bytes in [missing_lineage.as_slice(), missing_serial.as_slice()] {
        assert_eq!(
            TfCapturedState::parse(bytes),
            Err(TfStateError::MalformedState)
        );
        assert_eq!(
            classify_state_source(StateFileEvidence::Readable(bytes)),
            TerraformCoverage::Failed(CoverageFailure::InvalidState(
                TfStateError::MalformedState
            ))
        );
    }
}
