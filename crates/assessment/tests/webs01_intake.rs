//! Behavior tests for the webs01 shared intake adapter.

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceReference, FactError, FindingLog,
};
use inventory_assessment::evidence::view::{
    ResourceDenominator, ScopeDenominator, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{BillingPeriod, encode_savings_csv};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::webs01::intake::*;
use inventory_assessment::waste::webs01::{
    CheckId, DependencyScope, ResolvedRates, VolumeEvidence, VolumeState, VolumeType,
};
use inventory_core::inventory::ResourceKey;

const SOURCE: &[u8] = b"ec2:DescribeVolumes";
const UNATTACHED_SECTION: &str = "webs01.unattached.current";
const STALE_IOPS_SECTION: &str = "webs01.detached_stale_iops.current";

use std::fmt::Debug;

trait Must<T> {
    fn must(self, context: &str) -> T;
}

impl<T, E: Debug> Must<T> for Result<T, E> {
    fn must(self, context: &str) -> T {
        match self {
            Ok(value) => value,
            Err(error) => panic!("{context}: {error:?}"),
        }
    }
}

impl<T> Must<T> for Option<T> {
    fn must(self, context: &str) -> T {
        match self {
            Some(value) => value,
            None => panic!("{context}"),
        }
    }
}

fn section_id(check: CheckId) -> &'static str {
    match check {
        CheckId::UnattachedVolume => UNATTACHED_SECTION,
        CheckId::DetachedStaleIops => STALE_IOPS_SECTION,
    }
}

fn key() -> ResourceKey {
    key_for("vol-1")
}

fn key_for(id: &str) -> ResourceKey {
    resource_key("123456789012", "us-east-1", "AWS::EC2::Volume", id).must("valid resource key")
}

fn instance_key(id: &str) -> ResourceKey {
    resource_key("123456789012", "us-east-1", "AWS::EC2::Instance", id).must("valid resource key")
}

fn observation<'a>(
    resource: &'a ResourceKey,
    check: CheckId,
    period: u64,
    observed_at_ms: u64,
) -> Webs01Observation<'a> {
    let volume = match check {
        CheckId::UnattachedVolume => VolumeEvidence {
            volume_type: VolumeType::Gp3,
            state: VolumeState::Available,
            provisioned_gib: 100,
            provisioned_iops: None,
            unattached_days: Some(7),
            retention_locked: false,
            scope: DependencyScope::Ec2DescribeVolumes,
        },
        CheckId::DetachedStaleIops => VolumeEvidence {
            volume_type: VolumeType::Io2,
            state: VolumeState::Available,
            provisioned_gib: 100,
            provisioned_iops: Some(5000),
            unattached_days: Some(14),
            retention_locked: false,
            scope: DependencyScope::Ec2DescribeVolumes,
        },
    };
    Webs01Observation {
        check,
        resource,
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([9u8; 32]),
        period,
        observed_at_ms,
        volume,
        rates: ResolvedRates::from_usd_micros(Some(8_000_000), Some(1_000_000)),
    }
}

fn recommendation<'a>(
    builder: &ViewBuilder<'a>,
    check: CheckId,
    key: &ResourceKey,
    period: u64,
) -> Result<Webs01SavingsRecommendation<'a>, Webs01ProjectionError> {
    let rule_id = match check {
        CheckId::UnattachedVolume => UNATTACHED_RULE_ID,
        CheckId::DetachedStaleIops => STALE_IOPS_RULE_ID,
    };
    let identity = Webs01FindingIdentity {
        rule_id,
        rule_version: RULE_VERSION,
        resource: key,
        period,
    };
    current_savings_recommendation(
        builder,
        &identity,
        section_id(check),
        "USD",
        BillingPeriod::Monthly,
    )
}

// ---- valid publish ----

#[test]
fn priced_unattached_observation_publishes_and_projects() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let outcome = record_volume_observation(
        &mut log,
        &mut builder,
        observation(&key, CheckId::UnattachedVolume, 1, 1_000),
    );
    assert_eq!(outcome, Ok(Webs01IntakeOutcome::Published));
    let rec = recommendation(&builder, CheckId::UnattachedVolume, &key, 1);
    assert!(rec.is_ok());
    let rec = rec.must("priced");
    assert_eq!(rec.amount().must("priced").as_str(), "800.00");
    assert_eq!(rec.currency().as_str(), "USD");
    assert_eq!(rec.billing_period(), BillingPeriod::Monthly);
    assert_eq!(rec.evidence_period(), 1);
    let section = builder.section(UNATTACHED_SECTION).must("current section");
    assert_eq!(section.findings().len(), 1);
    let finding = section.findings().first().must("one unattached finding");
    assert_eq!(finding.finding().rule_id(), UNATTACHED_RULE_ID);
    assert_eq!(finding.finding().evidence_source(), SOURCE);
    assert_eq!(finding.finding().period(), 1);
    assert_eq!(
        finding.amount_basis(),
        AmountBasis::Gross {
            usd_micros: 800_000_000
        }
    );
    assert_eq!(finding.coverage_class(), CoverageClass::Fresh);
    // Provenance is the finding's own: the adapter never invents one.
    assert_eq!(
        rec.finding_id(),
        identity_digest(CheckId::UnattachedVolume, &key, SOURCE)
    );
}

