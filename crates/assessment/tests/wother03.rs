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
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::meter::{
    MeterFrame, MetricUnit as MeterMetricUnit, ResourceEligibility as MeterEligibility,
    ResourceScope as MeterScope, Sample as MeterSample, SampleOrigin, SeriesProvenance, SeriesWire,
    SourceCompleteness, TimestampUnit, Window as MeterWindow, encode_meter,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, CurrencyCode, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wother03::{
    AssessmentBatchError, CaptureError, CapturedAssessment, CapturedMetric, CapturedResource,
    CheckId, ConsumerDays, ConsumerSnapshot, Evidence, KINESIS_EMPTY_STREAM_ID, LOOKBACK_MS,
    MeterCapture, MeterCaptureError, MeterMetricBinding, MetricDimension, MetricIdentity,
    MetricProvenance, MetricValue, Observation, Outcome, POLICIES, ProjectionError, Signal,
    StreamMode, UnknownReason, Wother03Report, Wother03ReportError, assess,
    assess_and_encode_capture_batch, assess_and_encode_meter_batch, consumer_days_from_snapshots,
    encode_current_savings_csv, savings_projection,
};
use inventory_core::catalog::Catalog;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_core::record::{ContentHash, FieldId, Key, Record, Value};
use inventory_read::model::StoredResource;
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::error::Error;

const PERIOD: u64 = 17;
const START: u64 = 1_735_689_600_000;
const SOURCE: &[u8] = b"cloudwatch:AWS/Kinesis/IncomingBytes+IncomingRecords";

macro_rules! ensure {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(format!(
                "check failed at line {}: {}",
                line!(),
                stringify!($condition)
            )
            .into());
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let (left, right) = (&$left, &$right);
        if left != right {
            return Err(format!(
                "equality check failed at line {}: {} != {}",
                line!(),
                stringify!($left),
                stringify!($right)
            )
            .into());
        }
    }};
}

macro_rules! ensure_ne {
    ($left:expr, $right:expr $(,)?) => {{
        let (left, right) = (&$left, &$right);
        if left == right {
            return Err(format!(
                "inequality check failed at line {}: {} == {}",
                line!(),
                stringify!($left),
                stringify!($right)
            )
            .into());
        }
    }};
}

fn setup(
    kind: &str,
    rule: &str,
    period: u64,
    source: &[u8],
    reference: [u8; 32],
) -> Result<(Finding, ResourceKey), Box<dyn Error>> {
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse("stream-a")?,
    };
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: START + LOOKBACK_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    let finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: rule.as_bytes(),
        rule_version: b"1",
        subject_key: b"stream-a",
        evidence_source: source,
        evidence_reference: EvidenceReference::from_bytes(reference),
        period,
        envelope,
    })?;
    Ok((finding, key))
}

fn view_for<'a>(
    finding_refs: &'a [&'a Finding],
    status: SectionStatus,
    coverage: &'a [ResourceCoverageEvidence<'a>],
    links: &'a [(&'a ResourceKey, &'a [u8])],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "other",
        status,
        findings: finding_refs,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: links,
        scope_explanations: &[],
        observed_at_ms: START + LOOKBACK_MS,
    })?;
    Ok(builder.finish())
}

fn observation<'a>(
    finding: inventory_assessment::evidence::view::FindingView<'a>,
    ref_id: u8,
) -> Observation<'a> {
    Observation {
        finding,
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([ref_id; 32]),
        period: PERIOD,
        interval_start_ms: START,
        interval_end_ms: START + LOOKBACK_MS,
        evidence: Evidence::Kinesis {
            incoming_bytes: Some(0),
            incoming_records: Some(0),
            shard_count: Some(3),
            mode: Some(StreamMode::Provisioned),
            interval_complete: true,
            dependency_scope_complete: true,
            consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
            deletion_protected: Some(false),
            retention_hours: Some(24),
            producer_outage: Some(false),
        },
    }
}

const DAY_MS: u64 = 24 * 60 * 60 * 1_000;

fn daily_consumer_days(counts: impl IntoIterator<Item = (u64, u32)>) -> ConsumerDays {
    consumer_days_from_snapshots(
        counts.into_iter().map(|(day, count)| ConsumerSnapshot {
            observed_at_ms: START + day * DAY_MS + DAY_MS / 2,
            count,
        }),
        START,
        START + LOOKBACK_MS,
    )
}

fn assess_consumer_days(base: Observation<'_>, consumer_days: ConsumerDays) -> Outcome {
    let mut observed = base;
    observed.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days,
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    assess(observed).outcome()
}

#[test]
fn kinesis_consumer_history_is_dated_per_lookback_day() -> Result<(), Box<dyn Error>> {
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [9; 32],
    )?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&key, SOURCE)];
    let findings = [&finding];
    let view = view_for(&findings, SectionStatus::Complete, &coverage, &links)?;
    let current = view.findings().next().ok_or("missing current finding")?;
    let base = observation(current, 9);

    let quiet_days = assess_consumer_days(base, daily_consumer_days((0..30).map(|day| (day, 0))));
    ensure!(matches!(
        quiet_days,
        Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            ..
        }
    ));
    ensure_eq!(
        assess_consumer_days(base, daily_consumer_days([(0, 1)])),
        Outcome::NotMatched
    );
    ensure_eq!(
        assess_consumer_days(
            base,
            daily_consumer_days((0..30).map(|day| (day, u32::from(day == 29))))
        ),
        Outcome::NotMatched
    );
    ensure_eq!(
        assess_consumer_days(
            base,
            daily_consumer_days((0..30).filter(|day| *day != 17).map(|day| (day, 0)))
        ),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );
    ensure_eq!(
        assess_consumer_days(
            base,
            daily_consumer_days(
                (0..30)
                    .filter(|day| *day != 17)
                    .map(|day| (day, u32::from(day == 3)))
            )
        ),
        Outcome::NotMatched
    );
    let single_sweep = consumer_days_from_snapshots(
        [ConsumerSnapshot {
            observed_at_ms: START + LOOKBACK_MS,
            count: 0,
        }],
        START,
        START + LOOKBACK_MS,
    );
    ensure_eq!(
        assess_consumer_days(base, single_sweep),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );
    Ok(())
}

