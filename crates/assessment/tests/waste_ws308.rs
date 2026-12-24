use std::error::Error;

use inventory_assessment::evidence::fact::{AmountBasis, EvidenceReference, FindingLog};
use inventory_assessment::evidence::view::{ResourceDenominator, SectionStatus};
use inventory_assessment::waste::ws308::consumer::{
    MAX_OBSERVATIONS, PublishError, S3Observation, publish,
};
use inventory_assessment::waste::ws308::{
    BILLING_PERIOD, CURRENCY, CheckId, Disposition, EARLY_DELETION_LOOKBACK_DAYS,
    EARLY_DELETION_MINIMUM_AGE_DAYS, EconomicEffect, FindingClass, FindingReason,
    NoEconomicClaimReason, NoFindingReason, NotAssessedReason, Observed, S3_EVIDENCE_SOURCE,
    S3_POLICIES, S3Evidence, StorageClass, classify,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const OBJECT_ARN: &str = "arn:aws:s3:us-east-1:111122223333:object/bucket/key";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

fn evidence(created: Observed<u64>, deleted: Observed<u64>, charge: Observed<i128>) -> S3Evidence {
    S3Evidence {
        created_at_epoch_day: created,
        deleted_at_epoch_day: deleted,
        observed_at_epoch_day: 100,
        storage_class: Observed::Known(StorageClass::StandardInfrequentAccess),
        cur_charge_minor: charge,
        complete_evidence: true,
    }
}

fn resource() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("111122223333")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse(OBJECT_ARN)?,
    })
}

fn observation(resource: &ResourceKey, evidence: S3Evidence) -> S3Observation<'_> {
    S3Observation {
        resource,
        evidence,
        evidence_source: S3_EVIDENCE_SOURCE.as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([9; 32]),
        evidence_period: 30,
        observed_at_ms: OBSERVED_AT_MS,
    }
}

fn no_claim() -> EconomicEffect {
    EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
}

#[test]
fn production_dispatch_emits_only_the_registered_check() {
    assert_eq!(S3_POLICIES.len(), 1);
    assert_eq!(S3_POLICIES[0].id, CheckId::EarlyDeletionFees);
    assert_eq!(
        CheckId::EarlyDeletionFees.as_str(),
        "s3.early_deletion_fees"
    );
    assert_eq!(
        S3_POLICIES[0].minimum_age_days,
        EARLY_DELETION_MINIMUM_AGE_DAYS
    );
    assert_eq!(S3_POLICIES[0].lookback_days, EARLY_DELETION_LOOKBACK_DAYS);
    assert!(
        S3_POLICIES[0]
            .eligible_storage_classes
            .contains(&StorageClass::StandardInfrequentAccess)
    );
    assert!(
        S3_POLICIES[0]
            .eligible_storage_classes
            .contains(&StorageClass::OneZoneInfrequentAccess)
    );
    assert!(!S3_POLICIES[0].signal.is_empty());
    assert!(!S3_POLICIES[0].quantity_unit.is_empty());
    assert!(!S3_POLICIES[0].exclusions.is_empty());
    assert_eq!(S3_POLICIES[0].source, S3_EVIDENCE_SOURCE);
    assert_eq!(
        S3_POLICIES[0].remediation,
        "owner reviews lifecycle policy; no deletion or lifecycle mutation is implied"
    );
}

#[test]
fn positive_observation_is_waste_with_exact_incurred_cost() {
    let result = classify(evidence(
        Observed::Known(90),
        Observed::Known(100),
        Observed::Known(1),
    ));
    assert_eq!(result.id, CheckId::EarlyDeletionFees);
    assert_eq!(
        result.disposition,
        Disposition::Finding {
            class: FindingClass::Waste,
            reason: FindingReason::EarlyDeletionFee,
        }
    );
    assert_eq!(result.evidence.age_days, Some(10));
    assert_eq!(result.evidence.created_at_epoch_day, Some(90));
    assert_eq!(result.evidence.deleted_at_epoch_day, Some(100));
    assert_eq!(
        result.economic_effect,
        EconomicEffect::IncurredCost {
            observed_charge_minor: 1,
            currency: CURRENCY,
            period: BILLING_PERIOD,
        }
    );
}

