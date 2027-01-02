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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceReference, FactError, FindingLog, NextAction,
};
use inventory_assessment::evidence::view::{
    ResourceDenominator, ScopeDenominator, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::{Currency, DecimalScaled, Money, PriceDate, Rate, Unit};
use inventory_assessment::report::csv::savings::{BillingPeriod, encode_savings_csv};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::webs01::intake::*;
use inventory_assessment::waste::webs01::{
    CheckId, DependencyScope, ResolvedRates, VolumeEvidence, VolumeState, VolumeType,
};
use inventory_core::inventory::ResourceKey;

const SOURCE: &[u8] = b"ec2:DescribeVolumes";
const UNATTACHED_SECTION: &str = "ebs.unattached_volume.current";
const STALE_IOPS_SECTION: &str = "ebs.detached_stale_provisioned_iops.current";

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

fn evidence_reference(check: CheckId) -> EvidenceReference {
    match check {
        CheckId::UnattachedVolume => EvidenceReference::from_bytes([9u8; 32]),
        CheckId::DetachedStaleIops => EvidenceReference::from_bytes([10u8; 32]),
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

fn observation_with_retention(
    resource: &ResourceKey,
    check: CheckId,
    period: u64,
    observed_at_ms: u64,
    retention_locked: bool,
) -> Webs01Observation<'_> {
    let mut observation = observation(resource, check, period, observed_at_ms);
    observation.volume.retention_locked = retention_locked;
    observation
}

fn test_rate(amount: &str, unit: Unit) -> Rate {
    Rate::new(
        Money::new(
            DecimalScaled::parse(amount)
                .must("rate amount")
                .scaled_units(),
            Currency::USD,
        ),
        unit,
        PriceDate::parse("2026-01-01").must("rate date"),
    )
}

fn rates_without_prices() -> ResolvedRates {
    ResolvedRates::from_price_rates(None, None).must("missing rates are valid")
}

fn rates_with_iops_only() -> ResolvedRates {
    ResolvedRates::from_price_rates(None, Some(test_rate("1", Unit::MonthlyIOPS)))
        .must("IOPS-only rates are valid")
}

fn rates_with_storage_only() -> ResolvedRates {
    ResolvedRates::from_price_rates(Some(test_rate("8", Unit::GBMonth)), None)
        .must("storage-only rates are valid")
}

fn rates_with_inexact_storage() -> ResolvedRates {
    ResolvedRates::from_price_rates(Some(test_rate("0.10001", Unit::GBMonth)), None)
        .must("inexact USD-micros rates are valid until checked against precision")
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
            unattached_days: Some(31),
            retention_locked: false,
            scope: DependencyScope::Ec2DescribeVolumes,
        },
        CheckId::DetachedStaleIops => VolumeEvidence {
            volume_type: VolumeType::Io2,
            state: VolumeState::Available,
            provisioned_gib: 100,
            provisioned_iops: Some(5000),
            unattached_days: Some(31),
            retention_locked: false,
            scope: DependencyScope::Ec2DescribeVolumes,
        },
    };
    Webs01Observation {
        check,
        resource,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(check),
        period,
        observed_at_ms,
        volume,
        rates: ResolvedRates::from_price_rates(
            Some(test_rate("8", Unit::GBMonth)),
            Some(test_rate("1", Unit::MonthlyIOPS)),
        )
        .must("valid rates"),
    }
}

fn record_observation<'a>(
    log: &mut FindingLog,
    publications: &mut Vec<Webs01Publication<'a>>,
    observation: Webs01Observation<'a>,
) -> Result<Webs01IntakeOutcome, Webs01IntakeError> {
    let (publication, result) = record_volume_observation(log, observation);
    publications.push(publication);
    result
}

fn publish_observations<'a>(
    log: &'a FindingLog,
    builder: &mut ViewBuilder<'a>,
    publications: &[Webs01Publication<'a>],
) -> Result<(), Webs01IntakeError> {
    publish_volume_sections(log, builder, publications)
}
fn identity(check: CheckId, key: &ResourceKey, period: u64) -> Webs01FindingIdentity<'_> {
    let rule_id = match check {
        CheckId::UnattachedVolume => UNATTACHED_RULE_ID,
        CheckId::DetachedStaleIops => STALE_IOPS_RULE_ID,
    };
    Webs01FindingIdentity {
        rule_id,
        rule_version: RULE_VERSION,
        resource: key,
        period,
    }
}

fn recommendation<'a>(
    builder: &ViewBuilder<'a>,
    check: CheckId,
    key: &ResourceKey,
    period: u64,
) -> Result<Webs01SavingsRecommendation<'a>, Webs01ProjectionError> {
    current_savings_recommendation(
        builder,
        &identity(check, key, period),
        section_id(check),
        "USD",
        BillingPeriod::Monthly,
    )
}

#[test]
fn priced_unattached_observation_publishes_and_projects() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    let outcome = record_observation(
        &mut log,
        &mut publications,
        observation(&key, CheckId::UnattachedVolume, 1, 1_000),
    );
    publish_observations(&log, &mut builder, &publications).must("publish batch");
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
    assert_eq!(
        finding.finding().selected_provenance().evidence_reference(),
        evidence_reference(CheckId::UnattachedVolume)
    );
    assert_eq!(finding.finding().period(), 1);
    assert_eq!(
        finding.amount_basis(),
        AmountBasis::Gross {
            usd_micros: 800_000_000
        }
    );
    assert_eq!(finding.coverage_class(), CoverageClass::Fresh);
    assert_eq!(
        rec.finding_id().as_bytes(),
        &identity_digest(CheckId::UnattachedVolume, &key, SOURCE)
    );
}