#[test]
fn non_volume_resource_is_unbound_and_preserves_current_volume_claim() {
    let volume = key();
    let instance = instance_key("i-1");
    let other_volume = key_for("vol-2");
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&volume, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&other_volume, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &volume, 1)
            .must("initial volume price")
            .amount()
            .must("priced")
            .as_str(),
        "800.00"
    );

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&instance, CheckId::UnattachedVolume, 2, 2_000),
        ),
        Err(Webs01IntakeError::UnsupportedResourceKind)
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &instance, 2),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &volume, 1)
            .must("rejecting another resource kind preserves this volume")
            .amount()
            .must("existing volume remains priced")
            .as_str(),
        "800.00"
    );

    assert_eq!(
        builder
            .section(UNATTACHED_SECTION)
            .must("the unrelated subject keeps the section current")
            .status(),
        SectionStatus::Complete
    );

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&other_volume, CheckId::UnattachedVolume, 2, 2_000),
        ),
        Ok(Webs01IntakeOutcome::Published),
        "a separate volume remains publishable after rejection"
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &other_volume, 2)
            .must("other subject remains current")
            .amount()
            .must("priced")
            .as_str(),
        "800.00"
    );
}

#[test]
fn non_volume_stale_iops_observation_preserves_unrelated_volume() {
    let volume = key();
    let instance = instance_key("i-2");
    let check = CheckId::DetachedStaleIops;
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&volume, check, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    assert_eq!(
        recommendation(&builder, check, &volume, 1)
            .must("initial stale-IOPS price")
            .amount()
            .must("priced")
            .as_str(),
        "5000.00"
    );
    let section = builder.section(STALE_IOPS_SECTION).must("current section");
    assert_eq!(section.findings().len(), 1);
    let finding = section.findings().first().must("one stale-IOPS finding");
    assert_eq!(finding.finding().rule_id(), STALE_IOPS_RULE_ID);
    assert_eq!(finding.finding().evidence_source(), SOURCE);
    assert_eq!(finding.finding().period(), 1);
    assert_eq!(
        finding.amount_basis(),
        AmountBasis::Gross {
            usd_micros: 5_000_000_000
        }
    );
    assert_eq!(finding.coverage_class(), CoverageClass::Fresh);
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&instance, check, 2, 2_000),
        ),
        Err(Webs01IntakeError::UnsupportedResourceKind)
    );
    assert_eq!(
        builder
            .section(STALE_IOPS_SECTION)
            .must("unrelated volume keeps its section current")
            .status(),
        SectionStatus::Complete
    );
    assert_eq!(
        recommendation(&builder, check, &volume, 1)
            .must("unrelated volume remains priced")
            .amount()
            .must("priced")
            .as_str(),
        "5000.00"
    );
    assert_eq!(
        recommendation(&builder, check, &instance, 2),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
}

#[test]
fn subject_key_is_stable_across_calls() {
    let key = key();
    let first = volume_subject_key(&key);
    let second = volume_subject_key(&key);
    assert_eq!(first, second);
}

#[test]
fn unattached_and_stale_iops_observations_are_isolated() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::DetachedStaleIops, 1, 1_000),
        )
        .is_ok()
    );
    let unattached = recommendation(&builder, CheckId::UnattachedVolume, &key, 1);
    let stale = recommendation(&builder, CheckId::DetachedStaleIops, &key, 1);
    assert_eq!(
        unattached
            .must("unattached priced")
            .amount()
            .must("priced")
            .as_str(),
        "800.00"
    );
    assert_eq!(
        stale.must("stale priced").amount().must("priced").as_str(),
        "5000.00"
    );
}

#[test]
fn replacement_preserves_other_subjects_and_retires_only_the_rejected_subject() {
    let first = key();
    let second = key_for("vol-2");
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&second, CheckId::UnattachedVolume, 2, 2_000),
        )
        .is_ok()
    );

    let section = builder.section(UNATTACHED_SECTION).must("shared section");
    assert_eq!(section.findings().len(), 2);
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &first, 1)
            .must("first subject remains current")
            .amount()
            .must("priced")
            .as_str(),
        "800.00"
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &second, 2)
            .must("second subject is current at its own period")
            .amount()
            .must("priced")
            .as_str(),
        "800.00"
    );

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Duplicate)
    );
    assert_eq!(
        builder
            .section(UNATTACHED_SECTION)
            .must("shared section")
            .findings()
            .len(),
        2,
        "replaying one identity must not duplicate or erase the other subject"
    );

    let rejected = Webs01Observation {
        evidence_source: b"",
        ..observation(&second, CheckId::UnattachedVolume, 3, 3_000)
    };
    assert!(record_volume_observation(&mut log, &mut builder, rejected).is_err());
    assert_eq!(
        builder
            .section(UNATTACHED_SECTION)
            .must("shared section")
            .findings()
            .len(),
        1
    );
    assert!(recommendation(&builder, CheckId::UnattachedVolume, &first, 1).is_ok());
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &second, 2),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
}

#[test]
fn valid_period_two_replacement_and_older_duplicate_keep_current() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 2, 2_000),
        )
        .is_ok()
    );

    let section = builder.section(UNATTACHED_SECTION).must("shared section");
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        section
            .findings()
            .first()
            .map(|finding| finding.finding().period()),
        Some(2)
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
    let current =
        recommendation(&builder, CheckId::UnattachedVolume, &key, 2).must("period two is current");
    assert_eq!(current.evidence_period(), 2);
    assert_eq!(current.amount().must("priced").as_str(), "800.00");

    let current_id = builder
        .section(UNATTACHED_SECTION)
        .must("shared section")
        .findings()
        .first()
        .map(|finding| finding.stable_id());
    let ledger_before = log.entries().to_vec();
    assert_eq!(ledger_before.len(), 2, "both periods remain in the ledger");
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Duplicate)
    );
    assert_eq!(log.entries(), ledger_before.as_slice());

    let section = builder.section(UNATTACHED_SECTION).must("shared section");
    assert_eq!(section.observed_at_ms(), 2_000);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        section
            .findings()
            .first()
            .map(|finding| finding.stable_id()),
        current_id
    );
    assert_eq!(
        section
            .findings()
            .first()
            .map(|finding| finding.finding().period()),
        Some(2)
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
    let current = recommendation(&builder, CheckId::UnattachedVolume, &key, 2)
        .must("period two remains current");
    assert_eq!(current.evidence_period(), 2);
    assert_eq!(current.amount().must("priced").as_str(), "800.00");
}