#[test]
fn zero_fee_line_is_not_a_finding() {
    let result = classify(evidence(
        Observed::Known(90),
        Observed::Known(100),
        Observed::Known(0),
    ));
    assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::NoObservedFee)
    );
    assert_eq!(result.economic_effect, no_claim());
}

#[test]
fn deletion_outside_lookback_is_not_assessed() {
    let mut ev = evidence(
        Observed::Known(90),
        Observed::Known(100),
        Observed::Known(1),
    );
    ev.observed_at_epoch_day = 100 + EARLY_DELETION_LOOKBACK_DAYS + 1;
    let result = classify(ev);
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::OutsideLookback)
    );
    assert_eq!(result.economic_effect, no_claim());
}

#[test]
fn exact_minimum_age_has_no_fee_and_missing_delete_or_charge_is_not_assessed() {
    let no_fee = classify(evidence(
        Observed::Known(70),
        Observed::Known(100),
        Observed::Known(1),
    ));
    assert_eq!(
        no_fee.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: inventory_assessment::waste::ws308::PredicateObserved::AgeDays(30),
            threshold_or_counterexample:
                inventory_assessment::waste::ws308::PredicateObserved::MinimumAgeDays(30),
        })
    );
    assert_eq!(no_fee.economic_effect, no_claim());

    let missing_delete = classify(evidence(
        Observed::Known(70),
        Observed::Missing,
        Observed::Known(1),
    ));
    assert_eq!(
        missing_delete.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingDeletedAt)
    );
    assert_eq!(missing_delete.economic_effect, no_claim());

    let missing_charge = classify(evidence(
        Observed::Known(90),
        Observed::Known(100),
        Observed::Missing,
    ));
    assert_eq!(
        missing_charge.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingCurCharge)
    );
    assert_eq!(missing_charge.economic_effect, no_claim());
}
#[test]
fn exact_minimum_age_and_missing_evidence_have_distinct_outcomes() -> Result<(), Box<dyn Error>> {
    let missing_creation = classify(evidence(
        Observed::Missing,
        Observed::Known(100),
        Observed::Known(1),
    ));
    assert_eq!(
        missing_creation.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingCreatedAt)
    );
    let at_boundary = classify(evidence(
        Observed::Known(70),
        Observed::Known(100),
        Observed::Known(1),
    ));
    assert_eq!(
        at_boundary.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: inventory_assessment::waste::ws308::PredicateObserved::AgeDays(30),
            threshold_or_counterexample:
                inventory_assessment::waste::ws308::PredicateObserved::MinimumAgeDays(30),
        })
    );
    let missing_delete = classify(evidence(
        Observed::Known(70),
        Observed::Missing,
        Observed::Known(1),
    ));
    assert_eq!(
        missing_delete.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingDeletedAt)
    );
    assert_eq!(missing_delete.economic_effect, no_claim());
    let missing_cur_below_minimum = classify(evidence(
        Observed::Known(90),
        Observed::Known(99),
        Observed::Missing,
    ));
    assert_eq!(
        missing_cur_below_minimum.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingCurCharge)
    );
    let missing_cur_at_minimum = classify(evidence(
        Observed::Known(70),
        Observed::Known(100),
        Observed::Missing,
    ));
    assert_eq!(
        missing_cur_at_minimum.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingCurCharge)
    );
    assert_eq!(missing_cur_below_minimum.economic_effect, no_claim());
    let bad_resource = resource()?;
    let mut bad_source = observation(
        &bad_resource,
        evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(1),
        ),
    );
    bad_source.evidence_source = b"s3:ListObjectsV2";
    let mut log = FindingLog::new();
    let publication = publish(&mut log, std::slice::from_ref(&bad_source))?;
    assert_eq!(
        publication.rows[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch)
    );
    drop(publication);
    assert!(log.is_empty());
    let mut incomplete = evidence(
        Observed::Known(90),
        Observed::Known(100),
        Observed::Known(1),
    );
    incomplete.complete_evidence = false;
    let incomplete_result = classify(incomplete);
    assert_eq!(
        incomplete_result.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteEvidence)
    );
    assert_eq!(incomplete_result.economic_effect, no_claim());
    Ok(())
}