#[test]
fn non_volume_resource_is_rejected_without_erasing_other_findings() {
    let volume = key();
    let instance = instance_key("i-1");
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();

    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&volume, CheckId::UnattachedVolume, 1, 1_000),
        )
        .must("record volume observation"),
        Webs01IntakeOutcome::Published
    );
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&instance, CheckId::UnattachedVolume, 2, 2_000),
        ),
        Err(Webs01IntakeError::UnsupportedResourceKind)
    );
    publish_observations(&log, &mut builder, &publications).must("publish valid volume only");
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
            .must("current section")
            .status(),
        SectionStatus::Complete
    );
}

#[test]
fn non_volume_stale_iops_observation_is_rejected_without_erasing_findings() {
    let volume = key();
    let instance = instance_key("i-2");
    let check = CheckId::DetachedStaleIops;
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();

    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&volume, check, 1, 1_000),
        )
        .must("record volume observation"),
        Webs01IntakeOutcome::Published
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish volume before first projection");
    assert_eq!(
        recommendation(&builder, check, &volume, 1)
            .must("initial stale-IOPS price")
            .amount()
            .must("priced")
            .as_str(),
        "5000.00"
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish valid volume before projection");
    let section = builder.section(STALE_IOPS_SECTION).must("current section");
    assert_eq!(section.findings().len(), 1);
    let finding = section.findings().first().must("one stale-IOPS finding");
    assert_eq!(finding.finding().rule_id(), STALE_IOPS_RULE_ID);
    assert_eq!(finding.finding().evidence_source(), SOURCE);
    assert_eq!(
        finding.finding().selected_provenance().evidence_reference(),
        evidence_reference(CheckId::DetachedStaleIops)
    );
    assert_eq!(finding.finding().period(), 1);
    assert_eq!(
        finding.amount_basis(),
        AmountBasis::Gross {
            usd_micros: 5_000_000_000
        }
    );
    assert_eq!(finding.coverage_class(), CoverageClass::Fresh);
    drop(builder);
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&instance, check, 2, 2_000),
        ),
        Err(Webs01IntakeError::UnsupportedResourceKind)
    );
    let mut builder = ViewBuilder::new();
    publish_observations(&log, &mut builder, &publications)
        .must("publish the valid volume after recording both observations");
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
fn retained_observations_are_protected_exclusions_and_recovery_reaches_public_csv_for_each_policy()
{
    for (check, expected_amount) in [
        (CheckId::UnattachedVolume, "800.00"),
        (CheckId::DetachedStaleIops, "5000.00"),
    ] {
        let key = key();
        let mut log = FindingLog::new();
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        assert_eq!(
            record_observation(
                &mut log,
                &mut publications,
                observation_with_retention(&key, check, 1, 1_000, true),
            ),
            Ok(Webs01IntakeOutcome::Published)
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish retained observation");
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::NoPricedAmount),
            "a retention-locked volume carries no savings claim"
        );
        let protected_view = builder.finish();
        let protected_finding = protected_view
            .section(section_id(check))
            .and_then(|section| section.findings().first())
            .must("retained finding remains in the public section");
        assert_eq!(protected_finding.finding().period(), 1);
        assert_eq!(protected_finding.amount_basis(), AmountBasis::KnownZero);
        let protected_safe = share_view(
            &protected_view,
            &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        )
        .must("retained finding is share-safe");
        let protected_csv = encode_savings_csv(&protected_view, &protected_safe, &[])
            .must("encode retained assessment");
        assert_eq!(protected_csv, "account,amount,currency,period,coverage\r\n");

        let mut recovery_log = FindingLog::new();
        let mut recovery_publications = Vec::new();
        let mut recovery_builder = ViewBuilder::new();
        assert_eq!(
            record_observation(
                &mut recovery_log,
                &mut recovery_publications,
                observation_with_retention(&key, check, 1, 1_000, true),
            ),
            Ok(Webs01IntakeOutcome::Published)
        );
        assert_eq!(
            record_observation(
                &mut recovery_log,
                &mut recovery_publications,
                observation_with_retention(&key, check, 2, 2_000, false),
            ),
            Ok(Webs01IntakeOutcome::Replaced)
        );
        publish_observations(&recovery_log, &mut recovery_builder, &recovery_publications)
            .must("publish recovered observations");
        assert_eq!(
            recommendation(&recovery_builder, check, &key, 2)
                .must("unlocked valid evidence recovers current recommendation")
                .evidence_period(),
            2
        );
        let recovered = recommendation(&recovery_builder, check, &key, 2)
            .must("recovered current recommendation");
        assert_eq!(
            recovered.amount().must("recovered eligible claim").as_str(),
            expected_amount
        );
        let recovery_view = recovery_builder.finish();
        let recovered_finding = recovery_view
            .section(section_id(check))
            .and_then(|section| section.findings().first())
            .must("recovered finding is current in the public section");
        assert_eq!(recovered_finding.finding().period(), 2);
        assert_eq!(recovered_finding.next_action(), NextAction::Assess);
        let recovery_safe = share_view(
            &recovery_view,
            &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        )
        .must("recovered claim is share-safe");
        let recovery_input = recovered.input().must("borrow recovered report input");
        let recovery_csv = encode_savings_csv(&recovery_view, &recovery_safe, &[recovery_input])
            .must("encode recovered assessment");
        assert_eq!(
            recovery_csv,
            format!(
                "account,amount,currency,period,coverage\r\n123456789012,{expected_amount},USD,monthly,known\r\n"
            )
        );
    }
}