#[test]
fn current_kinesis_success_rejection_recovery_consumes_only_current_unpriced_item()
-> Result<(), Box<dyn Error>> {
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [7; 32],
    )?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&key, SOURCE)];
    let findings = [&finding];
    let view = view_for(&findings, SectionStatus::Complete, &coverage, &links)?;
    let current = view.findings().next().ok_or("missing current finding")?;
    let valid = observation(current, 7);
    let accepted = assess(valid);
    ensure_eq!(
        accepted.outcome(),
        Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            signal: Signal::KinesisEmpty {
                shard_count: 3,
                mode: StreamMode::Provisioned
            },
        }
    );
    ensure_eq!(accepted.check_id(), CheckId::KinesisEmptyStream);
    ensure_eq!(
        accepted.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::MissingPrice
        )
    );

    let projection = savings_projection(&view, valid);
    ensure_eq!(
        projection.unpriced_reason(),
        Some(UnknownReason::MissingPrice)
    );
    ensure_eq!(projection.check_id(), CheckId::KinesisEmptyStream);
    ensure_eq!(
        projection.evidence_reference(),
        EvidenceReference::from_bytes([7; 32])
    );
    ensure_eq!(projection.period(), PERIOD);
    ensure_eq!(valid.finding.resource(), &key);
    ensure_eq!(projection.resource_key(), &key);
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let csv = encode_current_savings_csv(
        &view,
        &safe,
        &[projection],
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    ensure!(!csv.contains(",0,"));
    let duplicate_csv = encode_current_savings_csv(
        &view,
        &safe,
        &[projection, projection],
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(duplicate_csv, csv);

    let mut adverse = valid;
    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: None,
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    let rejected = assess(adverse);
    ensure_eq!(
        rejected.outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    let rejected_projection = savings_projection(&view, adverse);
    ensure_eq!(
        rejected_projection.unpriced_reason(),
        Some(UnknownReason::MissingRequiredField)
    );
    let rejected_csv = encode_current_savings_csv(
        &view,
        &safe,
        &[rejected_projection],
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        rejected_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let wrong_reference = assess(observation(current, 6));
    ensure_eq!(
        wrong_reference.outcome(),
        Outcome::Unknown(UnknownReason::FindingEvidenceMismatch)
    );
    let mismatched_projection = savings_projection(&view, observation(current, 6));
    ensure_eq!(
        mismatched_projection.unpriced_reason(),
        Some(UnknownReason::FindingEvidenceMismatch)
    );
    ensure_eq!(
        mismatched_projection.csv_recommendation(CurrencyCode::new("USD")?, BillingPeriod::Monthly),
        Err(ProjectionError::FindingEvidenceMismatch)
    );
    ensure!(matches!(
        encode_current_savings_csv(
            &view,
            &safe,
            &[mismatched_projection],
            CurrencyCode::new("USD")?,
            BillingPeriod::Monthly,
        ),
        Err(
            inventory_assessment::waste::wother03::CurrentSavingsError::Projection(
                ProjectionError::FindingEvidenceMismatch,
            )
        ),
    ));

    let mut wrong_source = valid;
    wrong_source.evidence_source = b"cloudwatch:AWS/Kinesis/IncomingBytes";
    ensure_eq!(
        assess(wrong_source).outcome(),
        Outcome::Unknown(UnknownReason::FindingEvidenceMismatch)
    );

    let mut short_interval = valid;
    short_interval.interval_end_ms -= 1;
    let no_interval = assess(short_interval);
    ensure_eq!(
        no_interval.outcome(),
        Outcome::Unknown(UnknownReason::FindingEvidenceMismatch)
    );
    ensure_eq!(
        no_interval.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::FindingEvidenceMismatch
        )
    );
    let interval_projection = savings_projection(&view, short_interval);
    ensure_eq!(
        interval_projection.unpriced_reason(),
        Some(UnknownReason::FindingEvidenceMismatch)
    );
    ensure!(matches!(
        encode_current_savings_csv(
            &view,
            &safe,
            &[interval_projection],
            CurrencyCode::new("USD")?,
            BillingPeriod::Monthly,
        ),
        Err(
            inventory_assessment::waste::wother03::CurrentSavingsError::Projection(
                ProjectionError::FindingEvidenceMismatch
            )
        )
    ));

    let mut removed_scope_observation = valid;
    removed_scope_observation.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: false,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    let scope_projection = savings_projection(&view, removed_scope_observation);
    ensure_eq!(
        scope_projection.unpriced_reason(),
        Some(UnknownReason::IncompleteDependencyScope)
    );
    let scope_csv = encode_current_savings_csv(
        &view,
        &safe,
        &[scope_projection],
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        scope_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let recovered = assess(valid);
    ensure_eq!(
        recovered.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::MissingPrice
        )
    );
    ensure_eq!(recovered.outcome(), accepted.outcome());
    Ok(())
}

#[test]
fn duplicate_ranked_findings_with_identical_evidence_produce_one_row() -> Result<(), Box<dyn Error>>
{
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [10; 32],
    )?;
    let (duplicate_finding, _) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [10; 32],
    )?;
    let findings = [&finding, &duplicate_finding];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&key, SOURCE)];
    let view = view_for(&findings, SectionStatus::Complete, &coverage, &links)?;
    let current_findings: [_; 2] = view
        .findings()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "exactly two current findings")?;
    let [first, second] = current_findings;
    ensure_ne!(first.rank(), second.rank());
    ensure_eq!(first.stable_id(), second.stable_id());
    let projections = [
        savings_projection(&view, observation(first, 10)),
        savings_projection(&view, observation(second, 10)),
    ];
    ensure!(
        projections
            .iter()
            .all(|projection| projection.unpriced_reason() == Some(UnknownReason::MissingPrice))
    );
    ensure!(
        projections
            .iter()
            .all(|projection| projection.resource_key() == &key)
    );
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let csv = encode_current_savings_csv(
        &view,
        &safe,
        &projections,
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn distinct_evidence_for_one_resource_and_policy_is_rejected() -> Result<(), Box<dyn Error>> {
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [10; 32],
    )?;
    let (distinct_finding, _) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [11; 32],
    )?;
    let findings = [&finding, &distinct_finding];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&key, SOURCE)];
    let view = view_for(&findings, SectionStatus::Complete, &coverage, &links)?;
    let current_findings: Vec<_> = view.findings().collect();
    ensure_eq!(current_findings.len(), 2);
    let first = current_findings
        .iter()
        .copied()
        .find(|current| {
            current.finding().selected_provenance().evidence_reference()
                == EvidenceReference::from_bytes([10; 32])
        })
        .ok_or("missing first evidence")?;
    let second = current_findings
        .iter()
        .copied()
        .find(|current| {
            current.finding().selected_provenance().evidence_reference()
                == EvidenceReference::from_bytes([11; 32])
        })
        .ok_or("missing second evidence")?;
    let projections = [
        savings_projection(&view, observation(first, 10)),
        savings_projection(&view, observation(second, 11)),
    ];
    ensure!(
        projections
            .iter()
            .all(|projection| projection.unpriced_reason() == Some(UnknownReason::MissingPrice))
    );
    ensure!(
        projections
            .iter()
            .all(|projection| projection.resource_key() == &key)
    );
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    ensure!(matches!(
        encode_current_savings_csv(
            &view,
            &safe,
            &projections,
            CurrencyCode::new("USD")?,
            BillingPeriod::Monthly,
        ),
        Err(inventory_assessment::waste::wother03::CurrentSavingsError::ConflictingAssessment),
    ));
    Ok(())
}

