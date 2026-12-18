use inventory_assessment::iac::cloudformation_coverage::{
    CoverageState, PaginationOutcome, StackListEvidence, classify_stack_coverage,
};
use inventory_assessment::iac::cloudformation_stack::{StackParseError, StackRecord, parse_stack};
use inventory_core::inventory::Region;
use serde_json::json;
use std::error::Error;

fn stack(region: &Region, status: &str) -> Result<StackRecord, StackParseError> {
    let value = json!({
        "StackId": "arn:aws:cloudformation:us-east-1:111122223333:stack/payments-api/id",
        "StackStatus": status,
    });
    parse_stack(&value, region.clone())
}

fn assert_state(region: &Region, evidence: StackListEvidence<'_>, expected: CoverageState) {
    assert_eq!(classify_stack_coverage(region, evidence).state(), expected);
}

#[test]
fn public_coverage_consumer_matches_capture_outcomes_and_duplicate_observations()
-> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let complete_records = [
        stack(&region, "CREATE_COMPLETE")?,
        stack(&region, "UPDATE_COMPLETE")?,
    ];
    assert_state(
        &region,
        StackListEvidence::Succeeded {
            pagination: PaginationOutcome::Exhausted,
            pages: 2,
            stacks: &complete_records,
        },
        CoverageState::Complete,
    );
    assert_state(&region, StackListEvidence::Failed, CoverageState::Failed);
    assert_state(
        &region,
        StackListEvidence::NotRequested,
        CoverageState::Unobserved,
    );
    assert_state(
        &region,
        StackListEvidence::Succeeded {
            pagination: PaginationOutcome::Exhausted,
            pages: 0,
            stacks: &[],
        },
        CoverageState::Failed,
    );
    let truncated_records = [stack(&region, "CREATE_COMPLETE")?];
    assert_state(
        &region,
        StackListEvidence::Succeeded {
            pagination: PaginationOutcome::Truncated,
            pages: 1,
            stacks: &truncated_records,
        },
        CoverageState::Failed,
    );

    let duplicate_records = [
        stack(&region, "CREATE_COMPLETE")?,
        stack(&region, "CREATE_COMPLETE")?,
    ];
    assert_state(
        &region,
        StackListEvidence::Succeeded {
            pagination: PaginationOutcome::Exhausted,
            pages: 2,
            stacks: &duplicate_records,
        },
        CoverageState::Complete,
    );
    assert_eq!(duplicate_records.len(), 2);
    let first = duplicate_records.first().ok_or("missing first duplicate")?;
    let second = duplicate_records.get(1).ok_or("missing second duplicate")?;
    assert_eq!(first, second);
    Ok(())
}