#[test]
fn mixed_account_or_region_scope_is_rejected_with_a_typed_error() {
    let first = key_for("vol-shared-id");
    let second = resource_key(
        "210987654321",
        "us-west-2",
        "AWS::EC2::Volume",
        "vol-shared-id",
    )
    .must("same local id under distinct account/region scope");

    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&second, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    assert_eq!(
        publish_observations(&log, &mut builder, &publications),
        Err(Webs01IntakeError::MixedResourceScope)
    );
    assert!(builder.section(UNATTACHED_SECTION).is_none());
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &first, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
    let view = builder.finish();
    assert!(view.section(UNATTACHED_SECTION).is_none());
}

#[test]
fn unattached_and_stale_iops_observations_are_isolated() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    assert!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::DetachedStaleIops, 1, 1_000),
        )
        .is_ok()
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish both checks before projection");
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
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    assert!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&second, CheckId::UnattachedVolume, 2, 2_000),
        )
        .is_ok()
    );
    publish_observations(&log, &mut builder, &publications).must("publish both current subjects");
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
    drop(builder);

    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Duplicate)
    );
    let rejected = Webs01Observation {
        evidence_source: b"",
        ..observation(&second, CheckId::UnattachedVolume, 3, 3_000)
    };
    assert!(record_observation(&mut log, &mut publications, rejected).is_err());
    let mut builder = ViewBuilder::new();
    publish_observations(&log, &mut builder, &publications)
        .must("publish duplicate and rejected updates");
    let section = builder.section(UNATTACHED_SECTION).must("shared section");
    assert_eq!(
        section.findings().len(),
        1,
        "replaying one identity must not duplicate or erase the other subject"
    );
    recommendation(&builder, CheckId::UnattachedVolume, &first, 1)
        .must("first subject stays current");
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &second, 2),
        Err(Webs01ProjectionError::IdentityNotBound)
    );
}

#[test]
fn valid_period_two_replacement_and_older_duplicate_keep_current() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    assert!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 2, 2_000),
        )
        .is_ok()
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish both replacement observations");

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
    drop(builder);
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Duplicate)
    );
    assert_eq!(log.entries(), ledger_before.as_slice());
    let mut builder = ViewBuilder::new();
    publish_observations(&log, &mut builder, &publications).must("publish duplicate replay");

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

#[test]
fn missing_iops_observation_records_no_claim() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    let outcome = record_observation(&mut log, &mut publications, {
        let mut missing = observation(&key, CheckId::DetachedStaleIops, 1, 1_000);
        missing.volume.provisioned_iops = None;
        missing
    });
    assert_eq!(outcome, Ok(Webs01IntakeOutcome::Published));
    publish_observations(&log, &mut builder, &publications)
        .must("publish missing-IOPS observation");
    assert!(builder.section(STALE_IOPS_SECTION).is_some());
    assert_eq!(
        builder
            .section(STALE_IOPS_SECTION)
            .must("missing IOPS assessment")
            .status(),
        SectionStatus::Partial
    );
    assert_eq!(
        recommendation(&builder, CheckId::DetachedStaleIops, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent),
        "missing required IOPS evidence cannot establish a finding"
    );
}

#[test]
fn gp3_provisioned_iops_at_31_days_never_produces_a_stale_iops_finding_through_intake() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    let mut gp3_at_31 = observation(&key, CheckId::DetachedStaleIops, 1, 1_000);
    gp3_at_31.volume.volume_type = VolumeType::Gp3;
    gp3_at_31.volume.provisioned_gib = 0;
    gp3_at_31.volume.provisioned_iops = Some(4_000);
    gp3_at_31.volume.unattached_days = Some(31);

    assert_eq!(
        record_observation(&mut log, &mut publications, gp3_at_31),
        Ok(Webs01IntakeOutcome::Published)
    );
    let mut at_30 = observation(&key, CheckId::DetachedStaleIops, 2, 1_001);
    at_30.volume.volume_type = VolumeType::Io2;
    at_30.volume.provisioned_gib = 0;
    at_30.volume.provisioned_iops = Some(4_000);
    at_30.volume.unattached_days = Some(30);
    let mut at_31 = observation(&key, CheckId::DetachedStaleIops, 4, 1_003);
    at_31.volume.volume_type = VolumeType::Io2;
    at_31.volume.provisioned_gib = 0;
    at_31.volume.provisioned_iops = Some(4_000);
    at_31.volume.unattached_days = Some(31);
    assert_eq!(
        record_observation(&mut log, &mut publications, at_30),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    assert_eq!(
        record_observation(&mut log, &mut publications, at_31),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish stale IOPS boundary observations");
    assert!(builder.section(STALE_IOPS_SECTION).is_some());
    assert_eq!(
        builder
            .section(STALE_IOPS_SECTION)
            .must("stale IOPS assessment")
            .status(),
        SectionStatus::Complete
    );
    for superseded in [1, 2, 3] {
        assert_eq!(
            recommendation(&builder, CheckId::DetachedStaleIops, &key, superseded),
            Err(Webs01ProjectionError::IdentityNotBound),
            "only the latest period is bound in the current section"
        );
    }
    let current = recommendation(&builder, CheckId::DetachedStaleIops, &key, 4)
        .must("period four crosses the stale threshold on io2");
    assert_eq!(current.amount().must("priced").as_str(), "4000.00");
}

#[test]
fn unknown_volume_type_is_not_assessed_for_both_checks() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    let mut unattached_observation = observation(&key, CheckId::UnattachedVolume, 1, 1_000);
    unattached_observation.volume.volume_type = VolumeType::Unknown;
    unattached_observation.volume.unattached_days = Some(31);
    assert_eq!(
        record_observation(&mut log, &mut publications, unattached_observation),
        Ok(Webs01IntakeOutcome::Published)
    );
    let mut stale_iops_observation = observation(&key, CheckId::DetachedStaleIops, 2, 2_000);
    stale_iops_observation.volume.volume_type = VolumeType::Unknown;
    stale_iops_observation.volume.unattached_days = Some(31);
    assert_eq!(
        record_observation(&mut log, &mut publications, stale_iops_observation),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications).must("publish unknown type outcomes");
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
    assert_eq!(
        recommendation(&builder, CheckId::DetachedStaleIops, &key, 2),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
}

#[test]
fn zero_savings_does_not_create_a_finding_or_savings_claim() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    let result = record_observation(&mut log, &mut publications, {
        let mut zero = observation(&key, CheckId::UnattachedVolume, 1, 1_000);
        zero.volume.provisioned_gib = 0;
        zero
    });
    assert_eq!(result, Ok(Webs01IntakeOutcome::Published));
    publish_observations(&log, &mut builder, &publications).must("publish zero-saving outcome");
    assert_eq!(log.len(), 1);
    assert!(
        log.entries()
            .iter()
            .all(|finding| finding.envelope().amount_basis() == AmountBasis::KnownZero)
    );
    assert!(builder.section(UNATTACHED_SECTION).is_some());
    assert_eq!(
        builder
            .section(UNATTACHED_SECTION)
            .must("known-zero unattached assessment")
            .status(),
        SectionStatus::Complete
    );
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::NoPricedAmount)
    );
}

