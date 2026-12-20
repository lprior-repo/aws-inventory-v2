use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, CurrencyCode, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wother03::{
    CheckId, Evidence, KINESIS_EMPTY_STREAM_ID, LOOKBACK_MS, Observation, Outcome, POLICIES,
    ProjectionError, Signal, StreamMode, UnknownReason, assess, encode_current_savings_csv,
    savings_projection,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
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
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        START + LOOKBACK_MS,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    let finding = Finding::new(
        rule.as_bytes(),
        b"1",
        b"stream-a",
        source,
        EvidenceReference::from_bytes(reference),
        period,
        envelope,
    )?;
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
            active_consumers: Some(0),
            deletion_protected: Some(false),
            retention_hours: Some(24),
        },
    }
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
        active_consumers: Some(0),
        deletion_protected: Some(false),
        retention_hours: Some(24),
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
        Outcome::Unknown(UnknownReason::IncompleteObservationInterval)
    );
    ensure_eq!(
        no_interval.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::IncompleteObservationInterval
        )
    );
    let interval_projection = savings_projection(&view, short_interval);
    ensure_eq!(
        interval_projection.unpriced_reason(),
        Some(UnknownReason::IncompleteObservationInterval)
    );
    let interval_csv = encode_current_savings_csv(
        &view,
        &safe,
        &[interval_projection],
        CurrencyCode::new("USD")?,
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        interval_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let mut removed_scope_observation = valid;
    removed_scope_observation.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: false,
        active_consumers: Some(0),
        deletion_protected: Some(false),
        retention_hours: Some(24),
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
    let (finding, key) = setup(
        "AWS::FSx::FileSystem",
        POLICIES[0].id.as_str(),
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

    let mut below_threshold = input;
    below_threshold.evidence = Evidence::Fsx {
        capacity_gib: Some(100),
        minimum_free_bytes: Some(89 * 1_073_741_824),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
    };
    ensure_eq!(assess(below_threshold).outcome(), Outcome::NotMatched);
    ensure_eq!(
        savings_projection(&view, below_threshold)
            .csv_recommendation(CurrencyCode::new("USD")?, BillingPeriod::Monthly,),
        Err(ProjectionError::NotObserved)
    );

    let mut incomplete_quantity = input;
    incomplete_quantity.evidence = Evidence::Fsx {
        capacity_gib: None,
        minimum_free_bytes: Some(96),
        interval_complete: true,
        dependency_scope_complete: true,
        protected: Some(false),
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

    let mut on_demand = valid;
    on_demand.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: None,
        mode: Some(StreamMode::OnDemand),
        interval_complete: true,
        dependency_scope_complete: true,
        active_consumers: Some(0),
        deletion_protected: Some(false),
        retention_hours: Some(24),
    };
    let on_demand_result = assess(on_demand);
    let on_demand_projection = savings_projection(&view, on_demand);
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
        active_consumers: Some(0),
        deletion_protected: Some(true),
        retention_hours: Some(24),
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
        active_consumers: Some(1),
        deletion_protected: Some(false),
        retention_hours: Some(24),
    };
    ensure_eq!(assess(adverse).outcome(), Outcome::NotMatched);

    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(1),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        active_consumers: Some(0),
        deletion_protected: Some(false),
        retention_hours: Some(24),
    };
    ensure_eq!(assess(adverse).outcome(), Outcome::NotMatched);

    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: true,
        active_consumers: Some(0),
        deletion_protected: Some(false),
        retention_hours: Some(25),
    };
    ensure_eq!(assess(adverse).outcome(), Outcome::NotMatched);

    adverse.evidence = Evidence::Kinesis {
        incoming_bytes: Some(0),
        incoming_records: Some(0),
        shard_count: Some(3),
        mode: Some(StreamMode::Provisioned),
        interval_complete: true,
        dependency_scope_complete: false,
        active_consumers: Some(0),
        deletion_protected: Some(false),
        retention_hours: Some(24),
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
        active_consumers: Some(0),
        deletion_protected: Some(false),
        retention_hours: Some(24),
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
        Outcome::Unknown(UnknownReason::IncompleteObservationInterval)
    );
    ensure_eq!(
        removed_interval.price_component(),
        inventory_assessment::waste::wother03::PriceComponent::Unpriced(
            UnknownReason::IncompleteObservationInterval
        )
    );
    Ok(())
}