#[test]
fn invalid_and_non_fee_classes_do_not_invent_cost() {
    let future = classify(evidence(
        Observed::Known(90),
        Observed::Known(101),
        Observed::Known(1),
    ));
    assert_eq!(
        future.disposition,
        Disposition::NotAssessed(NotAssessedReason::InvalidObservation)
    );
    let negative = classify(evidence(
        Observed::Known(70),
        Observed::Known(100),
        Observed::Known(-1),
    ));
    assert_eq!(
        negative.disposition,
        Disposition::NotAssessed(NotAssessedReason::InvalidCurCharge)
    );
    let mut standard = evidence(Observed::Known(0), Observed::Known(100), Observed::Missing);
    standard.storage_class = Observed::Known(StorageClass::Standard);
    let standard_result = classify(standard);
    assert_eq!(
        standard_result.disposition,
        Disposition::NoFinding(NoFindingReason::NotEligible)
    );
    assert_eq!(standard_result.economic_effect, no_claim());
}

#[test]
fn wrong_resource_kind_is_not_assessed() -> Result<(), Box<dyn Error>> {
    let object = resource()?;
    let bucket = ResourceKey {
        account: object.account.clone(),
        region: object.region.clone(),
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: object.id.clone(),
    };
    let observation = observation(
        &bucket,
        evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(1),
        ),
    );
    let mut log = FindingLog::new();
    let publication = publish(&mut log, std::slice::from_ref(&observation))?;
    assert_eq!(
        publication.rows[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::InvalidSubjectKind)
    );
    assert_eq!(publication.rows[0].economic_effect, no_claim());
    assert!(
        publication
            .view
            .section(CheckId::EarlyDeletionFees.as_str())
            .is_none()
    );
    drop(publication);
    assert!(log.is_empty());
    Ok(())
}

#[test]
fn consumer_publishes_historical_cost_as_uncertain_not_savings() -> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let observation = observation(
        &resource,
        evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(1),
        ),
    );
    let mut log = FindingLog::new();
    let publication = publish(&mut log, std::slice::from_ref(&observation))?;
    assert_eq!(publication.rows.len(), 1);
    assert_eq!(publication.rows[0].subject_key, OBJECT_ARN.as_bytes());
    let section = publication
        .view
        .section(CheckId::EarlyDeletionFees.as_str())
        .unwrap();
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 1);
    assert!(matches!(
        section.eligible_resources(),
        ResourceDenominator::Known {
            eligible: 1,
            observed: 1
        }
    ));
    assert_eq!(
        section.findings()[0].coverage_class(),
        inventory_assessment::evidence::fact::CoverageClass::Fresh
    );
    assert_eq!(
        section.findings()[0].amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        publication.rows[0].economic_effect,
        EconomicEffect::IncurredCost {
            observed_charge_minor: 1,
            currency: "USD",
            period: "monthly",
        }
    );
    drop(publication);
    assert_eq!(log.len(), 1);
    assert_eq!(log.entries()[0].rule_id(), b"s3.early_deletion_fees");
    assert_eq!(log.entries()[0].subject_key(), OBJECT_ARN.as_bytes());
    assert_eq!(
        log.entries()[0].envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    Ok(())
}