#[test]
fn duplicate_observation_reports_duplicate_and_stays_current_for_each_id() {
    for (check, expected_amount, expected_micros) in [
        (CheckId::UnattachedVolume, "800.00", 800_000_000),
        (CheckId::UnattachedVolume, "800.00", 800_000_000),
        (CheckId::DetachedStaleIops, "5000.00", 5_000_000_000),
    ] {
        let key = key();
        let mut log = FindingLog::new();
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        let accepted = observation(&key, check, 1, 1_000);
        assert_eq!(
            record_observation(&mut log, &mut publications, accepted),
            Ok(Webs01IntakeOutcome::Published)
        );
        let entry_count = log.len();
        let replayed = record_observation(&mut log, &mut publications, accepted);
        assert_eq!(replayed, Ok(Webs01IntakeOutcome::Duplicate));
        publish_observations(&log, &mut builder, &publications).must("publish duplicate batch");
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

#[test]
fn competing_amount_is_rejected_by_the_ledger() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    assert!(
        record_observation(
            &mut log,
            &mut publications,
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
    let result = record_observation(&mut log, &mut publications, competing);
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
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        assert_eq!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 1, 1_000),
            ),
            Ok(Webs01IntakeOutcome::Published)
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish canonical source before projection");
        assert_eq!(
            recommendation(&builder, check, &key, 1)
                .must("canonical source creates a price")
                .amount()
                .must("priced")
                .as_str(),
            expected_amount
        );
        drop(builder);
        let mut builder = ViewBuilder::new();
        let unsupported = Webs01Observation {
            evidence_source: b"ec2:DescribeVolumesSnapshot",
            ..observation(&key, check, 2, 2_000)
        };
        assert_eq!(
            record_observation(&mut log, &mut publications, unsupported),
            Err(Webs01IntakeError::UnsupportedEvidenceSource)
        );
        assert_eq!(
            log.len(),
            1,
            "unsupported provenance never enters the ledger"
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish rejection invalidation");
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
        drop(builder);
        let mut builder = ViewBuilder::new();
        assert_eq!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 3, 3_000),
            ),
            Ok(Webs01IntakeOutcome::Replaced)
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish accepted and recovery observations");
        let rec = recommendation(&builder, check, &key, 3).must("canonical source recovers");
        assert_eq!(rec.amount().must("priced").as_str(), expected_amount);
    }
}

#[test]
fn missing_interval_after_priced_observation_is_partial_and_unpriced() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 1, 1_000),
            )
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
            record_observation(&mut log, &mut publications, missing),
            Ok(Webs01IntakeOutcome::Replaced)
        );
        publish_observations(&log, &mut builder, &publications).must("publish partial interval");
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

#[test]
fn missing_dependency_scope_after_price_is_partial_and_unpriced_for_each_id() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 1, 1_000),
            )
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
            record_observation(&mut log, &mut publications, missing),
            Ok(Webs01IntakeOutcome::Replaced)
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish partial dependency-scope evidence");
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
        assert_eq!(
            finding.amount_basis(),
            AmountBasis::Incremental { usd_micros: 0 }
        );
        assert_eq!(finding.coverage_class(), CoverageClass::Partial);
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::SectionNotCurrent)
        );
    }
}

#[test]
fn failed_replacement_leaves_no_stale_current_price_for_each_id() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 1, 1_000),
            )
            .is_ok()
        );

        let stale = Webs01Observation {
            evidence_source: b"",
            ..observation(&key, check, 2, 2_000)
        };
        assert!(record_observation(&mut log, &mut publications, stale).is_err());
        publish_observations(&log, &mut builder, &publications)
            .must("publish invalidated replacement");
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
fn missing_iops_after_priced_replacement_recovers_without_stale_result() {
    let check = CheckId::DetachedStaleIops;
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, check, 1, 1_000)
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let missing_iops = Webs01Observation {
        volume: VolumeEvidence {
            provisioned_iops: None,
            ..observation(&key, check, 2, 2_000).volume
        },
        ..observation(&key, check, 2, 2_000)
    };
    assert_eq!(
        record_observation(&mut log, &mut publications, missing_iops),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish missing-IOPS replacement");
    let section = builder
        .section(section_id(check))
        .must("partial replacement is current");
    assert_eq!(section.status(), SectionStatus::Partial);
    let finding = section
        .findings()
        .first()
        .must("missing IOPS evidence remains");
    assert_eq!(finding.amount_basis(), AmountBasis::Absent);
    assert_eq!(finding.coverage_class(), CoverageClass::NoCoverage);
    assert_eq!(
        recommendation(&builder, check, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
    drop(builder);
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, check, 3, 3_000)
        ),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    publish_observations(&log, &mut builder, &publications).must("publish recovery");
    let recovered = recommendation(&builder, check, &key, 3).must("current recovery");
    assert_eq!(
        recovered.amount().must("priced recovery").as_str(),
        "5000.00"
    );
    assert_eq!(recovered.evidence_period(), 3);
}