#[test]
fn stale_fsx_isolated_and_never_claims_savings() -> Result<(), Box<dyn Error>> {
    ensure_eq!(
        POLICIES.map(|policy| policy.id),
        [CheckId::FsxStaleCapacity, CheckId::KinesisEmptyStream]
    );
    let [fsx_policy, _] = POLICIES;
    let (finding, key) = setup(
        "AWS::FSx::FileSystem",
        fsx_policy.id.as_str(),
        PERIOD,
        b"cloudwatch:AWS/FSx/FreeStorageCapacity",
        [8; 32],
    )?;
    let source: &[u8] = b"cloudwatch:AWS/FSx/FreeStorageCapacity";
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source)];
    let findings = [&finding];
    let view = view_for(&findings, SectionStatus::Complete, &coverage, &links)?;
    let mut input = observation(view.findings().next().ok_or("missing finding")?, 8);
    input.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(96 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: Some(false),
        performance_floor_required: Some(false),
    };
    input.evidence_source = b"cloudwatch:AWS/FSx/FreeStorageCapacity";
    let result = assess(input);
    ensure_eq!(
        result.outcome(),
        Outcome::Observed {
            id: CheckId::FsxStaleCapacity,
            signal: Signal::FsxCapacityUnderused {
                free_bytes: 96 * 1_073_741_824,
                capacity_bytes: 100 * 1_073_741_824,
            },
        }
    );
    ensure_eq!(
        result.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::NotApplicable
    );
    ensure_eq!(result.check_id(), CheckId::FsxStaleCapacity);

    let fsx_projection = savings_projection(&view, input);
    ensure_eq!(fsx_projection.assessment().outcome(), result.outcome());
    ensure_eq!(fsx_projection.unpriced_reason(), None);
    ensure_eq!(fsx_projection.resource_key(), &key);
    let fsx_safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    let fsx_csv = encode_current_savings_csv(
        &view,
        &fsx_safe,
        &[fsx_projection],
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        fsx_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let mut exact_threshold = input;
    exact_threshold.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(80 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: Some(false),
        performance_floor_required: Some(false),
    };
    ensure!(matches!(
        assess(exact_threshold).outcome(),
        Outcome::Observed {
            id: CheckId::FsxStaleCapacity,
            ..
        }
    ));
    let mut below_threshold = input;
    below_threshold.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(79 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: Some(false),
        performance_floor_required: Some(false),
    };
    ensure_eq!(assess(below_threshold).outcome(), Outcome::NotMatched);
    let mut just_above_boundary = input;
    just_above_boundary.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(80 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: Some(false),
        performance_floor_required: Some(false),
    };
    ensure!(matches!(
        assess(just_above_boundary).outcome(),
        Outcome::Observed {
            id: CheckId::FsxStaleCapacity,
            ..
        }
    ));
    let mut just_below_policy_boundary = input;
    just_below_policy_boundary.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(79 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: Some(false),
        performance_floor_required: Some(false),
    };
    ensure_eq!(
        assess(just_below_policy_boundary).outcome(),
        Outcome::NotMatched
    );
    ensure_eq!(
        savings_projection(&view, below_threshold)
            .csv_recommendation(CurrencyCode::new("USD")?, BillingPeriod::Monthly,),
        Err(ProjectionError::NotObserved)
    );

    let mut excluded_fsx = input;
    excluded_fsx.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(96 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(true),
        unexpired_snapshots_present: Some(false),
        performance_floor_required: Some(false),
    };
    ensure_eq!(assess(excluded_fsx).outcome(), Outcome::NotMatched);
    excluded_fsx.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(96 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: Some(true),
        performance_floor_required: Some(false),
    };
    ensure_eq!(assess(excluded_fsx).outcome(), Outcome::NotMatched);
    excluded_fsx.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(96 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: Some(false),
        performance_floor_required: Some(true),
    };
    ensure_eq!(assess(excluded_fsx).outcome(), Outcome::NotMatched);
    excluded_fsx.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(96 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: None,
        performance_floor_required: Some(false),
    };
    ensure_eq!(
        assess(excluded_fsx).outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );

    let mut incomplete_quantity = input;
    incomplete_quantity.evidence = Evidence::Fsx {
        capacity_gib: None,
        minimum_free_bytes: Some(96),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
        replica_present: Some(false),
        unexpired_snapshots_present: Some(false),
        performance_floor_required: Some(false),
    };
    ensure_eq!(
        assess(incomplete_quantity).outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    Ok(())
}

#[test]
fn exclusions_and_adverse_boundaries_never_suggest_cleanup() -> Result<(), Box<dyn Error>> {
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [9; 32],
    )?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&key, SOURCE)];
    let findings = [&finding];
    let view = view_for(&findings, SectionStatus::Complete, &coverage, &links)?;
    let current = view.findings().next().ok_or("missing finding")?;
    let valid = observation(current, 9);
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    ensure_eq!(
        assess(valid).price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::MissingPrice
        )
    );

    let mut producer_outage = valid;
    producer_outage.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(true),
    };
    ensure_eq!(assess(producer_outage).outcome(), Outcome::NotMatched);
    producer_outage.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: None,
    };
    ensure_eq!(
        assess(producer_outage).outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );

    let mut on_demand = valid;
    on_demand.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: None,
        mode: Some(StreamMode::OnDemand),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    let on_demand_result = assess(on_demand);
    let on_demand_projection = savings_projection(&view, on_demand);
    ensure_eq!(on_demand_projection.resource_key(), &key);
    let supplied_on_demand = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::OnDemand),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    let supplied_observation = Observation {
        evidence: supplied_on_demand,
        ..valid
    };
    let supplied_result = assess(supplied_observation);
    ensure_eq!(
        supplied_result.outcome(),
        Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            signal: Signal::KinesisEmpty {
                shard_count: 0,
                mode: StreamMode::OnDemand,
            },
        }
    );
    ensure_eq!(
        on_demand_projection.unpriced_reason(),
        Some(UnknownReason::UnsupportedPricingDimension)
    );
    let on_demand_csv = encode_current_savings_csv(
        &view,
        &safe,
        &[on_demand_projection],
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        on_demand_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    ensure_eq!(
        on_demand_result.outcome(),
        Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            signal: Signal::KinesisEmpty {
                shard_count: 0,
                mode: StreamMode::OnDemand
            },
        }
    );
    ensure_eq!(supplied_result.check_id(), CheckId::KinesisEmptyStream);
    ensure_eq!(
        supplied_result.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::UnsupportedPricingDimension
        )
    );
    let supplied_projection = savings_projection(&view, supplied_observation);
    ensure_eq!(
        supplied_projection.unpriced_reason(),
        Some(UnknownReason::UnsupportedPricingDimension)
    );
    ensure_eq!(supplied_projection.resource_key(), &key);
    ensure_eq!(
        on_demand_result.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::UnsupportedPricingDimension
        )
    );

    let protected = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(true),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    let mut adverse = valid;
    adverse.evidence = protected;
    ensure_eq!(assess(adverse).outcome(), Outcome::NotMatched);

    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 1))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    ensure_eq!(assess(adverse).outcome(), Outcome::NotMatched);

    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(1),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    ensure_eq!(assess(adverse).outcome(), Outcome::NotMatched);

    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(25),
        producer_outage: Some(false),
    };
    ensure_eq!(assess(adverse).outcome(), Outcome::NotMatched);

    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: false,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    let unknown_scope = assess(adverse);
    ensure_eq!(
        unknown_scope.outcome(),
        Outcome::Unknown(UnknownReason::IncompleteDependencyScope)
    );
    ensure_eq!(
        unknown_scope.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::IncompleteDependencyScope
        )
    );

    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: false,
        dependency_scope_complete: true,
        consumer_days: daily_consumer_days((0..30).map(|day| (day, 0))),
        deletion_protected: Some(false),
        retention_hours: Some(24),
        producer_outage: Some(false),
    };
    let incomplete_interval = assess(adverse);
    ensure_eq!(
        incomplete_interval.outcome(),
        Outcome::Unknown(UnknownReason::IncompleteObservationInterval)
    );
    ensure_eq!(
        incomplete_interval.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::IncompleteObservationInterval
        )
    );

    let mut short_window = valid;
    short_window.interval_end_ms -= 1;
    let removed_interval = assess(short_window);
    ensure_eq!(
        removed_interval.outcome(),
        Outcome::Unknown(UnknownReason::FindingEvidenceMismatch)
    );
    ensure_eq!(
        removed_interval.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::FindingEvidenceMismatch
        )
    );
    Ok(())
}

fn capture_map(fields: impl IntoIterator<Item = (u32, Value)>) -> Result<Value, Box<dyn Error>> {
    let mut map = BTreeMap::new();
    for (id, value) in fields {
        map.insert(Key::Field(FieldId::new(id)?), value);
    }
    Ok(Value::Map(map))
}

fn capture_catalog() -> Result<Record, Box<dyn Error>> {
    let mut names = Vec::new();
    let mut offsets = Vec::new();
    for index in 1..=100 {
        let name = format!("ReservedField{index}");
        let start = u32::try_from(names.len())?;
        names.extend_from_slice(name.as_bytes());
        let end = u32::try_from(names.len())?;
        offsets.extend_from_slice(&start.to_be_bytes());
        offsets.extend_from_slice(&end.to_be_bytes());
    }
    for name in [
        "StorageCapacity",
        "DeletionProtectionEnabled",
        "OpenShardCount",
        "StreamMode",
        "ConsumerCount",
        "RetentionPeriodHours",
        "ReplicasConfigured",
        "UnexpiredSnapshots",
        "PerformanceFloorRequired",
        "ProducerOutageObserved",
    ] {
        let start = u32::try_from(names.len())?;
        names.extend_from_slice(name.as_bytes());
        let end = u32::try_from(names.len())?;
        offsets.extend_from_slice(&start.to_be_bytes());
        offsets.extend_from_slice(&end.to_be_bytes());
    }
    Ok(Record::encode(&capture_map([
        (1, Value::Int(4)),
        (2, Value::Text("offline-test".into())),
        (3, Value::List(vec![])),
        (72, Value::Bytes(names)),
        (73, Value::Bytes(offsets)),
    ])?)?)
}