// ---- missing required evidence ----

#[test]
fn missing_iops_observation_records_no_claim() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let outcome = record_volume_observation(&mut log, &mut builder, {
        let mut missing = observation(&key, CheckId::DetachedStaleIops, 1, 1_000);
        missing.volume.provisioned_iops = None;
        missing
    });
    assert_eq!(outcome, Ok(Webs01IntakeOutcome::Published));
    assert_eq!(
        builder
            .section(STALE_IOPS_SECTION)
            .must("incomplete assessment is retained")
            .status(),
        SectionStatus::Partial
    );
    assert_eq!(
        recommendation(&builder, CheckId::DetachedStaleIops, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent),
        "missing required IOPS evidence is not known zero"
    );
}

// ---- invalid classification fails closed ----

#[test]
fn gp3_free_iops_baseline_is_known_zero_through_intake() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let mut baseline = observation(&key, CheckId::DetachedStaleIops, 1, 1_000);
    baseline.volume.volume_type = VolumeType::Gp3;
    baseline.volume.provisioned_gib = 0;
    baseline.volume.provisioned_iops = Some(3_000);
    baseline.volume.unattached_days = Some(0);

    assert_eq!(
        record_volume_observation(&mut log, &mut builder, baseline),
        Ok(Webs01IntakeOutcome::Published)
    );
    let section = builder
        .section(STALE_IOPS_SECTION)
        .must("known-zero section");
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.findings().len(), 1);
    let finding = section.findings().first().must("one stale-IOPS finding");
    assert_eq!(finding.finding().rule_id(), STALE_IOPS_RULE_ID);
    assert_eq!(finding.finding().evidence_source(), SOURCE);
    assert_eq!(finding.amount_basis(), AmountBasis::KnownZero);
    assert_eq!(finding.coverage_class(), CoverageClass::Fresh);
    assert_eq!(
        recommendation(&builder, CheckId::DetachedStaleIops, &key, 1),
        Err(Webs01ProjectionError::NoPricedAmount)
    );
}

#[test]
fn zero_savings_is_recorded_without_a_savings_claim() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let result = record_volume_observation(&mut log, &mut builder, {
        let mut zero = observation(&key, CheckId::UnattachedVolume, 1, 1_000);
        zero.volume.provisioned_gib = 0;
        zero
    });
    assert_eq!(result, Ok(Webs01IntakeOutcome::Published));
    assert_eq!(log.len(), 1, "the known no-waste outcome is recorded");
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::NoPricedAmount)
    );
}

// ---- duplicate case ----

#[test]
fn duplicate_observation_reports_duplicate_and_stays_current_for_each_id() {
    for (check, expected_amount, expected_micros) in [
        (CheckId::UnattachedVolume, "800.00", 800_000_000),
        (CheckId::DetachedStaleIops, "5000.00", 5_000_000_000),
    ] {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        let accepted = observation(&key, check, 1, 1_000);
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, accepted),
            Ok(Webs01IntakeOutcome::Published)
        );
        let entry_count = log.len();
        let replayed = record_volume_observation(&mut log, &mut builder, accepted);
        assert_eq!(replayed, Ok(Webs01IntakeOutcome::Duplicate));
        assert_eq!(
            log.len(),
            entry_count,
            "identical evidence adds no ledger entry"
        );
        let section = builder.section(section_id(check)).must("current section");
        assert_eq!(section.findings().len(), 1);
        let finding = section.findings().first().must("one current finding");
        let expected_rule_id = match check {
            CheckId::UnattachedVolume => UNATTACHED_RULE_ID,
            CheckId::DetachedStaleIops => STALE_IOPS_RULE_ID,
        };
        assert_eq!(finding.finding().rule_id(), expected_rule_id);
        assert_eq!(finding.finding().evidence_source(), SOURCE);
        assert_eq!(
            finding.amount_basis(),
            AmountBasis::Gross {
                usd_micros: expected_micros
            }
        );
        assert_eq!(
            recommendation(&builder, check, &key, 1)
                .must("the replay preserves the current priced finding")
                .amount()
                .must("priced")
                .as_str(),
            expected_amount
        );
    }
}

// ---- competing amounts fail closed ----

#[test]
fn competing_amount_is_rejected_by_the_ledger() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    let competing = Webs01Observation {
        volume: VolumeEvidence {
            provisioned_gib: 200,
            ..observation(&key, CheckId::UnattachedVolume, 1, 1_100).volume
        },
        ..observation(&key, CheckId::UnattachedVolume, 1, 1_100)
    };
    let result = record_volume_observation(&mut log, &mut builder, competing);
    assert!(
        matches!(
            result,
            Err(Webs01IntakeError::Fact(
                FactError::ConflictingObservation { .. }
            ))
        ),
        "competing amount must be rejected, got {result:?}"
    );
}

#[test]
fn unsupported_source_rejects_clears_current_price_and_valid_source_recovers() {
    for (check, expected_amount) in [
        (CheckId::UnattachedVolume, "800.00"),
        (CheckId::DetachedStaleIops, "5000.00"),
    ] {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 1, 1_000),),
            Ok(Webs01IntakeOutcome::Published)
        );
        assert_eq!(
            recommendation(&builder, check, &key, 1)
                .must("canonical source creates a price")
                .amount()
                .must("priced")
                .as_str(),
            expected_amount
        );
        let unsupported = Webs01Observation {
            evidence_source: b"ec2:DescribeVolumesSnapshot",
            ..observation(&key, check, 2, 2_000)
        };
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, unsupported),
            Err(Webs01IntakeError::UnsupportedEvidenceSource)
        );
        assert_eq!(
            log.len(),
            1,
            "unsupported provenance never enters the ledger"
        );
        assert_eq!(
            builder
                .section(section_id(check))
                .must("rejected source invalidates the prior section")
                .status(),
            SectionStatus::Unavailable
        );
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::SectionNotCurrent)
        );
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 3, 3_000),),
            Ok(Webs01IntakeOutcome::Published)
        );
        assert_eq!(
            recommendation(&builder, check, &key, 3)
                .must("canonical source recovers")
                .amount()
                .must("priced")
                .as_str(),
            expected_amount
        );
    }
}