#[test]
fn valid_observation_recovers_after_rejected_replacement_for_each_id() {
    for (check, expected_amount) in [
        (CheckId::UnattachedVolume, "800.00"),
        (CheckId::DetachedStaleIops, "5000.00"),
    ] {
        let key = key();
        let mut log = FindingLog::new();
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 1, 1_000),
            )
            .is_ok()
        );
        let stale = Webs01Observation {
            evidence_source: b"",
            ..observation(&key, check, 2, 2_000)
        };
        assert!(record_observation(&mut log, &mut publications, stale).is_err());
        let accepted_publications = publications.get(..1).must("accepted publication");
        publish_observations(&log, &mut builder, accepted_publications)
            .must("publish prior observation");
        let prior =
            recommendation(&builder, check, &key, 1).must("historical accepted recommendation");
        assert_eq!(
            prior.amount().must("initial amount").as_str(),
            expected_amount
        );
        let prior_input = prior.input().must("borrow accepted savings recommendation");
        publish_observations(&log, &mut builder, &publications)
            .must("publish rejected replacement state");
        assert_eq!(
            recommendation(&builder, check, &key, 1),
            Err(Webs01ProjectionError::SectionNotCurrent)
        );
        let rejected_view = builder.finish();
        let rejected_safe = share_view(
            &rejected_view,
            &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        )
        .must("share rejection and retired assessment");
        let rejected_csv = encode_savings_csv(&rejected_view, &rejected_safe, &[prior_input])
            .must("encode retired priced recommendation");
        assert_eq!(
            rejected_csv,
            "account,amount,currency,period,coverage\r\n123456789012,,USD,monthly,unknown\r\n"
        );

        let mut recovery_log = FindingLog::new();
        let mut recovery_publications = Vec::new();
        let mut recovery_builder = ViewBuilder::new();
        assert_eq!(
            record_observation(
                &mut recovery_log,
                &mut recovery_publications,
                observation(&key, check, 3, 3_000),
            ),
            Ok(Webs01IntakeOutcome::Published)
        );
        publish_observations(&recovery_log, &mut recovery_builder, &recovery_publications)
            .must("publish recovery observation");
        let rec = recommendation(&recovery_builder, check, &key, 3).must("recovered");
        assert_eq!(rec.amount().must("priced").as_str(), expected_amount);
        assert_eq!(rec.evidence_period(), 3);
        assert_eq!(
            rec.finding_id().as_bytes(),
            &identity_digest(check, &key, SOURCE)
        );
        let recovery_input = rec.input().must("borrow recovered report input");

        let recovery_view = recovery_builder.finish();
        let recovered_finding = recovery_view
            .section(section_id(check))
            .and_then(|section| section.findings().first())
            .must("recovered finding is current in the public section");
        assert_eq!(recovered_finding.finding().period(), 3);
        let recovery_safe = share_view(
            &recovery_view,
            &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        )
        .must("share recovered assessment with explicit cost consent");
        let recovery_csv = encode_savings_csv(&recovery_view, &recovery_safe, &[recovery_input])
            .must("encode current recovery");
        assert_eq!(
            recovery_csv,
            format!(
                "account,amount,currency,period,coverage\r\n123456789012,{expected_amount},USD,monthly,known\r\n"
            )
        );
    }
}