#[test]
fn observation_count_bound_admits_exactly_max_and_rejects_one_more() -> Result<(), Box<dyn Error>>
{
    let resources = (0..=MAX_OBSERVATIONS)
        .map(|index| {
            let mut key = resource()?;
            key.id = ResourceId::parse(&format!(
                "arn:aws:s3:us-east-1:111122223333:object/bucket/key-{index}"
            ))?;
            Ok::<_, Box<dyn Error>>(key)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let observations = resources
        .iter()
        .map(|key| {
            observation(
                key,
                evidence(Observed::Known(90), Observed::Known(100), Observed::Known(1)),
            )
        })
        .collect::<Vec<_>>();
    let mut log = FindingLog::new();
    let publication = publish(&mut log, &observations[..MAX_OBSERVATIONS])?;
    assert_eq!(publication.rows.len(), MAX_OBSERVATIONS);
    drop(publication);
    assert_eq!(log.len(), MAX_OBSERVATIONS);
    let mut overflow = FindingLog::new();
    assert!(matches!(
        publish(&mut overflow, &observations),
        Err(PublishError::TooManyObservations)
    ));
    assert!(overflow.is_empty());
    Ok(())
}

#[test]
fn consumer_rejects_mixed_account_or_region_scope() -> Result<(), Box<dyn Error>> {
    let first_resource = resource()?;
    let first = observation(
        &first_resource,
        evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(1),
        ),
    );
    let second_resource = ResourceKey {
        account: AccountId::parse("222233334444")?,
        region: Region::parse("us-east-1")?,
        kind: first_resource.kind.clone(),
        id: first_resource.id.clone(),
    };
    let second = observation(
        &second_resource,
        evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(1),
        ),
    );
    let mut log = FindingLog::new();
    assert!(matches!(
        publish(&mut log, &[first, second]),
        Err(PublishError::MixedScope)
    ));
    assert!(log.is_empty());
    Ok(())
}

#[test]
fn observation_count_bound_admits_exactly_max_and_rejects_one_more() -> Result<(), Box<dyn Error>>
{
    let resources = (0..=MAX_OBSERVATIONS)
        .map(|index| {
            let mut key = resource()?;
            key.id = ResourceId::parse(&format!(
                "arn:aws:s3:us-east-1:111122223333:object/bucket/key-{index}"
            ))?;
            Ok::<_, Box<dyn Error>>(key)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let observations = resources
        .iter()
        .map(|key| {
            observation(
                key,
                evidence(Observed::Known(90), Observed::Known(100), Observed::Known(1)),
            )
        })
        .collect::<Vec<_>>();
    let mut log = FindingLog::new();
    let publication = publish(&mut log, &observations[..MAX_OBSERVATIONS])?;
    assert_eq!(publication.rows.len(), MAX_OBSERVATIONS);
    drop(publication);
    assert_eq!(log.len(), MAX_OBSERVATIONS);
    let mut overflow = FindingLog::new();
    assert!(matches!(
        publish(&mut overflow, &observations),
        Err(PublishError::TooManyObservations)
    ));
    assert!(overflow.is_empty());
    Ok(())
}

#[test]
fn consumer_deduplicates_and_rejects_conflicts() -> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let first = observation(
        &resource,
        evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(1),
        ),
    );
    let mut log = FindingLog::new();
    let publication = publish(&mut log, &[first, first])?;
    assert_eq!(publication.rows.len(), 1);
    assert_eq!(log.len(), 1);

    let conflicting = observation(
        &resource,
        evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(2),
        ),
    );
    let mut log = FindingLog::new();
    assert!(matches!(
        publish(&mut log, &[first, conflicting]),
        Err(PublishError::ConflictingDuplicate)
    ));
    assert!(log.is_empty());
    Ok(())
}

#[test]
fn non_findings_and_bad_sources_do_not_write_findings() -> Result<(), Box<dyn Error>> {
    let resource = resource()?;
    let negative = observation(
        &resource,
        evidence(Observed::Known(91), Observed::Known(100), Observed::Missing),
    );
    let mut log = FindingLog::new();
    let publication = publish(&mut log, std::slice::from_ref(&negative))?;
    assert_eq!(publication.rows.len(), 1);
    assert_eq!(publication.rows[0].economic_effect, no_claim());
    assert!(
        publication
            .view
            .section(CheckId::EarlyDeletionFees.as_str())
            .is_none()
    );
    drop(publication);
    assert!(log.is_empty());

    let mut bad_source = observation(
        &resource,
        evidence(
            Observed::Known(90),
            Observed::Known(100),
            Observed::Known(1),
        ),
    );
    bad_source.evidence_source = b"s3:ListObjectsV2";
    let mut log = FindingLog::new();
    let publication = publish(&mut log, std::slice::from_ref(&bad_source))?;
    assert_eq!(
        publication.rows[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch)
    );
    drop(publication);
    assert!(log.is_empty());
    Ok(())
}