// A missing observation interval is a published partial assessment, not a
// known-zero result; it removes any earlier current price.
#[test]
fn missing_interval_after_priced_observation_is_partial_and_unpriced() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 1, 1_000),)
                .is_ok()
        );

        let missing = Webs01Observation {
            volume: VolumeEvidence {
                unattached_days: None,
                ..observation(&key, check, 2, 2_000).volume
            },
            ..observation(&key, check, 2, 2_000)
        };
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, missing),
            Ok(Webs01IntakeOutcome::Published)
        );
        let current = builder
            .section(section_id(check))
            .must("partial assessment remains visible");
        assert_eq!(current.status(), SectionStatus::Partial);
        assert_eq!(current.findings().len(), 1);
        let finding = current.findings().first().must("missing-interval finding");
        let expected_rule_id = match check {
            CheckId::UnattachedVolume => UNATTACHED_RULE_ID,
            CheckId::DetachedStaleIops => STALE_IOPS_RULE_ID,
        };
        assert_eq!(finding.finding().rule_id(), expected_rule_id);
        assert_eq!(finding.finding().period(), 2);
        assert_eq!(finding.amount_basis(), AmountBasis::Absent);
        assert_eq!(finding.coverage_class(), CoverageClass::NoCoverage);
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::SectionNotCurrent)
        );
    }
}

// Unknown dependency scope is incomplete coverage, not a negative finding;
// its replacement cannot leave the earlier priced recommendation current.
#[test]
fn missing_dependency_scope_after_price_is_partial_and_unpriced_for_each_id() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 1, 1_000),)
                .is_ok()
        );

        let missing = Webs01Observation {
            volume: VolumeEvidence {
                scope: DependencyScope::Unknown,
                ..observation(&key, check, 2, 2_000).volume
            },
            ..observation(&key, check, 2, 2_000)
        };
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, missing),
            Ok(Webs01IntakeOutcome::Published)
        );
        let section = builder
            .section(section_id(check))
            .must("partial assessment remains visible");
        assert_eq!(section.status(), SectionStatus::Partial);
        assert_eq!(section.eligible_resources(), ResourceDenominator::Unknown);
        assert_eq!(section.expected_scopes(), ScopeDenominator::Unknown);
        assert_eq!(
            section
                .resource_coverage()
                .first()
                .map(|coverage| coverage.eligibility()),
            Some(Eligibility::Unknown)
        );
        assert_eq!(
            section
                .resource_coverage()
                .first()
                .map(|coverage| coverage.observed()),
            Some(false)
        );
        assert_eq!(section.findings().len(), 1);
        let finding = section.findings().first().must("missing-scope finding");
        let expected_rule_id = match check {
            CheckId::UnattachedVolume => UNATTACHED_RULE_ID,
            CheckId::DetachedStaleIops => STALE_IOPS_RULE_ID,
        };
        assert_eq!(finding.finding().rule_id(), expected_rule_id);
        assert_eq!(finding.finding().period(), 2);
        assert_eq!(finding.amount_basis(), AmountBasis::Absent);
        assert_eq!(finding.coverage_class(), CoverageClass::Partial);
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::SectionNotCurrent)
        );
    }
}

// ---- failed replacement then recovery ----

#[test]
fn failed_replacement_leaves_no_stale_current_price_for_each_id() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 1, 1_000),)
                .is_ok()
        );

        let stale = Webs01Observation {
            evidence_source: b"",
            ..observation(&key, check, 2, 2_000)
        };
        assert!(record_volume_observation(&mut log, &mut builder, stale).is_err());
        let section = builder
            .section(section_id(check))
            .must("section remains present");
        assert_eq!(section.status(), SectionStatus::Unavailable);
        assert!(
            section.findings().is_empty(),
            "rejected input publishes no finding"
        );
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::SectionNotCurrent)
        );
    }
}

#[test]
fn valid_observation_recovers_after_rejected_replacement_for_each_id() {
    for (check, expected_amount) in [
        (CheckId::UnattachedVolume, "800.00"),
        (CheckId::DetachedStaleIops, "5000.00"),
    ] {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 1, 1_000),)
                .is_ok()
        );
        let stale = Webs01Observation {
            evidence_source: b"",
            ..observation(&key, check, 2, 2_000)
        };
        assert!(record_volume_observation(&mut log, &mut builder, stale).is_err());
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::SectionNotCurrent)
        );
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 3, 3_000),),
            Ok(Webs01IntakeOutcome::Published)
        );
        let rec = recommendation(&builder, check, &key, 3).must("recovered");
        assert_eq!(rec.amount().must("priced").as_str(), expected_amount);
        assert_eq!(rec.evidence_period(), 3);
        assert_eq!(rec.finding_id(), identity_digest(check, &key, SOURCE));
    }
}