#[test]
fn duplicate_after_denial_and_builder_drop_stays_unavailable_until_valid_period_three() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications).must("publish initial section");
    drop(builder);
    let mut builder = ViewBuilder::new();
    publish_observations(&log, &mut builder, &publications).must("publish initial section");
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
    drop(builder);
    assert!(record_observation(&mut log, &mut publications, malformed).is_err());
    let ledger_before = log.entries().to_vec();
    let mut builder = ViewBuilder::new();
    publish_observations(&log, &mut builder, &publications).must("publish denied section");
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
        record_observation(
            &mut log,
            &mut publications,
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
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 3, 3_000),
        ),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    assert_eq!(log.len(), 2, "periods one and three remain historical");
    assert!(log.entries().iter().any(|finding| finding.period() == 1));
    assert!(log.entries().iter().any(|finding| finding.period() == 3));
    assert!(log.entries().iter().all(|finding| finding.period() != 2));
    publish_observations(&log, &mut builder, &publications).must("publish recovered section");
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
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let malformed = Webs01Observation {
        evidence_source: b"",
        ..observation(&first, CheckId::UnattachedVolume, 2, 2_000)
    };
    assert!(record_observation(&mut log, &mut publications, malformed).is_err());
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&second, CheckId::UnattachedVolume, 1, 500),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    let ledger_before = log.entries().to_vec();

    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&first, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Duplicate)
    );
    assert_eq!(log.entries(), ledger_before.as_slice());
    {
        let mut unrelated_builder = ViewBuilder::new();
        publish_observations(&log, &mut unrelated_builder, &publications)
            .must("publish unrelated success");
        let section = unrelated_builder
            .section(UNATTACHED_SECTION)
            .must("unrelated section");
        assert_eq!(section.observed_at_ms(), 500);
        assert_eq!(section.findings().len(), 1);
        assert_eq!(
            recommendation(&unrelated_builder, CheckId::UnattachedVolume, &first, 1),
            Err(Webs01ProjectionError::IdentityNotBound)
        );
        assert!(recommendation(&unrelated_builder, CheckId::UnattachedVolume, &second, 1).is_ok());
    }

    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&first, CheckId::UnattachedVolume, 3, 3_000),
        ),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish recovered shared section");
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
    let mut publications = Vec::new();
    let builder = ViewBuilder::new();
    assert!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        )
        .is_ok()
    );
    let missing_rate = Webs01Observation {
        rates: rates_without_prices(),
        ..observation(&key, CheckId::UnattachedVolume, 2, 2_000)
    };
    assert_eq!(
        record_observation(&mut log, &mut publications, missing_rate),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    let ledger_before = log.entries().to_vec();
    drop(builder);
    let mut recovered_publications = Vec::new();
    let recovered_builder = ViewBuilder::new();

    assert_eq!(
        record_observation(
            &mut log,
            &mut recovered_publications,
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

#[test]
fn missing_rate_after_price_clears_the_current_recommendation() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        assert!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 1, 1_000),
            )
            .is_ok()
        );

        let missing_rate = Webs01Observation {
            rates: match check {
                CheckId::UnattachedVolume => rates_with_iops_only(),
                CheckId::DetachedStaleIops => rates_with_storage_only(),
            },
            ..observation(&key, check, 2, 2_000)
        };
        assert_eq!(
            record_observation(&mut log, &mut publications, missing_rate),
            Ok(Webs01IntakeOutcome::Replaced)
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish partial rate observation");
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

#[test]
fn missing_iops_after_price_clears_the_current_recommendation() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert!(
        record_observation(
            &mut log,
            &mut publications,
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
        record_observation(&mut log, &mut publications, missing_iops),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish missing-IOPS replacement");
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

#[test]
fn active_counterexample_publishes_no_waste_finding_for_each_id() {
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let key = key();
        let mut log = FindingLog::new();
        let mut publications = Vec::new();
        let mut builder = ViewBuilder::new();
        assert_eq!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 1, 1_000),
            ),
            Ok(Webs01IntakeOutcome::Published)
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish detached finding before projection");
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

        drop(builder);
        let mut builder = ViewBuilder::new();
        let active = Webs01Observation {
            volume: VolumeEvidence {
                state: VolumeState::InUse,
                ..observation(&key, check, 2, 2_000).volume
            },
            ..observation(&key, check, 2, 2_000)
        };
        assert_eq!(
            record_observation(&mut log, &mut publications, active),
            Ok(Webs01IntakeOutcome::Replaced)
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish active counterexample");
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

        drop(builder);
        let mut builder = ViewBuilder::new();
        assert_eq!(
            record_observation(
                &mut log,
                &mut publications,
                observation(&key, check, 3, 3_000),
            ),
            Ok(Webs01IntakeOutcome::Replaced),
            "a valid interval can recover after an active counterexample"
        );
        publish_observations(&log, &mut builder, &publications)
            .must("publish recovered observation");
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

#[test]
fn identity_from_another_account_or_region_is_not_bound_to_the_section() {
    let key = key();
    let other_account = resource_key("210987654321", "us-east-1", "AWS::EC2::Volume", "vol-1")
        .must("valid resource key");
    let other_region = resource_key("123456789012", "eu-west-1", "AWS::EC2::Volume", "vol-1")
        .must("valid resource key");
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications).must("publish initial observation");
    assert!(recommendation(&builder, CheckId::UnattachedVolume, &key, 1).is_ok());
    for foreign in [&other_account, &other_region] {
        assert_eq!(
            recommendation(&builder, CheckId::UnattachedVolume, foreign, 1),
            Err(Webs01ProjectionError::IdentityNotBound)
        );
    }
}

#[test]
fn missing_section_yields_no_recommendation() {
    let builder = ViewBuilder::new();
    let key = key();
    assert_eq!(
        recommendation(&builder, CheckId::UnattachedVolume, &key, 1),
        Err(Webs01ProjectionError::SectionNotCurrent)
    );
}

#[test]
fn non_usd_currency_is_rejected_and_usd_projection_remains_available() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications).must("publish initial observation");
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
fn priced_amount_basis_before_usd_monthly_order() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000)
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications).must("publish initial observation");
    let identity = Webs01FindingIdentity {
        rule_id: UNATTACHED_RULE_ID,
        rule_version: RULE_VERSION,
        resource: &key,
        period: 1,
    };
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            UNATTACHED_SECTION,
            "EUR",
            BillingPeriod::Monthly
        ),
        Err(Webs01ProjectionError::UnsupportedCurrency)
    );
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            UNATTACHED_SECTION,
            "USD",
            BillingPeriod::Annual
        ),
        Err(Webs01ProjectionError::UnsupportedBillingPeriod)
    );
    assert!(
        current_savings_recommendation(
            &builder,
            &identity,
            UNATTACHED_SECTION,
            "USD",
            BillingPeriod::Monthly
        )
        .is_ok()
    );
}

#[test]
fn monthly_classifier_amount_cannot_be_labeled_with_another_billing_period() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications).must("publish initial observation");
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

