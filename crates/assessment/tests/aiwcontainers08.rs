#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::waste::wcontainers08::{
    AssessmentError, Classification, ExclusionReason, NoFindingReason, NotAssessedReason,
    StackEvidence, StackObservation, assess, classify,
    consumer::{ConsumerDisposition, consume},
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;

const DAY_MS: i64 = 86_400_000;
const SOURCE_REFERENCE: [u8; 32] = [4; 32];

fn evidence() -> StackEvidence {
    StackEvidence {
        deployed: Some(true),
        preview_environment: Some(true),
        stack_complete: Some(true),
        expires_at_ms: Some(1_000),
        now_ms: 1_000 + DAY_MS,
        ownership_inventory_complete: Some(true),
        owner_tag: Some("team-a".to_owned()),
        reference_closure_complete: Some(true),
        retain: Some(false),
        legal_hold: Some(false),
    }
}

fn resource(account: &str, region: &str, id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::CloudFormation::Stack")?,
        id: ResourceId::parse(id)?,
    })
}

fn observation(account: &str, region: &str, id: &str) -> Result<StackObservation, Box<dyn Error>> {
    Ok(StackObservation {
        resource: resource(account, region, id)?,
        evidence: evidence(),
        evidence_reference: inventory_assessment::evidence::fact::EvidenceReference::from_bytes(
            SOURCE_REFERENCE,
        ),
        period: 42,
        observed_at_ms: 1_000 + DAY_MS as u64,
    })
}

#[test]
fn policy_contract_declares_exact_expiry_minimum() {
    let policy = inventory_assessment::waste::wcontainers08::policy_for(
        inventory_assessment::waste::wcontainers08::CheckId::ExpiredPreviewEnvironment,
    );
    assert_eq!(policy.minimum_expired_ms, DAY_MS);
    assert_eq!(policy.eligible_kind, "AWS::CloudFormation::Stack");
}

#[test]
fn deployed_non_preview_stack_is_not_reported_as_undeployed() {
    let mut case = evidence();
    case.preview_environment = Some(false);
    assert_eq!(
        classify(&case),
        Classification::NoFinding(NoFindingReason::NotPreviewEnvironment)
    );
    case.deployed = Some(false);
    assert_eq!(
        classify(&case),
        Classification::NoFinding(NoFindingReason::StackNotDeployed)
    );
}