fn fsx_frames() -> Result<Vec<Vec<u8>>, Box<dyn Error>> {
    const DAY: i64 = 86_400_000;
    let start = i64::try_from(START)?;
    let end = i64::try_from(START + LOOKBACK_MS)?;
    let mut frames = Vec::new();
    for offset in (start..end).step_by(6 * DAY as usize) {
        let until = offset.checked_add(6 * DAY).ok_or("window overflow")?;
        let series = SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "cloudwatch:GetMetricData".to_owned(),
                source_evidence_id: "finding-evidence".to_owned(),
                origin: SampleOrigin::CloudWatchMetric {
                    requested_start_ms: offset,
                    requested_at_ms: until,
                },
                metric_unit: MeterMetricUnit::Bytes,
                scope: MeterScope::Known {
                    id: "stream-a".to_owned(),
                },
                eligibility: MeterEligibility::Eligible,
                completeness: SourceCompleteness::Complete,
            },
            samples: (offset..until)
                .step_by(DAY as usize)
                .map(|timestamp_ms| MeterSample {
                    timestamp_ms,
                    value: if timestamp_ms == end - DAY {
                        96.0 * 1_073_741_824.0
                    } else {
                        79.0 * 1_073_741_824.0
                    },
                })
                .collect(),
        };
        let frame = MeterFrame {
            window: MeterWindow::from_half_open(offset, until, DAY)?,
            watermark_ms: until,
            lag_bound_ms: DAY,
            series: vec![series],
        };
        frames.push(encode_meter(&frame)?);
    }
    Ok(frames)
}

fn kinesis_frames(partial: bool, bytes: f64) -> Result<Vec<Vec<u8>>, Box<dyn Error>> {
    const DAY: i64 = 86_400_000;
    let start = i64::try_from(START)?;
    let end = i64::try_from(START + LOOKBACK_MS)?;
    let mut frames = Vec::new();
    for offset in (start..end).step_by(6 * 86_400_000) {
        let until = offset.checked_add(6 * DAY).ok_or("window overflow")?;
        let series = |unit, value, incomplete| SeriesWire {
            unit: TimestampUnit::Millis,
            provenance: SeriesProvenance {
                source_id: "cloudwatch:GetMetricData".to_owned(),
                source_evidence_id: "finding-evidence".to_owned(),
                origin: SampleOrigin::CloudWatchMetric {
                    requested_start_ms: offset,
                    requested_at_ms: until,
                },
                metric_unit: unit,
                scope: MeterScope::Known {
                    id: "stream-a".to_owned(),
                },
                eligibility: MeterEligibility::Eligible,
                completeness: if incomplete {
                    SourceCompleteness::Partial {
                        explanation: "one missing input partition".to_owned(),
                        evidence_id: "partial-evidence".to_owned(),
                    }
                } else {
                    SourceCompleteness::Complete
                },
            },
            samples: (offset..until)
                .step_by(86_400_000)
                .map(|timestamp_ms| MeterSample {
                    timestamp_ms,
                    value,
                })
                .collect(),
        };
        let frame = MeterFrame {
            window: MeterWindow::from_half_open(offset, until, DAY)?,
            watermark_ms: until,
            lag_bound_ms: DAY,
            series: vec![
                series(MeterMetricUnit::Bytes, bytes, partial && frames.len() == 2),
                series(MeterMetricUnit::Count, 0.0, false),
            ],
        };
        frames.push(encode_meter(&frame)?);
    }
    Ok(frames)
}

fn capture_stored(
    key: ResourceKey,
    fields: impl IntoIterator<Item = (u32, Value)>,
) -> Result<StoredResource, Box<dyn Error>> {
    capture_stored_with_exclusions(key, fields, true)
}

fn capture_stored_with_exclusions(
    key: ResourceKey,
    fields: impl IntoIterator<Item = (u32, Value)>,
    include_exclusion_evidence: bool,
) -> Result<StoredResource, Box<dyn Error>> {
    let mut fields = fields.into_iter().collect::<Vec<_>>();
    if include_exclusion_evidence {
        for (field_id, absent) in [
            (107, Value::Bool(false)),
            (108, Value::Bool(false)),
            (109, Value::Bool(false)),
            (110, Value::Bool(false)),
        ] {
            if !fields.iter().any(|(existing, _)| *existing == field_id) {
                fields.push((field_id, absent));
            }
        }
    }
    Ok(StoredResource {
        key,
        name: None,
        content_hash: ContentHash::from_bytes([3; 32]),
        record: Record::encode(&capture_map(fields)?)?,
        first_seen_ms: 0,
        last_changed_ms: 0,
        tags: vec![],
        tags_truncated: false,
        tag_observation: None,
    })
}

#[test]
fn capture_catalog_id_shift_is_not_treated_as_matching_stored_field_ids()
-> Result<(), Box<dyn Error>> {
    let catalog_record = capture_catalog()?;
    let catalog = Catalog::borrow(catalog_record.as_bytes())?;
    let (finding, key) = setup(
        "AWS::FSx::FileSystem",
        CheckId::FsxStaleCapacity.as_str(),
        PERIOD,
        b"cloudwatch:AWS/FSx/FreeStorageCapacity",
        [8; 32],
    )?;
    let stored = capture_stored(key, [(1, Value::Int(100)), (2, Value::Bool(false))])?;
    let batch = add_fsx_capture(&finding, &stored, Some(catalog))?;
    ensure_eq!(batch.captures().len(), 1);
    let [row] = batch.captures() else {
        return Err("missing FSx assessment".into());
    };
    ensure_eq!(row.observation().finding.resource(), &stored.key);
    ensure_eq!(
        row.assessment().outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    Ok(())
}

fn capture_text_stored(
    key: ResourceKey,
    fields: impl IntoIterator<Item = (&'static str, Value)>,
) -> Result<StoredResource, Box<dyn Error>> {
    let map = fields
        .into_iter()
        .map(|(name, value)| (Key::Name(name.to_owned()), value))
        .collect();
    Ok(StoredResource {
        key,
        name: None,
        content_hash: ContentHash::from_bytes([3; 32]),
        record: Record::encode(&Value::Map(map))?,
        first_seen_ms: 0,
        last_changed_ms: 0,
        tags: vec![],
        tags_truncated: false,
        tag_observation: None,
    })
}

fn add_fsx_capture<'a>(
    finding: &'a Finding,
    stored: &'a StoredResource,
    catalog: Option<Catalog<'a>>,
) -> Result<Wother03Report<'a>, Wother03ReportError> {
    add_fsx_capture_with_measurement(finding, stored, catalog, 96 * 1_073_741_824)
}

fn add_fsx_capture_with_measurement<'a>(
    finding: &'a Finding,
    stored: &'a StoredResource,
    catalog: Option<Catalog<'a>>,
    minimum_free_bytes: u64,
) -> Result<Wother03Report<'a>, Wother03ReportError> {
    let source: &[u8] = b"cloudwatch:AWS/FSx/FreeStorageCapacity";
    let findings = [finding];
    let coverage = [ResourceCoverageEvidence::new(
        &stored.key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&stored.key, source)];
    let bindings = [FindingResourceBinding::new(finding, &stored.key)];
    let dimensions = [MetricDimension {
        name: "FileSystemId",
        value: stored.key.id.as_str(),
    }];
    let metrics = [CapturedMetric {
        identity: MetricIdentity {
            namespace: "AWS/FSx",
            metric_name: "FreeStorageCapacity",
            dimensions: &dimensions,
            resource_key: &stored.key,
        },
        value: MetricValue::MinimumBytes(minimum_free_bytes),
        interval_start_ms: START,
        interval_end_ms: START + LOOKBACK_MS,
        provenance: MetricProvenance::Complete,
    }];
    let capture = CapturedAssessment {
        resource: CapturedResource { stored, catalog },
        metrics: &metrics,
        evidence_reference: EvidenceReference::from_bytes([8; 32]),
        period: PERIOD,
        dependency_scope_complete: true,
        consumer_samples: &[],
    };
    let captures = [capture, capture];
    let input = SectionInput {
        id: "fsx",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: START + LOOKBACK_MS,
    };
    let redaction = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    assess_and_encode_capture_batch(
        input,
        &bindings,
        &captures,
        &redaction,
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )
}