#[test]
fn classified_priced_outcome_maps_to_a_gross_amount() {
    let rates = self::rates_fixture();
    let classified = inventory_assessment::waste::webs01::classify(
        CheckId::UnattachedVolume,
        inventory_assessment::waste::webs01::VolumeEvidence {
            volume_type: inventory_assessment::waste::webs01::VolumeType::Gp3,
            state: inventory_assessment::waste::webs01::VolumeState::Available,
            provisioned_gib: 100,
            provisioned_iops: None,
            unattached_days: Some(31),
            retention_locked: false,
            scope: inventory_assessment::waste::webs01::DependencyScope::Ec2DescribeVolumes,
        },
        rates,
    );
    assert_eq!(
        classified,
        inventory_assessment::waste::webs01::Classification::Priced {
            monthly_savings: 800_000_000,
            remediation: inventory_assessment::waste::webs01::Remediation::DeleteVolume,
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
            unattached_days: Some(31),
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
    let mut publications = Vec::new();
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
        record_observation(&mut log, &mut publications, gp2),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications).must("publish gp2 outcome");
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
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(
            &mut log,
            &mut publications,
            observation(&key, CheckId::UnattachedVolume, 1, 1_000),
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish exact-dollar observation");
    let rec = recommendation(&builder, CheckId::UnattachedVolume, &key, 1)
        .must("current exact-dollar claim");
    let view = builder.finish();
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .must("priced assessment is share-safe with explicit cost consent");
    let input = rec.input().must("borrow input from owned projection");
    let csv = encode_savings_csv(&view, &safe, &[input]).must("encode exact-dollar savings");
    assert_eq!(
        csv,
        "account,amount,currency,period,coverage\r\n123456789012,800.00,USD,monthly,known\r\n"
    );

    let fractional_key = key_for("vol-fractional");
    let fractional_rates = rates_with_inexact_storage();
    let mut fractional_log = FindingLog::new();
    let mut fractional_publications = Vec::new();
    let mut fractional_builder = ViewBuilder::new();
    let fractional_observation = Webs01Observation {
        rates: fractional_rates,
        ..observation(&fractional_key, CheckId::UnattachedVolume, 1, 1_000)
    };
    assert_eq!(
        record_observation(
            &mut fractional_log,
            &mut fractional_publications,
            fractional_observation,
        ),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(
        &fractional_log,
        &mut fractional_builder,
        &fractional_publications,
    )
    .must("publish fractional-dollar observation");
    let fractional = recommendation(
        &fractional_builder,
        CheckId::UnattachedVolume,
        &fractional_key,
        1,
    )
    .must("fractional-dollar claim");
    assert_eq!(
        fractional.amount().must("exact fractional USD").as_str(),
        "10.001000"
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
        "account,amount,currency,period,coverage\r\n123456789012,10.001000,USD,monthly,known\r\n"
    );
}

#[test]
fn stale_iops_boundary_prices_nonzero_excess_through_public_csv() {
    let key = key();
    let mut log = FindingLog::new();
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    let threshold =
        inventory_assessment::waste::webs01::stale_threshold(CheckId::DetachedStaleIops);
    let mut below_threshold = observation(&key, CheckId::DetachedStaleIops, 1, 1_000);
    below_threshold.volume.unattached_days = Some(threshold - 1);
    below_threshold.volume.provisioned_iops = Some(3_001);
    below_threshold.volume.volume_type = VolumeType::Io2;
    below_threshold.rates = rates_with_iops_only();
    assert_eq!(
        record_observation(&mut log, &mut publications, below_threshold),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications)
        .must("publish below-threshold IOPS assessment");
    assert_eq!(
        recommendation(&builder, CheckId::DetachedStaleIops, &key, 1),
        Err(Webs01ProjectionError::NoPricedAmount),
        "positive excess IOPS below the stale window is not priced"
    );

    drop(builder);
    let mut builder = ViewBuilder::new();
    let mut evidence = observation(&key, CheckId::DetachedStaleIops, 2, 2_000);
    evidence.volume.unattached_days = Some(threshold);
    evidence.volume.provisioned_iops = Some(3_001);
    evidence.volume.volume_type = VolumeType::Io2;
    evidence.rates = rates_with_iops_only();
    assert_eq!(
        record_observation(&mut log, &mut publications, evidence),
        Ok(Webs01IntakeOutcome::Replaced)
    );
    publish_observations(&log, &mut builder, &publications).must("publish boundary observation");
    let section = builder
        .section(STALE_IOPS_SECTION)
        .must("boundary current section");
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        section
            .findings()
            .first()
            .must("nonzero excess finding")
            .amount_basis(),
        AmountBasis::Gross {
            usd_micros: 3_001_000_000
        }
    );
    let rec = recommendation(&builder, CheckId::DetachedStaleIops, &key, 2)
        .must("threshold amount is priced");
    assert_eq!(
        rec.amount().must("boundary projected amount").as_str(),
        "3001.00"
    );
    let view = builder.finish();
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .must("boundary assessment is share-safe");
    let input = rec.input().must("boundary borrowed input");
    let csv = encode_savings_csv(&view, &safe, &[input]).must("encode boundary savings");
    assert_eq!(
        csv,
        "account,amount,currency,period,coverage\r\n123456789012,3001.00,USD,monthly,known\r\n"
    );
}

#[test]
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
    let mut publications = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_observation(&mut log, &mut publications, observation),
        Ok(Webs01IntakeOutcome::Published)
    );
    publish_observations(&log, &mut builder, &publications).must("publish fractional rate");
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
    let no_price = rates_without_prices();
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
    let mut publications = Vec::new();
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
                record_observation(
                    &mut log,
                    &mut publications,
                    Webs01Observation {
                        observed_at_ms,
                        ..observation
                    }
                ),
                Ok(Webs01IntakeOutcome::Published)
            );
        }
    }
    publish_observations(&log, &mut builder, &publications)
        .must("publish deterministic batch findings");
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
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
            .filter(|finding| { finding.rule_id() == Some(&serde_json::json!(UNATTACHED_RULE_ID)) })
            .count(),
        2
    );
    assert_eq!(
        findings
            .iter()
            .filter(|finding| { finding.rule_id() == Some(&serde_json::json!(STALE_IOPS_RULE_ID)) })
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

fn rates_fixture() -> ResolvedRates {
    ResolvedRates::from_price_rates(
        Some(test_rate("8", Unit::GBMonth)),
        Some(test_rate("1", Unit::MonthlyIOPS)),
    )
    .must("test rates")
}

#[cfg(test)]
fn identity_digest(
    check: CheckId,
    key: &ResourceKey,
    source: &[u8],
) -> [u8; inventory_assessment::evidence::fact::STABLE_ID_BYTES] {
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
    identity.stable_digest_of(source).must("bounded fields")
}

fn unsupported_observation<'a>(
    resource: &'a ResourceKey,
    check: CheckId,
    observed_at_ms: u64,
) -> Webs01Observation<'a> {
    Webs01Observation {
        evidence_source: b"ec2:DescribeVolumesSnapshot",
        ..observation(resource, check, 1, observed_at_ms)
    }
}

