use super::*;
use crate::evidence::fact::AmountBasis;
use crate::prices::p01::{DecimalScaled, Unit};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};

fn resource() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account fixture"),
        region: Region::parse("us-east-1").expect("valid region fixture"),
        kind: Kind::parse("AWS::EC2::Instance").expect("valid kind fixture"),
        id: ResourceId::parse("i-0abc1234").expect("valid resource fixture"),
    }
}

fn evidence<'a>(resource: &'a ResourceKey, hours: i128) -> Evidence<'a> {
    Evidence {
        resource,
        subject_key: resource.id.as_str(),
        active_plan: Some(true),
        coverage_scope: CoverageScope::Unscoped,
        eligible_usage: Some(Cur2UsageEvidence {
            resource,
            period: 202612,
            eligible_hours: UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(hours))
                .expect("valid usage fixture"),
            cur_complete: Some(true),
            attributed_amortized_plan_charge_usd_micros: None,
        }),
        coverage_period: Some(202612),
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
        future_workload_owner: Some(false),
        exclusion: None,
    }
}

#[test]
fn zero_usage_is_the_only_finding_and_any_positive_usage_is_a_near_miss() {
    let resource = resource();
    let zero = evidence(&resource, 0);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &zero),
        Outcome::Finding(EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::FixedCommitmentNotAvoidable,
        ))
    );
    let positive = evidence(&resource, 1);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &positive),
        Outcome::NoFinding(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn incomplete_scope_usage_window_and_ownership_are_not_assessed() {
    let resource = resource();
    let mut input = evidence(&resource, 0);
    input.coverage_scope = CoverageScope::Unknown;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::MissingCoverageScope)
    );
    input = evidence(&resource, 0);
    input.lookback_hours = Some(719);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::IncompleteLookback)
    );
    input = evidence(&resource, 0);
    input.eligible_usage = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::MissingEligibleUsage)
    );
    input = evidence(&resource, 0);
    input.eligible_usage.as_mut().unwrap().cur_complete = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::MissingCurCoverage)
    );
    input = evidence(&resource, 0);
    input.eligible_usage.as_mut().unwrap().cur_complete = Some(false);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::IncompleteCurCoverage)
    );
    input = evidence(&resource, 0);
    input.future_workload_owner = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::MissingWorkloadOwnership)
    );
}

#[test]
fn active_plan_and_protection_boundaries_are_explicit() {
    let resource = resource();
    let mut input = evidence(&resource, 0);
    input.active_plan = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::MissingPlanStatus)
    );
    input = evidence(&resource, 0);
    input.exclusion = Some(Exclusion::Protection);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::Protected)
    );
    input.exclusion = Some(Exclusion::Retention);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::Retained)
    );
}

fn publication(observed_at_ms: u64, reference: u8) -> PublicationMetadata {
    PublicationMetadata {
        evidence_reference: EvidenceReference::from_bytes([reference; 32]),
        period: 202612,
        observed_at_ms,
        confidence_permille: 1000,
    }
}

struct ReplayFixture<'a> {
    check: CheckId,
    valid: Evidence<'a>,
    adverse: Evidence<'a>,
    first: PublicationMetadata,
    second: PublicationMetadata,
    third: PublicationMetadata,
}

impl<'a> ReplayFixture<'a> {
    fn new(resource: &'a ResourceKey) -> Self {
        let valid = evidence(resource, 0);
        let adverse = Evidence {
            eligible_usage: None,
            ..valid
        };
        Self {
            check: CheckId::UnscopedSavingsPlanCoverage,
            valid,
            adverse,
            first: publication(1, 1),
            second: publication(2, 2),
            third: publication(3, 3),
        }
    }
}

fn assert_duplicate_observation(
    check: CheckId,
    evidence: &Evidence<'_>,
    observation: PublicationMetadata,
    log: &mut FindingLog,
    retained: Finding,
) {
    assert!(matches!(
        publish(check, evidence, observation, log),
        Err(PublicationError::DuplicateObservation(_))
    ));
    assert_eq!(log.entries()[0], retained);
}