fn add_kinesis_capture<'a>(
    finding: &'a Finding,
    stored: &'a StoredResource,
    catalog: Catalog<'a>,
    records: Option<u64>,
    provenance: MetricProvenance,
    valid_binding: bool,
) -> Result<Wother03Report<'a>, Wother03ReportError> {
    add_kinesis_capture_with_consumers(
        finding,
        stored,
        catalog,
        records,
        provenance,
        valid_binding,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
fn add_kinesis_capture_with_consumers<'a>(
    finding: &'a Finding,
    stored: &'a StoredResource,
    catalog: Catalog<'a>,
    records: Option<u64>,
    provenance: MetricProvenance,
    valid_binding: bool,
    consumer_samples: &[ConsumerSnapshot],
) -> Result<Wother03Report<'a>, Wother03ReportError> {
    let findings = [finding];
    let coverage = [ResourceCoverageEvidence::new(
        &stored.key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&stored.key, SOURCE)];
    let bindings = [FindingResourceBinding::new(finding, &stored.key)];
    let dimensions = [MetricDimension {
        name: "StreamName",
        value: if valid_binding {
            stored.key.id.as_str()
        } else {
            "stream-b"
        },
    }];
    let mut metrics = vec![CapturedMetric {
        identity: MetricIdentity {
            namespace: "AWS/Kinesis",
            metric_name: "IncomingBytes",
            dimensions: &dimensions,
            resource_key: &stored.key,
        },
        value: MetricValue::TotalBytes(0),
        interval_start_ms: START,
        interval_end_ms: START + LOOKBACK_MS,
        provenance,
    }];
    if let Some(records) = records {
        metrics.push(CapturedMetric {
            identity: MetricIdentity {
                namespace: "AWS/Kinesis",
                metric_name: "IncomingRecords",
                dimensions: &dimensions,
                resource_key: &stored.key,
            },
            value: MetricValue::TotalRecords(records),
            interval_start_ms: START,
            interval_end_ms: START + LOOKBACK_MS,
            provenance,
        });
    }
    let captures = [CapturedAssessment {
        resource: CapturedResource {
            stored,
            catalog: Some(catalog),
        },
        metrics: &metrics,
        evidence_reference: EvidenceReference::from_bytes([7; 32]),
        period: PERIOD,
        dependency_scope_complete: true,
        consumer_samples,
    }];
    let input = SectionInput {
        id: "kinesis",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: START + LOOKBACK_MS,
    };
    let redaction = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    assess_and_encode_capture_batch(
        input,
        &bindings,
        &captures,
        &redaction,
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )
}

#[test]
fn capture_path_kinesis_consumer_history_drives_empty_stream_positive_and_rejections()
-> Result<(), Box<dyn Error>> {
    let catalog_record = capture_catalog()?;
    let catalog = Catalog::borrow(catalog_record.as_bytes())?;
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [7; 32],
    )?;
    let stored = capture_stored(
        key.clone(),
        [
            (103, Value::Int(3)),
            (104, Value::Text("PROVISIONED".into())),
            (102, Value::Bool(false)),
            (106, Value::Int(24)),
        ],
    )?;
    let sample = |day: u64, count: u32| ConsumerSnapshot {
        observed_at_ms: START + day * DAY_MS + DAY_MS / 2,
        count,
    };
    let thirty_zero = (0..30).map(|day| sample(day, 0)).collect::<Vec<_>>();
    let report = add_kinesis_capture_with_consumers(
        &finding,
        &stored,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
        &thirty_zero,
    )?;
    let [capture] = report.captures() else {
        return Err("missing kinesis consumer-history capture".into());
    };
    ensure_eq!(
        capture.assessment().outcome(),
        Outcome::Observed {
            id: CheckId::KinesisEmptyStream,
            signal: inventory_assessment::waste::wother03::Signal::KinesisEmpty {
                shard_count: 3,
                mode: StreamMode::Provisioned,
            },
        }
    );

    let mut one_consumer = thirty_zero.clone();
    one_consumer[12] = sample(12, 1);
    let report = add_kinesis_capture_with_consumers(
        &finding,
        &stored,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
        &one_consumer,
    )?;
    let [capture] = report.captures() else {
        return Err("missing kinesis one-consumer capture".into());
    };
    ensure_eq!(capture.assessment().outcome(), Outcome::NotMatched);

    let twenty_nine = &thirty_zero[..29];
    let report = add_kinesis_capture_with_consumers(
        &finding,
        &stored,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
        twenty_nine,
    )?;
    let [capture] = report.captures() else {
        return Err("missing kinesis 29-day capture".into());
    };
    ensure_eq!(
        capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );

    let mut outside = thirty_zero[..29].to_vec();
    outside.push(ConsumerSnapshot {
        observed_at_ms: START - DAY_MS,
        count: 0,
    });
    let report = add_kinesis_capture_with_consumers(
        &finding,
        &stored,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
        &outside,
    )?;
    let [capture] = report.captures() else {
        return Err("missing kinesis outside-window capture".into());
    };
    ensure_eq!(
        capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );
    Ok(())
}

#[test]
fn meter_bridge_uses_the_fsx_minimum_across_the_full_lookback() -> Result<(), Box<dyn Error>> {
    let catalog_record = capture_catalog()?;
    let catalog = Catalog::borrow(catalog_record.as_bytes())?;
    let source: &[u8] = b"cloudwatch:AWS/FSx/FreeStorageCapacity";
    let (finding, key) = setup(
        "AWS::FSx::FileSystem",
        CheckId::FsxStaleCapacity.as_str(),
        PERIOD,
        source,
        [8; 32],
    )?;
    let stored = capture_stored(
        key.clone(),
        [(101, Value::Int(100)), (102, Value::Bool(false))],
    )?;
    let dimensions = [MetricDimension {
        name: "FileSystemId",
        value: "stream-a",
    }];
    let bindings = [MeterMetricBinding {
        series_index: 0,
        identity: MetricIdentity {
            namespace: "AWS/FSx",
            metric_name: "FreeStorageCapacity",
            dimensions: &dimensions,
            resource_key: &stored.key,
        },
    }];
    let findings = [&finding];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source)];
    let finding_resources = [FindingResourceBinding::new(&finding, &key)];
    let input = SectionInput {
        id: "meter-fsx",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: START + LOOKBACK_MS,
    };
    let frames = fsx_frames()?;
    let redaction = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let batch = assess_and_encode_meter_batch(
        input,
        &finding_resources,
        MeterCapture {
            resource: CapturedResource {
                stored: &stored,
                catalog: Some(catalog),
            },
            bindings: &bindings,
            evidence_reference: EvidenceReference::from_bytes([8; 32]),
            period: PERIOD,
            dependency_scope_complete: true,
            consumer_samples: &[],
            frames: &frames.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        },
        &redaction,
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    let [row] = batch.captures() else {
        return Err("missing FSx meter assessment".into());
    };
    ensure_eq!(row.observation().finding.resource(), &stored.key);
    ensure!(matches!(
        row.observation().evidence,
        Evidence::Fsx {
            minimum_free_bytes: Some(84_825_604_096),
            interval_complete: true,
            ..
        }
    ));
    ensure_eq!(row.assessment().outcome(), Outcome::NotMatched);
    Ok(())
}