type SectionLinks = Vec<(String, Vec<u8>)>;

fn section_after_separate_updates(
    first: Webs01Observation<'_>,
    second: Webs01Observation<'_>,
) -> (SectionLinks, Vec<String>, u64) {
    let check = first.check;
    let mut log = FindingLog::new();
    let (first, _) = record_volume_observation(&mut log, first);
    let (second, _) = record_volume_observation(&mut log, second);
    let mut builder = ViewBuilder::new();
    publish_observations(&log, &mut builder, &[first]).must("first update");
    publish_observations(&log, &mut builder, &[second]).must("second update");
    let section = builder.section(section_id(check)).must("current section");
    let mut links: Vec<_> = section
        .source_links()
        .iter()
        .map(|link| {
            (
                link.resource().id.as_str().to_owned(),
                link.evidence_source().to_vec(),
            )
        })
        .collect();
    links.sort();
    let mut coverage: Vec<_> = section
        .resource_coverage()
        .iter()
        .map(|item| item.resource().id.as_str().to_owned())
        .collect();
    coverage.sort();
    (links, coverage, section.observed_at_ms())
}

#[test]
fn coverage_only_resources_keep_one_source_link_across_later_updates() {
    let invalidated = key_for("vol-a");
    let priced = key_for("vol-b");
    let expected_links = vec![
        ("vol-a".to_owned(), SOURCE.to_vec()),
        ("vol-b".to_owned(), SOURCE.to_vec()),
    ];
    let expected_coverage = vec!["vol-a".to_owned(), "vol-b".to_owned()];
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        let denied = unsupported_observation(&invalidated, check, 1_000);
        let accepted = observation(&priced, check, 1, 1_000);
        let also_denied = unsupported_observation(&priced, check, 1_000);
        for (first, second) in [
            (denied, accepted),
            (accepted, denied),
            (denied, also_denied),
            (also_denied, denied),
        ] {
            let (links, coverage, _) = section_after_separate_updates(first, second);
            assert_eq!(links, expected_links);
            assert_eq!(coverage, expected_coverage);
        }
        let (links, coverage, _) = section_after_separate_updates(denied, denied);
        assert_eq!(links, [("vol-a".to_owned(), SOURCE.to_vec())]);
        assert_eq!(coverage, ["vol-a"]);
    }
}

#[test]
fn a_later_update_never_moves_the_section_observation_time_backward() {
    let first_key = key_for("vol-a");
    let second_key = key_for("vol-b");
    for check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        for (earlier, later) in [
            (
                observation(&first_key, check, 1, 1_000),
                observation(&second_key, check, 1, 5_000),
            ),
            (
                unsupported_observation(&first_key, check, 1_000),
                observation(&second_key, check, 1, 5_000),
            ),
            (
                observation(&first_key, check, 1, 1_000),
                unsupported_observation(&second_key, check, 5_000),
            ),
            (
                unsupported_observation(&first_key, check, 1_000),
                unsupported_observation(&second_key, check, 5_000),
            ),
        ] {
            assert_eq!(section_after_separate_updates(earlier, later).2, 5_000);
            assert_eq!(section_after_separate_updates(later, earlier).2, 5_000);
        }
    }
}

#[test]
fn coverage_only_sections_reject_another_account_or_region() {
    let local = key_for("vol-a");
    let other_region = resource_key("123456789012", "us-west-2", "AWS::EC2::Volume", "vol-b")
        .must("other region key");
    let other_account = resource_key("210987654321", "us-east-1", "AWS::EC2::Volume", "vol-b")
        .must("other account key");
    for section_check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
        for update_check in [CheckId::UnattachedVolume, CheckId::DetachedStaleIops] {
            for other in [&other_region, &other_account] {
                for (published, incoming) in [(&local, other), (other, &local)] {
                    let mut log = FindingLog::new();
                    let (denied, _) = record_volume_observation(
                        &mut log,
                        unsupported_observation(published, section_check, 1_000),
                    );
                    let (accepted, _) = record_volume_observation(
                        &mut log,
                        observation(incoming, update_check, 1, 2_000),
                    );
                    let mut builder = ViewBuilder::new();
                    publish_observations(&log, &mut builder, &[denied])
                        .must("publish coverage-only section");
                    assert!(
                        builder
                            .section(section_id(section_check))
                            .must("coverage-only section")
                            .findings()
                            .is_empty()
                    );
                    assert_eq!(
                        publish_observations(&log, &mut builder, &[accepted]),
                        Err(Webs01IntakeError::MixedResourceScope)
                    );
                }
            }
        }
    }
}