#[test]
fn expiry_boundary_requires_full_ownership_scope_and_emits_only_stack_finding()
-> Result<(), Box<dyn Error>> {
    let mut case = evidence();
    assert_eq!(classify(&case), Classification::Finding);

    case.expires_at_ms = Some(case.now_ms + DAY_MS);
    assert_eq!(
        classify(&case),
        Classification::NoFinding(NoFindingReason::ExpiryThresholdNotReached)
    );
    case.expires_at_ms = Some(case.now_ms - DAY_MS + 1);
    assert_eq!(
        classify(&case),
        Classification::NoFinding(NoFindingReason::ExpiryThresholdNotReached)
    );
    case.expires_at_ms = Some(case.now_ms - DAY_MS);
    assert_eq!(classify(&case), Classification::Finding);
    case.expires_at_ms = Some(case.now_ms - DAY_MS - 1);
    assert_eq!(classify(&case), Classification::Finding);

    case = evidence();
    case.reference_closure_complete = None;
    assert_eq!(
        classify(&case),
        Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
    );

    let observation = observation("111122223333", "us-east-1", "stack-preview")?;
    let result = assess(&[observation])?;
    assert_eq!(result.findings().len(), 1);
    let finding = result
        .findings()
        .entries()
        .first()
        .ok_or("finding missing")?;
    assert_eq!(
        finding.envelope().coverage_class(),
        inventory_assessment::evidence::fact::CoverageClass::Fresh
    );
    assert_eq!(
        finding.envelope().reason_code(),
        inventory_assessment::evidence::fact::ReasonCode::None
    );
    assert_eq!(
        finding.envelope().amount_basis(),
        inventory_assessment::evidence::fact::AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(finding.rule_id(), b"containers.expired_preview_environment");
    assert_eq!(finding.subject_key(), b"stack-preview");
    assert_eq!(
        finding.selected_provenance().source(),
        b"cloudformation:DescribeStacks/ListStackResources"
    );
    let report = consume(&result)?;
    assert_eq!(report.items().len(), 1);
    assert_eq!(
        report.items()[0].disposition,
        ConsumerDisposition::OwnerReview
    );
    assert_eq!(
        report.items()[0].economic_effect,
        inventory_assessment::waste::wcontainers08::consumer::EconomicEffect::NoEconomicClaimHygieneOnly
    );
    assert_eq!(
        report.items()[0].section_status,
        inventory_assessment::evidence::view::SectionStatus::Partial
    );
    assert_eq!(
        report.items()[0].remediation,
        "notify the stack owner for review; do not cascade-delete resources"
    );
    Ok(())
}

#[test]
fn valid_then_incomplete_evidence_consumes_without_stale_finding() -> Result<(), Box<dyn Error>> {
    let valid = observation("111122223333", "us-east-1", "stack-valid")?;
    let mut incomplete = observation("111122223333", "us-east-1", "stack-incomplete")?;
    incomplete.evidence.reference_closure_complete = None;

    let result = assess(&[valid, incomplete])?;
    assert_eq!(result.findings().len(), 1);
    assert_eq!(result.items().len(), 2);
    assert!(result.items()[0].finding_id.is_some());
    assert_eq!(
        result.items()[1].classification,
        Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
    );
    assert_eq!(result.items()[1].finding_id, None);

    let report = consume(&result)?;
    assert_eq!(report.items().len(), 2);
    assert_eq!(
        report.items()[0].disposition,
        ConsumerDisposition::OwnerReview
    );
    assert!(report.items()[0].finding_id.is_some());
    assert_eq!(
        report.items()[1].disposition,
        ConsumerDisposition::NotAssessed(NotAssessedReason::MissingReferenceClosure)
    );
    assert_eq!(report.items()[1].finding_id, None);
    assert_eq!(
        report.items()[1].section_status,
        inventory_assessment::evidence::view::SectionStatus::Partial
    );
    assert_eq!(
        report.items()[1].economic_effect,
        inventory_assessment::waste::wcontainers08::consumer::EconomicEffect::NoEconomicClaimHygieneOnly
    );
    Ok(())
}

#[test]
fn ownership_and_protection_gaps_never_publish_findings() {
    let mut case = evidence();
    case.ownership_inventory_complete = Some(false);
    assert_eq!(
        classify(&case),
        Classification::NotAssessed(NotAssessedReason::MissingOwnershipInventory)
    );
    case = evidence();
    case.owner_tag = None;
    assert_eq!(
        classify(&case),
        Classification::NotAssessed(NotAssessedReason::MissingOwnerTag)
    );
    case = evidence();
    case.stack_complete = Some(false);
    assert_eq!(
        classify(&case),
        Classification::NotAssessed(NotAssessedReason::MissingStackCompletion)
    );
    case = evidence();
    case.retain = Some(true);
    assert_eq!(
        classify(&case),
        Classification::Excluded(ExclusionReason::Retention)
    );
    case = evidence();
    case.legal_hold = Some(true);
    assert_eq!(
        classify(&case),
        Classification::Excluded(ExclusionReason::LegalHold)
    );
    case = evidence();
    case.deployed = None;
    assert_eq!(
        classify(&case),
        Classification::NotAssessed(NotAssessedReason::MissingDeploymentState)
    );
}

#[test]
fn mixed_account_or_region_scope_is_a_typed_error() -> Result<(), Box<dyn Error>> {
    let first = observation("111122223333", "us-east-1", "stack-a")?;
    let other_account = observation("222233334444", "us-east-1", "stack-b")?;
    assert!(matches!(
        assess(&[first.clone(), other_account]),
        Err(AssessmentError::MixedScope)
    ));
    let other_region = observation("111122223333", "us-west-2", "stack-c")?;
    assert!(matches!(
        assess(&[first, other_region]),
        Err(AssessmentError::MixedScope)
    ));
    Ok(())
}

#[test]
fn duplicate_stack_evidence_is_deduplicated_but_conflicts_rejected() -> Result<(), Box<dyn Error>> {
    let first = observation("111122223333", "us-east-1", "stack-a")?;
    let deduplicated = assess(&[first.clone(), first.clone()])?;
    assert_eq!(deduplicated.items().len(), 1);
    let mut conflict = first.clone();
    conflict.evidence.owner_tag = Some("team-b".to_owned());
    assert!(matches!(
        assess(&[first, conflict]),
        Err(AssessmentError::ConflictingObservation)
    ));
    Ok(())
}