#[test]
fn meter_bridge_publishes_measured_kinesis_metrics_and_keeps_partial_evidence_unknown()
-> Result<(), Box<dyn Error>> {
    let catalog_record = capture_catalog()?;
    let catalog = Catalog::borrow(catalog_record.as_bytes())?;
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [7; 32],
    )?;
    let stored = capture_stored(
        key.clone(),
        [
            (103, Value::Int(3)),
            (104, Value::Text("PROVISIONED".into())),
            (105, Value::Int(0)),
            (102, Value::Bool(false)),
            (106, Value::Int(24)),
        ],
    )?;
    let dimensions = [MetricDimension {
        name: "StreamName",
        value: "stream-a",
    }];
    let bindings = [
        MeterMetricBinding {
            series_index: 0,
            identity: MetricIdentity {
                namespace: "AWS/Kinesis",
                metric_name: "IncomingBytes",
                dimensions: &dimensions,
                resource_key: &stored.key,
            },
        },
        MeterMetricBinding {
            series_index: 1,
            identity: MetricIdentity {
                namespace: "AWS/Kinesis",
                metric_name: "IncomingRecords",
                dimensions: &dimensions,
                resource_key: &stored.key,
            },
        },
    ];
    let findings = [&finding];
    let coverage = [ResourceCoverageEvidence::new(
        &stored.key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&stored.key, SOURCE)];
    let finding_resources = [FindingResourceBinding::new(&finding, &stored.key)];
    let input = || SectionInput {
        id: "meter-kinesis",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: START + LOOKBACK_MS,
    };
    let redaction = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let capture = |frames: &[&[u8]]| {
        assess_and_encode_meter_batch(
            input(),
            &finding_resources,
            MeterCapture {
                resource: CapturedResource {
                    stored: &stored,
                    catalog: Some(catalog),
                },
                bindings: &bindings,
                evidence_reference: EvidenceReference::from_bytes([7; 32]),
                period: PERIOD,
                dependency_scope_complete: true,
                consumer_samples: &[],
                frames,
            },
            &redaction,
            CurrencyCode::new("USD")?,
            BillingPeriod::Monthly,
        )
    };
    let busy = kinesis_frames(false, 10.0)?;
    let mut windows = busy.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let batch = capture(&windows)?;
    let view = batch.view();
    let [busy_row] = batch.captures() else {
        return Err("missing busy stream".into());
    };
    ensure_eq!(busy_row.observation().finding.resource(), &stored.key);
    ensure!(matches!(
        busy_row.observation().evidence,
        Evidence::Kinesis {
            incoming_bytes: Some(300),
            incoming_records: Some(0),
            interval_complete: true,
            ..
        }
    ));
    ensure_eq!(busy_row.assessment().outcome(), Outcome::NotMatched);
    let projection = savings_projection(&view, busy_row.observation());
    ensure_eq!(projection.assessment().outcome(), Outcome::NotMatched);
    ensure_eq!(projection.resource_key(), &stored.key);

    windows.swap(1, 2);
    ensure!(matches!(
        capture(&windows),
        Err(Wother03ReportError::Meter(
            MeterCaptureError::WindowMismatch
        ))
    ));
    windows.swap(1, 2);
    let shortened = windows.get(1..).ok_or("missing windows")?;
    ensure!(matches!(
        capture(shortened),
        Err(Wother03ReportError::Meter(
            MeterCaptureError::WindowMismatch
        ))
    ));
    let empty_frames = capture(&[]);
    ensure!(matches!(
        empty_frames,
        Err(Wother03ReportError::Meter(MeterCaptureError::InvalidWindow))
    ));
    let partial = kinesis_frames(true, 0.0)?;
    let batch = capture(&partial.iter().map(Vec::as_slice).collect::<Vec<_>>())?;
    let view = batch.view();
    let [row] = batch.captures() else {
        return Err("missing partial assessment".into());
    };
    ensure_eq!(row.observation().finding.resource(), &stored.key);
    ensure!(matches!(
        row.observation().evidence,
        Evidence::Kinesis {
            incoming_bytes: None,
            incoming_records: None,
            interval_complete: false,
            ..
        }
    ));
    ensure_eq!(
        savings_projection(&view, row.observation()).unpriced_reason(),
        Some(UnknownReason::IncompleteObservationInterval)
    );
    ensure!(batch.savings_csv().contains(UNKNOWN_SAVINGS_COVERAGE));
    ensure!(!batch.savings_csv().contains(",0,"));
    let malformed_frames = partial
        .iter()
        .take(4)
        .map(Vec::as_slice)
        .collect::<Vec<_>>();
    ensure!(matches!(
        capture(&malformed_frames),
        Err(Wother03ReportError::Meter(
            MeterCaptureError::WindowMismatch
        ))
    ));
    let idle = kinesis_frames(false, 0.0)?;
    let batch = capture(&idle.iter().map(Vec::as_slice).collect::<Vec<_>>())?;
    let view = batch.view();
    let [row] = batch.captures() else {
        return Err("missing recovered assessment".into());
    };
    ensure_eq!(row.observation().finding.resource(), &stored.key);
    ensure_eq!(
        row.assessment().outcome(),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );
    ensure_eq!(
        savings_projection(&view, row.observation()).unpriced_reason(),
        Some(UnknownReason::IncompleteConsumerHistory)
    );
    ensure!(batch.savings_csv().contains(UNKNOWN_SAVINGS_COVERAGE));
    ensure!(!batch.savings_csv().contains(",0,"));
    Ok(())
}