#[test]
fn duplicate_after_denial_and_builder_drop_stays_unavailable_until_valid_period_three() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let stale_id = builder
        .section(UNATTACHED_SECTION)
        .must("initial section")
        .findings()
        .first()
        .map(|finding| finding.stable_id());
    let malformed = Webs01Observation {
        evidence_source: b"",
        ..observation(&key, CheckId::UnattachedVolume, 2, 2_000)
    };
    assert!(record_volume_observation(&mut log, &mut builder, malformed).is_err());
    let ledger_before = log.entries().to_vec();
    {
        let section = builder.section(UNATTACHED_SECTION).must("denied section");
        assert_eq!(section.status(), SectionStatus::Unavailable);
        assert_eq!(section.observed_at_ms(), 2_000);
        assert!(section.findings().is_empty());
    }
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
    drop(builder);
    let mut builder = ViewBuilder::new();

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Duplicate)
    );
    assert_eq!(log.entries(), ledger_before.as_slice());
    assert!(builder.section(UNATTACHED_SECTION).is_none());
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 3, 3_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    assert_eq!(log.len(), 2, "periods one and three remain historical");
    assert!(log.entries().iter().any(|finding| finding.period() == 1));
    assert!(log.entries().iter().any(|finding| finding.period() == 3));
    assert!(log.entries().iter().all(|finding| finding.period() != 2));
    let section = builder
        .section(UNATTACHED_SECTION)
        .must("recovered section");
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.observed_at_ms(), 3_000);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        section
            .findings()
            .first()
            .map(|finding| finding.finding().period()),
        Some(3)
    );
    assert_eq!(
        section
            .findings()
            .first()
            .map(|finding| finding.stable_id()),
        stale_id,
        "the stable subject/source identity survives a newer period"
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 2),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
    let recovered =
        recommendation(&builder, CheckId::UnattachedVolume, &key, 3).must("period three recovers");
    assert_eq!(recovered.evidence_period(), 3);
    assert_eq!(recovered.amount().must("priced").as_str(), "800.00");
}

#[test]
fn duplicate_after_unrelated_success_does_not_resurrect_denied_subject() {
    let first = key();
    let second = key_for("vol-2");
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let malformed = Webs01Observation {
        evidence_source: b"",
        ..observation(&first, CheckId::UnattachedVolume, 2, 2_000)
    };
    assert!(record_volume_observation(&mut log, &mut builder, malformed).is_err());
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&second, CheckId::UnattachedVolume, 1, 500),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let ledger_before = log.entries().to_vec();

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Duplicate)
    );
    assert_eq!(log.entries(), ledger_before.as_slice());
    let section = builder
        .section(UNATTACHED_SECTION)
        .must("unrelated section");
    assert_eq!(section.observed_at_ms(), 500);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &first, 1),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
    assert!(recommendation(&builder, CheckId::UnattachedVolume, &second, 1).is_ok());

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&first, CheckId::UnattachedVolume, 3, 3_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let section = builder
        .section(UNATTACHED_SECTION)
        .must("recovered shared section");
    assert_eq!(section.findings().len(), 2);
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &first, 1),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
    let recovered = recommendation(&builder, CheckId::UnattachedVolume, &first, 3)
        .must("new valid period recovers denied subject");
    assert_eq!(recovered.evidence_period(), 3);
    assert!(recommendation(&builder, CheckId::UnattachedVolume, &second, 1).is_ok());
}

#[test]
fn duplicate_does_not_rebuild_missing_view_over_newer_adverse_ledger() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    let missing_rate = Webs01Observation {
        rates: ResolvedRates::from_usd_micros(None, None),
        ..observation(&key, CheckId::UnattachedVolume, 2, 2_000)
    };
    assert_eq!(
        record_volume_observation(&mut log, &mut builder, missing_rate),
        Ok(Webs01IntakeOutcome::Published)
    );
    let ledger_before = log.entries().to_vec();
    drop(builder);
    let mut recovered_builder = ViewBuilder::new();

    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut recovered_builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Duplicate)
    );
    assert_eq!(log.entries(), ledger_before.as_slice());
    assert!(recovered_builder.section(UNATTACHED_SECTION).is_none());
    assert_eq!(
        recommendation(&recovered_builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
}

// Missing rates are partial evidence, not a known zero. Replacing a current
// price with missing dependency data must clear the consumer projection.
#[test]
fn missing_rate_after_price_clears_the_current_recommendation() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 1, 1_000),)
                .is_ok()
        );

        let missing_rate = Webs01Observation {
            rates: match check {
                CheckId::UnattachedVolume => ResolvedRates::from_usd_micros(None, Some(1_000_000)),
                CheckId::DetachedStaleIops => ResolvedRates::from_usd_micros(Some(8_000_000), None),
            },
            ..observation(&key, check, 2, 2_000)
        };
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, missing_rate),
            Ok(Webs01IntakeOutcome::Published)
        );
        assert_eq!(
            builder
                .section(section_id(check))
                .must("partial assessment")
                .status(),
            SectionStatus::Partial
        );
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::SectionNotCurrent)
        );
    }
}