fn assert_initial_valid_publication(fixture: &ReplayFixture<'_>, log: &mut FindingLog) -> Finding {
    publish(fixture.check, &fixture.valid, fixture.first, log)
        .expect("valid observation publishes")
        .expect("assessed finding is encoded");
    assert_eq!(log.len(), 1);
    let initial = log.entries()[0];
    assert_eq!(initial.envelope().coverage_class(), CoverageClass::Fresh);
    assert_eq!(
        initial.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    initial
}

fn assert_adverse_publication_and_older_replays(fixture: &ReplayFixture<'_>, log: &mut FindingLog) {
    publish(fixture.check, &fixture.adverse, fixture.second, log)
        .expect("adverse observation publishes")
        .expect("adverse finding is encoded");
    assert_eq!(log.len(), 1);
    let adverse_retained = log.entries()[0];
    assert_eq!(adverse_retained.envelope().observed_at_ms(), 2);
    assert_eq!(
        adverse_retained.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        adverse_retained.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    assert_eq!(
        adverse_retained.envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(
        adverse_retained.selected_provenance().evidence_reference(),
        EvidenceReference::from_bytes([2; 32])
    );

    assert_duplicate_observation(
        fixture.check,
        &fixture.adverse,
        fixture.second,
        log,
        adverse_retained,
    );

    let older_replay = publish(fixture.check, &fixture.valid, fixture.first, log);
    assert!(matches!(
        older_replay,
        Err(PublicationError::DuplicateObservation(_))
    ));
    assert_eq!(log.len(), 1);
    assert_eq!(log.entries()[0], adverse_retained);
}

fn assert_newer_valid_preserves_unrevoked_absence(
    fixture: &ReplayFixture<'_>,
    log: &mut FindingLog,
    initial: Finding,
) -> Finding {
    assert_eq!(
        publish(fixture.check, &fixture.valid, fixture.third, log)
            .expect("newer valid observation is assessed"),
        None
    );
    assert_eq!(log.len(), 1);
    let recovered = log.entries()[0];
    assert_eq!(recovered.stable_id(), initial.stable_id());
    assert_eq!(recovered.envelope().observed_at_ms(), 2);
    assert_eq!(
        recovered.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(recovered.envelope().amount_basis(), AmountBasis::Absent);
    let mut observed: Vec<u64> = recovered
        .provenance()
        .iter()
        .map(|source| source.observation().observed_at_ms())
        .collect();
    observed.sort_unstable();
    assert_eq!(observed, [1, 2, 3]);
    recovered
}

#[test]
fn valid_adverse_older_replay_and_newer_valid_keep_unrevoked_absence() {
    let resource = resource();
    let fixture = ReplayFixture::new(&resource);
    let mut log = FindingLog::new();
    let initial = assert_initial_valid_publication(&fixture, &mut log);
    assert_adverse_publication_and_older_replays(&fixture, &mut log);
    let recovered = assert_newer_valid_preserves_unrevoked_absence(&fixture, &mut log, initial);
    assert_duplicate_observation(
        fixture.check,
        &fixture.valid,
        fixture.third,
        &mut log,
        recovered,
    );
}

#[test]
fn older_observation_with_different_outcome_publishes_no_row_for_retained_envelope() {
    let resource = resource();
    let valid = evidence(&resource, 0);
    let adverse = Evidence {
        eligible_usage: None,
        ..valid
    };
    let check = CheckId::UnscopedSavingsPlanCoverage;

    let mut in_order = FindingLog::new();
    let find_row = publish(check, &valid, publication(1, 1), &mut in_order)
        .expect("valid observation publishes")
        .expect("valid finding is encoded");
    assert!(find_row.contains(",finding,fixed_commitment_not_avoidable,"));
    let adverse_row = publish(check, &adverse, publication(2, 2), &mut in_order)
        .expect("newer adverse observation publishes")
        .expect("adverse finding is encoded");
    assert!(adverse_row.contains(",not_assessed,missing_eligible_usage,"));
    assert_eq!(in_order.entries()[0].envelope().observed_at_ms(), 2);

    let mut log = FindingLog::new();
    let newer = publication(10, 10);
    publish(check, &adverse, newer, &mut log)
        .expect("newer adverse observation publishes")
        .expect("adverse finding is encoded");
    let retained = log.entries()[0];
    assert_eq!(retained.envelope().observed_at_ms(), 10);
    assert_eq!(
        retained.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );

    let older = publish(check, &valid, publication(5, 5), &mut log)
        .expect("older valid observation is assessed");
    assert_eq!(older, None);
    assert_eq!(log.len(), 1);
    assert_eq!(log.entries()[0].envelope(), retained.envelope());
    assert_eq!(
        log.entries()[0].selected_provenance(),
        retained.selected_provenance()
    );
}

#[test]
fn mislabeled_coverage_period_publishes_unknown_and_replaces_stale_finding() {
    let resource = resource();
    let labeled = Evidence {
        coverage_period: Some(202612),
        ..evidence(&resource, 0)
    };
    let check = CheckId::UnscopedSavingsPlanCoverage;
    let mislabeled = PublicationMetadata {
        period: 202611,
        ..publication(2, 2)
    };

    let mut empty = FindingLog::new();
    assert_eq!(
        publish(check, &labeled, mislabeled, &mut empty),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(empty.len(), 1);
    let unknown = empty.entries()[0];
    assert_eq!(unknown.period(), 202612);
    assert_eq!(
        unknown.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(unknown.envelope().amount_basis(), AmountBasis::Absent);

    let mut log = FindingLog::new();
    publish(check, &labeled, publication(1, 1), &mut log)
        .expect("valid observation publishes")
        .expect("assessed finding is encoded");
    assert_eq!(
        publish(check, &labeled, mislabeled, &mut log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(log.len(), 1);
    let replaced = log.entries()[0];
    assert_eq!(replaced.envelope().observed_at_ms(), 2);
    assert_eq!(replaced.period(), 202612);
    assert_eq!(
        replaced.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
}

#[test]
fn publish_batch_mislabeled_request_stops_before_publishing_its_batch() {
    let resource = resource();
    let labeled = Evidence {
        coverage_period: Some(202612),
        ..evidence(&resource, 0)
    };
    let check = CheckId::UnscopedSavingsPlanCoverage;
    let valid_request = PublicationRequest {
        id: check,
        evidence: &labeled,
        observation: publication(4, 4),
    };
    let mislabeled_request = PublicationRequest {
        id: check,
        evidence: &labeled,
        observation: PublicationMetadata {
            period: 202611,
            ..publication(5, 5)
        },
    };
    let mut log = FindingLog::new();
    assert_eq!(
        publish_batch(&[valid_request, mislabeled_request], &mut log),
        Err(PublicationError::ObservationPeriodMismatch {
            observation_period: 202611,
            coverage_period: 202612,
        })
    );
    assert_eq!(log.len(), 1);
    let selected = log.entries()[0];
    assert_eq!(
        selected.selected_provenance().evidence_reference(),
        EvidenceReference::from_bytes([5; 32])
    );
    assert_eq!(selected.provenance().len(), 1);
    assert!(
        selected
            .provenance()
            .iter()
            .all(|source| source.evidence_reference() != EvidenceReference::from_bytes([4; 32]))
    );
}