#[test]
fn unrelated_kinesis_metric_keeps_missing_policy_evidence_visible() -> Result<(), Box<dyn Error>> {
    let catalog_record = capture_catalog()?;
    let catalog = Catalog::borrow(catalog_record.as_bytes())?;
    let source: &[u8] = SOURCE;
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        source,
        [7; 32],
    )?;
    let stored = capture_stored(
        key.clone(),
        [
            (103, Value::Int(3)),
            (104, Value::Text("PROVISIONED".into())),
            (105, Value::Int(0)),
            (102, Value::Bool(false)),
            (106, Value::Int(24)),
        ],
    )?;
    let dimensions = [MetricDimension {
        name: "StreamName",
        value: "stream-a",
    }];
    let metrics = [CapturedMetric {
        identity: MetricIdentity {
            namespace: "AWS/Kinesis",
            metric_name: "OutgoingBytes",
            dimensions: &dimensions,
            resource_key: &stored.key,
        },
        value: MetricValue::TotalBytes(123),
        interval_start_ms: START,
        interval_end_ms: START + LOOKBACK_MS,
        provenance: MetricProvenance::Complete,
    }];
    let captures = [CapturedAssessment {
        resource: CapturedResource {
            stored: &stored,
            catalog: Some(catalog),
        },
        metrics: &metrics,
        evidence_reference: EvidenceReference::from_bytes([7; 32]),
        period: PERIOD,
        dependency_scope_complete: true,
        consumer_samples: &[],
    }];
    let findings = [&finding];
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&key, source)];
    let finding_resources = [FindingResourceBinding::new(&finding, &key)];
    let input = SectionInput {
        id: "kinesis-unrelated-metric",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: START + LOOKBACK_MS,
    };
    let report = assess_and_encode_capture_batch(
        input,
        &finding_resources,
        &captures,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    let [row] = report.captures() else {
        return Err("missing assessment for unrelated Kinesis metric".into());
    };
    ensure_eq!(row.observation().finding.resource(), &stored.key);
    ensure!(matches!(
        row.observation().evidence,
        Evidence::Kinesis {
            incoming_bytes: None,
            incoming_records: None,
            interval_complete: true,
            ..
        }
    ));
    ensure_eq!(
        row.assessment().outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    ensure!(report.savings_csv().contains(UNKNOWN_SAVINGS_COVERAGE));
    ensure!(!report.savings_csv().contains(",0,"));
    Ok(())
}

#[test]
fn typed_capture_drives_real_view_assessment_and_savings_consumers() -> Result<(), Box<dyn Error>> {
    let catalog_record = capture_catalog()?;
    let catalog = Catalog::borrow(catalog_record.as_bytes())?;
    let (fsx_finding, fsx_key) = setup(
        "AWS::FSx::FileSystem",
        CheckId::FsxStaleCapacity.as_str(),
        PERIOD,
        b"cloudwatch:AWS/FSx/FreeStorageCapacity",
        [8; 32],
    )?;
    let (kinesis_finding, kinesis_key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [7; 32],
    )?;
    let fsx = capture_stored(fsx_key, [(101, Value::Int(100)), (102, Value::Bool(false))])?;
    let kinesis = capture_stored(
        kinesis_key.clone(),
        [
            (103, Value::Int(3)),
            (104, Value::Text("PROVISIONED".into())),
            (105, Value::Int(0)),
            (102, Value::Bool(false)),
            (106, Value::Int(24)),
        ],
    )?;
    let adverse = capture_stored(
        kinesis_key,
        [
            (103, Value::Int(3)),
            (104, Value::Text("PROVISIONED".into())),
            (105, Value::Int(0)),
            (102, Value::Bool(false)),
        ],
    )?;

    let fsx_batch = add_fsx_capture(&fsx_finding, &fsx, Some(catalog))?;
    let kinesis_batch = add_kinesis_capture(
        &kinesis_finding,
        &kinesis,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
    )?;
    let fsx_assessed = fsx_batch.captures();
    let kinesis_assessed = kinesis_batch.captures();
    ensure_eq!(fsx_assessed.len(), 1);
    ensure_eq!(kinesis_assessed.len(), 1);
    let fsx_capture = fsx_assessed.first().ok_or("missing FSx assessment")?;
    let kinesis_capture = kinesis_assessed
        .first()
        .ok_or("missing Kinesis assessment")?;
    ensure_eq!(fsx_capture.observation().finding.resource(), &fsx.key);
    ensure_eq!(
        kinesis_capture.observation().finding.resource(),
        &kinesis.key
    );
    let missing_records_report = add_kinesis_capture(
        &kinesis_finding,
        &kinesis,
        catalog,
        None,
        MetricProvenance::Complete,
        true,
    )?;
    let [missing_records_capture] = missing_records_report.captures() else {
        return Err("missing-records Kinesis capture was not retained".into());
    };
    ensure_eq!(
        missing_records_capture.observation().finding.resource(),
        &kinesis.key
    );
    ensure_eq!(
        missing_records_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    ensure_eq!(
        missing_records_report.savings_csv(),
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    ensure!(!missing_records_report.savings_csv().contains(",0,"));

    let recovered_records_report = add_kinesis_capture(
        &kinesis_finding,
        &kinesis,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
    )?;
    let [recovered_records_capture] = recovered_records_report.captures() else {
        return Err("recovered Kinesis capture was not retained".into());
    };
    ensure_eq!(
        recovered_records_capture.observation().finding.resource(),
        &kinesis.key
    );
    ensure_eq!(
        recovered_records_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );
    ensure_eq!(
        recovered_records_report.savings_csv(),
        kinesis_batch.savings_csv()
    );

    let mismatched_subject_capture = add_kinesis_capture(
        &kinesis_finding,
        &kinesis,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        false,
    );
    ensure!(mismatched_subject_capture.is_err());

    ensure_eq!(
        fsx_capture.assessment().outcome(),
        Outcome::Observed {
            id: CheckId::FsxStaleCapacity,
            signal: Signal::FsxCapacityUnderused {
                free_bytes: 96 * 1_073_741_824,
                capacity_bytes: 100 * 1_073_741_824,
            },
        }
    );
    ensure_eq!(
        fsx_capture.assessment().price_component(),
        inventory_assessment::waste::wother03::PriceComponent::NotApplicable
    );

    let rejected_fsx = capture_stored(fsx.key.clone(), [(102, Value::Bool(false))])?;
    let rejected_fsx_report = add_fsx_capture(&fsx_finding, &rejected_fsx, Some(catalog))?;
    let [rejected_fsx_capture] = rejected_fsx_report.captures() else {
        return Err("missing rejected FSx assessment".into());
    };
    ensure_eq!(
        rejected_fsx_capture.observation().finding.resource(),
        &rejected_fsx.key
    );
    ensure_eq!(
        rejected_fsx_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    ensure_eq!(
        rejected_fsx_report.savings_csv(),
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let recovered_fsx = add_fsx_capture(&fsx_finding, &fsx, Some(catalog))?;
    let [recovered_fsx_capture] = recovered_fsx.captures() else {
        return Err("missing recovered FSx assessment".into());
    };
    ensure_eq!(
        recovered_fsx_capture.observation().finding.resource(),
        &fsx.key
    );
    ensure_eq!(
        recovered_fsx_capture.assessment().outcome(),
        fsx_capture.assessment().outcome()
    );
    ensure_eq!(recovered_fsx.savings_csv(), fsx_batch.savings_csv());

    let replica_fsx = capture_stored(
        fsx.key.clone(),
        [
            (101, Value::Int(100)),
            (102, Value::Bool(false)),
            (107, Value::Bool(true)),
        ],
    )?;
    let replica_report = add_fsx_capture(&fsx_finding, &replica_fsx, Some(catalog))?;
    let [replica_capture] = replica_report.captures() else {
        return Err("missing replica-excluded FSx assessment".into());
    };
    ensure_eq!(replica_capture.assessment().outcome(), Outcome::NotMatched);
    ensure_eq!(replica_report.savings_csv(), SAVINGS_CSV_HEADER);

    for (field_id, label) in [(108, "snapshot"), (109, "performance-floor")] {
        let excluded_fsx = capture_stored(
            fsx.key.clone(),
            [
                (101, Value::Int(100)),
                (102, Value::Bool(false)),
                (field_id, Value::Bool(true)),
            ],
        )?;
        let excluded_report = add_fsx_capture(&fsx_finding, &excluded_fsx, Some(catalog))?;
        let [excluded_capture] = excluded_report.captures() else {
            return Err(format!("missing {label}-excluded FSx assessment").into());
        };
        ensure_eq!(excluded_capture.assessment().outcome(), Outcome::NotMatched);
        ensure_eq!(excluded_report.savings_csv(), SAVINGS_CSV_HEADER);
    }

    let missing_exclusion_fsx = capture_stored_with_exclusions(
        fsx.key.clone(),
        [(101, Value::Int(100)), (102, Value::Bool(false))],
        false,
    )?;
    let missing_exclusion_report =
        add_fsx_capture(&fsx_finding, &missing_exclusion_fsx, Some(catalog))?;
    let [missing_exclusion_capture] = missing_exclusion_report.captures() else {
        return Err("missing incomplete-exclusion FSx assessment".into());
    };
    ensure_eq!(
        missing_exclusion_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    ensure!(!missing_exclusion_report.savings_csv().contains(",0,"));

    let protected_fsx = capture_stored(
        fsx.key.clone(),
        [(101, Value::Int(100)), (102, Value::Bool(true))],
    )?;
    let protected_report = add_fsx_capture(&fsx_finding, &protected_fsx, Some(catalog))?;
    let [protected_capture] = protected_report.captures() else {
        return Err("missing protected FSx assessment".into());
    };
    ensure_eq!(
        protected_capture.observation().finding.resource(),
        &protected_fsx.key
    );
    ensure_eq!(
        protected_capture.assessment().outcome(),
        Outcome::NotMatched
    );
    ensure_eq!(protected_report.savings_csv(), SAVINGS_CSV_HEADER);

    ensure_eq!(
        kinesis_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );
    let active_kinesis = capture_stored(
        kinesis.key.clone(),
        [
            (103, Value::Int(3)),
            (104, Value::Text("PROVISIONED".into())),
            (105, Value::Int(1)),
            (102, Value::Bool(false)),
            (106, Value::Int(24)),
        ],
    )?;
    let active_report = add_kinesis_capture(
        &kinesis_finding,
        &active_kinesis,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
    )?;
    let [active_capture] = active_report.captures() else {
        return Err("missing active-consumer Kinesis assessment".into());
    };
    ensure_eq!(
        active_capture.observation().finding.resource(),
        &active_kinesis.key
    );
    ensure_eq!(active_capture.assessment().outcome(), Outcome::NotMatched);
    ensure_eq!(
        active_capture.assessment().check_id(),
        CheckId::KinesisEmptyStream
    );
    ensure_eq!(active_report.savings_csv(), SAVINGS_CSV_HEADER);
    ensure!(!active_report.savings_csv().contains(",0,"));

    let producer_outage = capture_stored(
        kinesis.key.clone(),
        [
            (103, Value::Int(3)),
            (104, Value::Text("PROVISIONED".into())),
            (105, Value::Int(0)),
            (102, Value::Bool(false)),
            (106, Value::Int(24)),
            (110, Value::Bool(true)),
        ],
    )?;
    let producer_outage_report = add_kinesis_capture(
        &kinesis_finding,
        &producer_outage,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
    )?;
    let [producer_outage_capture] = producer_outage_report.captures() else {
        return Err("missing producer-outage Kinesis assessment".into());
    };
    ensure_eq!(
        producer_outage_capture.assessment().outcome(),
        Outcome::NotMatched
    );
    ensure_eq!(producer_outage_report.savings_csv(), SAVINGS_CSV_HEADER);

    let missing_producer_health = capture_stored_with_exclusions(
        kinesis.key.clone(),
        [
            (103, Value::Int(3)),
            (104, Value::Text("PROVISIONED".into())),
            (105, Value::Int(0)),
            (102, Value::Bool(false)),
            (106, Value::Int(24)),
        ],
        false,
    )?;
    let missing_producer_report = add_kinesis_capture(
        &kinesis_finding,
        &missing_producer_health,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
    )?;
    let [missing_producer_capture] = missing_producer_report.captures() else {
        return Err("missing incomplete-producer-health assessment".into());
    };
    ensure_eq!(
        missing_producer_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    ensure!(
        missing_producer_report
            .savings_csv()
            .contains(UNKNOWN_SAVINGS_COVERAGE)
    );
    ensure!(!missing_producer_report.savings_csv().contains(",0,"));

    ensure_eq!(
        fsx_capture.assessment().price_component(),
        inventory_assessment::waste::wother03::PriceComponent::NotApplicable
    );
    ensure_eq!(
        fsx_batch.savings_csv(),
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    ensure!(
        kinesis_batch
            .savings_csv()
            .contains(UNKNOWN_SAVINGS_COVERAGE)
    );
    ensure!(!kinesis_batch.savings_csv().contains(",0,"));

    let text_fsx = capture_text_stored(
        fsx.key.clone(),
        [
            ("StorageCapacity", Value::Int(100)),
            ("DeletionProtectionEnabled", Value::Bool(false)),
        ],
    )?;
    let text_batch = add_fsx_capture(&fsx_finding, &text_fsx, None)?;
    let text_capture = text_batch
        .captures()
        .first()
        .ok_or("missing text assessment")?;
    let text_view = text_batch.view();
    ensure_eq!(
        savings_projection(&text_view, text_capture.observation()).check_id(),
        CheckId::FsxStaleCapacity
    );

    let adverse_assessed = add_kinesis_capture(
        &kinesis_finding,
        &adverse,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
    )?;
    ensure_eq!(adverse_assessed.captures().len(), 1);
    let adverse_capture = adverse_assessed
        .captures()
        .first()
        .ok_or("missing adverse assessment")?;
    ensure_eq!(
        adverse_capture.observation().finding.resource(),
        &adverse.key
    );
    ensure_eq!(
        adverse_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::MissingRequiredField)
    );
    ensure_eq!(
        adverse_assessed.savings_csv(),
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let recovery_assessed = add_kinesis_capture(
        &kinesis_finding,
        &kinesis,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
    )?;
    let recovery_capture = recovery_assessed
        .captures()
        .first()
        .ok_or("missing recovery assessment")?;
    ensure_eq!(
        recovery_capture.observation().finding.resource(),
        &kinesis.key
    );
    ensure_eq!(
        recovery_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );
    let recovery_view = recovery_assessed.view();
    let recovery_projection = savings_projection(recovery_view, recovery_capture.observation());
    ensure_eq!(
        recovery_projection.unpriced_reason(),
        Some(UnknownReason::IncompleteConsumerHistory)
    );
    ensure_eq!(recovery_projection.resource_key(), &kinesis.key);

    let unknown = add_kinesis_capture(
        &kinesis_finding,
        &kinesis,
        catalog,
        Some(0),
        MetricProvenance::Unknown,
        true,
    )?;
    let [unknown] = unknown.captures() else {
        return Err("missing unknown assessment".into());
    };
    ensure_eq!(unknown.observation().finding.resource(), &kinesis.key);
    ensure_eq!(
        unknown.assessment().outcome(),
        Outcome::Unknown(UnknownReason::IncompleteObservationInterval)
    );

    let malformed = add_kinesis_capture(
        &kinesis_finding,
        &kinesis,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        false,
    );
    let after_rejection = add_kinesis_capture(
        &kinesis_finding,
        &kinesis,
        catalog,
        Some(0),
        MetricProvenance::Complete,
        true,
    )?;
    let [recovered_capture] = after_rejection.captures() else {
        return Err("missing post-rejection assessment".into());
    };
    ensure_eq!(
        recovered_capture.observation().finding.resource(),
        &kinesis.key
    );
    ensure_eq!(
        recovered_capture.assessment().outcome(),
        Outcome::Unknown(UnknownReason::IncompleteConsumerHistory)
    );
    ensure!(matches!(
        malformed,
        Err(Wother03ReportError::Batch(AssessmentBatchError::Capture(
            CaptureError::InvalidMetricBinding
        )))
    ));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0303),
        ..ProptestConfig::default()
    })]

    #[test]
    fn fsx_report_boundary_matches_widened_threshold_oracle(
        (capacity_gib, free_bytes) in (1_u64..=20).prop_flat_map(|units| {
            const GIB: u64 = 1_073_741_824;
            let capacity_gib = units * 5;
            let capacity_bytes = capacity_gib * GIB;
            let threshold = capacity_bytes - capacity_bytes / 5;
            (
                Just(capacity_gib),
                prop_oneof![
                    Just(threshold - 1),
                    Just(threshold),
                    Just(threshold + 1),
                    0_u64..=capacity_bytes,
                ],
            )
        }),
    ) {
        const GIB: u64 = 1_073_741_824;
        let catalog_record = capture_catalog()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let catalog = Catalog::borrow(catalog_record.as_bytes())
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let (finding, key) = setup(
            "AWS::FSx::FileSystem",
            CheckId::FsxStaleCapacity.as_str(),
            PERIOD,
            b"cloudwatch:AWS/FSx/FreeStorageCapacity",
            [8; 32],
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let capacity = i64::try_from(capacity_gib)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let stored = capture_stored(
            key,
            [(101, Value::Int(capacity)), (102, Value::Bool(false))],
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let report = add_fsx_capture_with_measurement(
            &finding,
            &stored,
            Some(catalog),
            free_bytes,
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let [capture] = report.captures() else {
            return Err(TestCaseError::fail("FSx report omitted the policy capture"));
        };
        let capacity_bytes = capacity_gib * GIB;
        let expected = if free_bytes >= capacity_bytes - capacity_bytes / 5 {
            Outcome::Observed {
                id: CheckId::FsxStaleCapacity,
                signal: Signal::FsxCapacityUnderused {
                    free_bytes,
                    capacity_bytes,
                },
            }
        } else {
            Outcome::NotMatched
        };
        prop_assert!(capture.assessment().check_id() == CheckId::FsxStaleCapacity,
            "capture check ID mismatch");
        prop_assert!(capture.assessment().outcome() == expected,
            "capture outcome differs from widened threshold oracle");
    }
}

#[test]
fn bad_field_id_fails_registry_lookup_not_bypass() -> Result<(), Box<dyn Error>> {
    let catalog_record = capture_catalog()?;
    let catalog = Catalog::borrow(catalog_record.as_bytes())?;
    let (fsx_finding, fsx_key) = setup(
        "AWS::FSx::FileSystem",
        CheckId::FsxStaleCapacity.as_str(),
        PERIOD,
        b"cloudwatch:AWS/FSx/FreeStorageCapacity",
        [8; 32],
    )?;
    let unregistered =
        capture_stored(fsx_key, [(111, Value::Int(100)), (112, Value::Bool(false))])?;
    let assessed = add_fsx_capture(&fsx_finding, &unregistered, Some(catalog));
    ensure!(matches!(
        assessed,
        Err(Wother03ReportError::Batch(AssessmentBatchError::Capture(
            CaptureError::Catalog
        )))
    ));
    Ok(())
}

#[test]
fn eur_annual_unpriced_row_is_rejected() -> Result<(), Box<dyn Error>> {
    let (finding, key) = setup(
        "AWS::Kinesis::Stream",
        KINESIS_EMPTY_STREAM_ID,
        PERIOD,
        SOURCE,
        [7; 32],
    )?;
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let links = [(&key, SOURCE)];
    let findings = [&finding];
    let view = view_for(&findings, SectionStatus::Complete, &coverage, &links)?;
    let current = view.findings().next().ok_or("missing current finding")?;
    let projection = savings_projection(&view, observation(current, 7));
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )?;
    assert!(
        encode_current_savings_csv(
            &view,
            &safe,
            &[projection],
            CurrencyCode::new("EUR")?,
            BillingPeriod::Annual
        )
        .is_err()
    );
    assert!(
        encode_current_savings_csv(
            &view,
            &safe,
            &[projection],
            CurrencyCode::new("USD")?,
            BillingPeriod::Monthly
        )
        .is_ok()
    );
    Ok(())
}