// Removing the IOPS field required by the stale-IOPS ID is unknown evidence,
// not a known zero, and must clear any earlier recommendation.
#[test]
fn missing_iops_after_price_clears_the_current_recommendation() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::DetachedStaleIops, 1, 1_000),
        )
        .is_ok()
    );

    let missing_iops = Webs01Observation {
        volume: VolumeEvidence {
            provisioned_iops: None,
            ..observation(&key, CheckId::DetachedStaleIops, 2, 2_000).volume
        },
        ..observation(&key, CheckId::DetachedStaleIops, 2, 2_000)
    };
    assert_eq!(
        record_volume_observation(&mut log, &mut builder, missing_iops),
        Ok(Webs01IntakeOutcome::Published)
    );
    let section = builder
        .section(STALE_IOPS_SECTION)
        .must("partial assessment is published");
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 1);
    let finding = section.findings().first().must("missing-IOPS finding");
    assert_eq!(finding.finding().rule_id(), STALE_IOPS_RULE_ID);
    assert_eq!(finding.finding().period(), 2);
    assert_eq!(finding.amount_basis(), AmountBasis::Absent);
    assert_eq!(finding.coverage_class(), CoverageClass::NoCoverage);
    assert_eq!(
        recommendation(&builder, CheckId::DetachedStaleIops, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
}

// An active volume is an explicit negative signal for both checks, never a match.
#[test]
fn active_counterexample_publishes_no_waste_finding_for_each_id() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 1, 1_000),),
            Ok(Webs01IntakeOutcome::Published)
        );
        assert_eq!(
            recommendation(&builder, check, &key, 1)
                .must("initial detached finding is priced")
                .amount()
                .must("priced")
                .as_str(),
            match check {
                CheckId::UnattachedVolume => "800.00",
                CheckId::DetachedStaleIops => "5000.00",
            }
        );

        let active = Webs01Observation {
            volume: VolumeEvidence {
                state: VolumeState::InUse,
                ..observation(&key, check, 2, 2_000).volume
            },
            ..observation(&key, check, 2, 2_000)
        };
        assert_eq!(
            record_volume_observation(&mut log, &mut builder, active),
            Ok(Webs01IntakeOutcome::Published)
        );
        assert_eq!(
            builder
                .section(section_id(check))
                .must("complete negative assessment replaces prior section")
                .status(),
            SectionStatus::Complete
        );
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::IdentityNotBound)
        );
        assert_eq!(
            recommendation(&builder, check, &key, 2),
            Err(Webs01ProjectionError::NoPricedAmount)
        );
        let active_section = builder.section(section_id(check)).must("active section");
        assert_eq!(
            active_section.findings().len(),
            1,
            "the replaced section carries one active result, not the old priced result"
        );
        let active_finding = active_section.findings().first().must("active finding");
        let expected_rule_id = match check {
            CheckId::UnattachedVolume => UNATTACHED_RULE_ID,
            CheckId::DetachedStaleIops => STALE_IOPS_RULE_ID,
        };
        assert_eq!(active_finding.finding().rule_id(), expected_rule_id);
        assert_eq!(active_finding.amount_basis(), AmountBasis::KnownZero);
        assert_eq!(active_finding.coverage_class(), CoverageClass::Fresh);
        assert_eq!(
            log.len(),
            2,
            "only the priced and active periods are recorded"
        );

        assert_eq!(
            record_volume_observation(&mut log, &mut builder, observation(&key, check, 3, 3_000),),
            Ok(Webs01IntakeOutcome::Published),
            "a valid interval can recover after an active counterexample"
        );
        assert_eq!(
            recommendation(&builder, check, &key, 3)
                .must("recovered valid interval is current")
                .amount()
                .must("recovered valid interval is priced")
                .as_str(),
            match check {
                CheckId::UnattachedVolume => "800.00",
                CheckId::DetachedStaleIops => "5000.00",
            }
        );
        assert_eq!(log.len(), 3, "recovery follows its adverse counterexample");
    }
}

// ---- missing case ----

#[test]
fn missing_section_yields_no_recommendation() {
    let builder = ViewBuilder::new();
    let key = key();
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
}

// ---- unsupported currency ----

#[test]
fn non_usd_currency_is_rejected_and_usd_projection_remains_available() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let identity = Webs01FindingIdentity {
        rule_id: UNATTACHED_RULE_ID,
        rule_version: RULE_VERSION,
        resource: &key,
        period: 1,
    };
    for currency in ["EUR", "usd"] {
        assert_eq!(
            current_savings_recommendation(
                &builder,
                &identity,
                UNATTACHED_SECTION,
                currency,
                BillingPeriod::Monthly,
            ),
            Err(Webs01ProjectionError::UnsupportedCurrency),
            "USD-micros must not be labeled as {currency}"
        );
    }
    let recovered = current_savings_recommendation(
        &builder,
        &identity,
        UNATTACHED_SECTION,
        "USD",
        BillingPeriod::Monthly,
    )
    .must("the valid USD projection remains available after rejected currencies");
    assert_eq!(recovered.amount().must("priced").as_str(), "800.00");
    assert_eq!(recovered.currency().as_str(), "USD");
    assert_eq!(recovered.evidence_period(), 1);
}

#[test]
fn monthly_classifier_amount_cannot_be_labeled_with_another_billing_period() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let identity = Webs01FindingIdentity {
        rule_id: UNATTACHED_RULE_ID,
        rule_version: RULE_VERSION,
        resource: &key,
        period: 1,
    };
    for period in [
        BillingPeriod::Hourly,
        BillingPeriod::Daily,
        BillingPeriod::Weekly,
        BillingPeriod::Quarterly,
        BillingPeriod::Annual,
    ] {
        assert_eq!(
            current_savings_recommendation(&builder, &identity, UNATTACHED_SECTION, "USD", period,),
            Err(Webs01ProjectionError::UnsupportedBillingPeriod),
            "monthly amount must not be mislabeled {period:?}"
        );
    }
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1)
            .must("monthly projection remains valid")
            .billing_period(),
        BillingPeriod::Monthly
    );
}

// ---- classification stays coherent with the adapter ----

#[test]
fn classified_priced_outcome_maps_to_a_gross_amount() {
    let rates = crate::rates_fixture();
    let classified = inventory_assessment::waste::webs01::classify(
        CheckId::UnattachedVolume,
        inventory_assessment::waste::webs01::VolumeEvidence {
            volume_type: inventory_assessment::waste::webs01::VolumeType::Gp3,
            state: inventory_assessment::waste::webs01::VolumeState::Available,
            provisioned_gib: 100,
            provisioned_iops: None,
            unattached_days: Some(7),
            retention_locked: false,
            scope: inventory_assessment::waste::webs01::DependencyScope::Ec2DescribeVolumes,
        },
        rates,
    );
    assert_eq!(
        classified,
        inventory_assessment::waste::webs01::Classification::Priced {
            monthly_savings: 800_000_000,
            remediation: Some(inventory_assessment::waste::webs01::Remediation::DeleteVolume),
        }
    );
}

#[test]
fn stale_iops_gp2_is_not_eligible_through_the_public_classifier() {
    use inventory_assessment::waste::webs01 as w;
    let classified = w::classify(
        w::CheckId::DetachedStaleIops,
        w::VolumeEvidence {
            volume_type: w::VolumeType::Gp2,
            state: w::VolumeState::Available,
            provisioned_gib: 100,
            provisioned_iops: Some(300),
            unattached_days: Some(14),
            retention_locked: false,
            scope: w::DependencyScope::Ec2DescribeVolumes,
        },
        rates_fixture(),
    );
    assert_eq!(classified, w::Classification::NotEligible);
}

#[test]
fn stale_iops_gp2_is_not_eligible_through_intake() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let gp2 = Webs01Observation {
        volume: VolumeEvidence {
            volume_type: VolumeType::Gp2,
            provisioned_iops: Some(300),
            ..observation(&key, CheckId::DetachedStaleIops, 1, 1_000).volume
        },
        ..observation(&key, CheckId::DetachedStaleIops, 1, 1_000)
    };
    assert_eq!(
        record_volume_observation(&mut log, &mut builder, gp2),
        Ok(Webs01IntakeOutcome::Published)
    );
    assert_eq!(
        builder.section(STALE_IOPS_SECTION).must("section").status(),
        SectionStatus::Complete
    );
    assert_eq!(
        recommendation(&builder, CheckId::DetachedStaleIops, &key, 1),
        Err(Webs01ProjectionError::NoPricedAmount)
    );
}

#[test]
fn exact_and_fractional_usd_amounts_reach_the_public_savings_csv() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_volume_observation(
            &mut log,
            &mut builder,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let rec = recommendation(&builder, CheckId::UnattachedVolume, &key, 1)
        .must("current exact-dollar claim");
    let view = builder.finish();
    let safe = share_view(&view, &RedactionPolicy::new(&[], &[], &[]).with_cost_consent())
        .must("priced assessment is share-safe with explicit cost consent");
    let input = rec.input().must("borrow input from owned projection");
    let csv = encode_savings_csv(&view, &safe, &[input]).must("encode exact-dollar savings");
    assert_eq!(
        csv,
        "account,amount,currency,period,coverage\r\n123456789012,800.00,USD,monthly,known\r\n"
    );

    let fractional_key = key_for("vol-fractional");
    let fractional_rates = ResolvedRates::from_usd_micros(Some(10_001), None);
    let mut fractional_log = FindingLog::new();
    let mut fractional_builder = ViewBuilder::new();
    let fractional_observation = Webs01Observation {
        rates: fractional_rates,
        ..observation(&fractional_key, CheckId::UnattachedVolume, 1, 1_000)
    };
    assert_eq!(
        record_volume_observation(
            &mut fractional_log,
            &mut fractional_builder,
            fractional_observation,
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let fractional = recommendation(
        &fractional_builder,
        CheckId::UnattachedVolume,
        &fractional_key,
        1,
    )
    .must("fractional-dollar claim");
    assert_eq!(
        fractional.amount().must("exact fractional USD").as_str(),
        "1.000100"
    );
    let fractional_view = fractional_builder.finish();
    let fractional_safe = share_view(
        &fractional_view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .must("fractional priced assessment is share-safe");
    let fractional_input = fractional.input().must("fractional borrowed input");
    let fractional_csv =
        encode_savings_csv(&fractional_view, &fractional_safe, &[fractional_input])
            .must("encode fractional-dollar savings");
    assert_eq!(
        fractional_csv,
        "account,amount,currency,period,coverage\r\n123456789012,1.000100,USD,monthly,known\r\n"
    );
}

#[test]
fn stale_iops_boundary_prices_nonzero_excess_through_public_csv() {
    let key = key();
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    let threshold = inventory_assessment::waste::webs01::stale_threshold(CheckId::DetachedStaleIops);
    let mut below_threshold = observation(&key, CheckId::DetachedStaleIops, 1, 1_000);
    below_threshold.volume.unattached_days = Some(threshold - 1);
    below_threshold.volume.provisioned_iops = Some(3_001);
    below_threshold.rates = ResolvedRates::from_usd_micros(None, Some(1_000_000));
    assert_eq!(
        record_volume_observation(&mut log, &mut builder, below_threshold),
        Ok(Webs01IntakeOutcome::Published)
    );
    assert_eq!(
        recommendation(&builder, CheckId::DetachedStaleIops, &key, 1),
        Err(Webs01ProjectionError::NoPricedAmount),
        "positive excess IOPS below the stale window is not priced"
    );

    let mut evidence = observation(&key, CheckId::DetachedStaleIops, 2, 2_000);
    evidence.volume.unattached_days = Some(threshold);
    evidence.volume.provisioned_iops = Some(3_001);
    evidence.rates = ResolvedRates::from_usd_micros(None, Some(1_000_000));
    assert_eq!(
        record_volume_observation(&mut log, &mut builder, evidence),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    let section = builder
        .section(STALE_IOPS_SECTION)
        .must("boundary current section");
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        section.findings().first().must("nonzero excess finding").amount_basis(),
        AmountBasis::Gross { usd_micros: 1_000_000 }
    );
    let rec = recommendation(&builder, CheckId::DetachedStaleIops, &key, 2)
        .must("threshold amount is priced");
    assert_eq!(rec.amount().must("boundary projected amount").as_str(), "1.00");
    let view = builder.finish();
    let safe = share_view(&view, &RedactionPolicy::new(&[], &[], &[]).with_cost_consent())
        .must("boundary assessment is share-safe");
    let input = rec.input().must("boundary borrowed input");
    let csv = encode_savings_csv(&view, &safe, &[input]).must("encode boundary savings");
    assert_eq!(
        csv,
        "account,amount,currency,period,coverage\r\n123456789012,1.00,USD,monthly,known\r\n"
    );
}

fn authoritative_fractional_rate_reaches_current_consumer_as_ten_usd() {
    use inventory_assessment::prices::p01::{Currency, Money, PriceDate, Rate, Unit};

    let key = key();
    let date = PriceDate::parse("2026-01-01").must("valid date");
    let rates = ResolvedRates::from_price_rates(
        Some(Rate::new(
            Money::new(1_000_010_000, Currency::USD),
            Unit::GBMonth,
            date,
        )),
        None,
    )
    .must("fractional authoritative USD storage rate");
    let observation = Webs01Observation {
        rates,
        ..observation(&key, CheckId::UnattachedVolume, 1, 1_000)
    };
    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_volume_observation(&mut log, &mut builder, observation),
        Ok(Webs01IntakeOutcome::Published)
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1)
            .must("current recommendation")
            .amount()
            .must("priced")
            .as_str(),
        "10.000100"
    );
}

#[test]
fn deterministic_batch_consumer_builds_share_safe_unpriced_report() {
    use inventory_assessment::waste::webs01::{Classification, NotAssessedReason};

    let unattached = key_for("vol-0123456789abcdef0");
    let stale_iops = key_for("vol-0123456789abcdef1");
    let no_price = ResolvedRates::from_usd_micros(None, None);
    let unattached_evidence = observation(&unattached, CheckId::UnattachedVolume, 7, 7_000);
    let stale_evidence = observation(&stale_iops, CheckId::DetachedStaleIops, 14, 14_000);
    let batch = [
        ("vol-0123456789abcdef0", unattached_evidence.volume),
        ("vol-0123456789abcdef1", stale_evidence.volume),
    ];
    let assessments = inventory_assessment::waste::webs01::assess_ebs(&batch, no_price)
        .must("bounded deterministic fixture batch");
    assert_eq!(assessments.len(), 4);
    assert_eq!(
        assessments
            .first()
            .map(|item| (item.check, item.subject, item.classification)),
        Some((
            CheckId::UnattachedVolume,
            "vol-0123456789abcdef0",
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
        ))
    );
    assert_eq!(
        assessments
            .get(1)
            .map(|item| (item.check, item.subject, item.classification)),
        Some((
            CheckId::DetachedStaleIops,
            "vol-0123456789abcdef0",
            Classification::NotAssessed(NotAssessedReason::MissingProvisionedIops),
        ))
    );
    assert_eq!(
        assessments
            .get(2)
            .map(|item| (item.check, item.subject, item.classification)),
        Some((
            CheckId::UnattachedVolume,
            "vol-0123456789abcdef1",
            Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
        ))
    );
    assert_eq!(
        assessments
            .get(3)
            .map(|item| (item.check, item.subject, item.classification)),
        Some((
            CheckId::DetachedStaleIops,
            "vol-0123456789abcdef1",
            Classification::NotAssessed(NotAssessedReason::MissingIopsRate),
        ))
    );

    let mut log = FindingLog::new();
    let mut builder = ViewBuilder::new();
    for (base, subject, observed_at_ms) in [
        (unattached_evidence, &unattached, 7_000),
        (stale_evidence, &stale_iops, 14_000),
    ] {
        for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
            let observation = Webs01Observation {
                check,
                resource: subject,
                rates: no_price,
                ..base
            };
            assert_eq!(
                record_volume_observation(
                    &mut log,
                    &mut builder,
                    Webs01Observation {
                        observed_at_ms,
                        ..observation
                    }
                ),
                Ok(Webs01IntakeOutcome::Published)
            );
        }
    }
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let safe = share_view(&view, &policy).must("actual no-price report is share-safe");
    let findings: Vec<_> = safe.findings().collect();
    assert_eq!(findings.len(), 4);
    assert!(
        findings
            .iter()
            .all(|finding| finding.amount_basis() == Some("absent"))
    );
    assert_eq!(
        findings
            .iter()
            .filter(|finding| {
                finding.rule_id().and_then(serde_json::Value::as_str)
                    == Some("webs01.unattached_volume")
            })
            .count(),
        2
    );
    assert_eq!(
        findings
            .iter()
            .filter(|finding| {
                finding.rule_id().and_then(serde_json::Value::as_str)
                    == Some("webs01.detached_stale_iops")
            })
            .count(),
        2
    );
    assert!(view.findings().all(|finding| !matches!(
        finding.finding().envelope().amount_basis(),
        inventory_assessment::evidence::fact::AmountBasis::Gross { .. }
    )));
    let report = encode_savings_csv(&view, &safe, &[])
        .must("consumer builds a no-savings report, not an invented priced row");
    assert!(report.ends_with("\r\n"));
    assert!(!report.contains("vol-0123456789abcdef0"));
    assert!(!report.contains("vol-0123456789abcdef1"));
}

fn rates_fixture() -> inventory_assessment::waste::webs01::ResolvedRates {
    inventory_assessment::waste::webs01::ResolvedRates::from_usd_micros(
        Some(8_000_000),
        Some(1_000_000),
    )
}

#[cfg(test)]
fn identity_digest(
    check: CheckId,
    key: &ResourceKey,
    source: &[u8],
) -> inventory_assessment::evidence::fact::StableId {
    let rule_id = match check {
        CheckId::UnattachedVolume => UNATTACHED_RULE_ID,
        CheckId::DetachedStaleIops => STALE_IOPS_RULE_ID,
    };
    let identity = Webs01FindingIdentity {
        rule_id,
        rule_version: RULE_VERSION,
        resource: key,
        period: 1,
    };
    let digest = identity.stable_digest_of(source).must("bounded fields");
    inventory_assessment::evidence::fact::StableId::from_bytes(digest)
}
