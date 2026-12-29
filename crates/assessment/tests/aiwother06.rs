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

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Finding, ReasonCode,
};
use inventory_assessment::evidence::meter::{
    MetricUnit, ResourceEligibility, ResourceScope, SampleOrigin, SeriesProvenance,
    SourceCompleteness,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wother06::{
    CheckId, Classification, Evidence, LOOKBACK_DAYS, NotAssessedReason, ResourceKind, classify,
    cleanup_guidance, observation, projection, rule_for,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const PERIOD: u64 = 1;
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const DAY_MS: u64 = 86_400_000;
const LOOKBACK_MS: u64 = 30 * DAY_MS;
const MQ: CheckId = CheckId::UnusedMqBroker;
const DOCDB: CheckId = CheckId::IdleDocumentDbCluster;

macro_rules! ensure {
    ($condition:expr) => {
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)).into());
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr) => {
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(format!(
                "assertion failed: {} == {}; left={left:?}, right={right:?}",
                stringify!($left),
                stringify!($right)
            )
            .into());
        }
    };
}

fn resource_key(check: CheckId) -> Result<ResourceKey, Box<dyn Error>> {
    let (kind, id) = match check {
        MQ => ("AWS::AmazonMQ::Broker", "b-wother06"),
        DOCDB => ("AWS::DocDB::DBCluster", "docdb-wother06"),
    };
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn subject(check: CheckId) -> &'static [u8] {
    match check {
        MQ => projection::SUBJECT_MQ,
        DOCDB => projection::SUBJECT_DOCDB,
    }
}

fn valid_value(check: CheckId) -> i64 {
    match check {
        MQ => 0,
        DOCDB => 1000,
    }
}

fn active_value(check: CheckId) -> i64 {
    match check {
        MQ => 1000,
        DOCDB => 1001,
    }
}

fn series(
    check: CheckId,
    resource: &ResourceKey,
    value_milli: i64,
) -> Result<
    (
        SeriesProvenance,
        Vec<observation::DailyMetricObservation>,
        u64,
    ),
    Box<dyn Error>,
> {
    let window_start_ms = OBSERVED_AT_MS
        .checked_sub(LOOKBACK_MS)
        .ok_or("fixture window underflow")?;
    let mut observations = Vec::new();
    observations.try_reserve_exact(usize::from(LOOKBACK_DAYS))?;
    for index in 0..usize::from(LOOKBACK_DAYS) {
        let offset = u64::try_from(index)?
            .checked_mul(DAY_MS)
            .ok_or("fixture day overflow")?;
        observations.push(observation::DailyMetricObservation {
            day_start_ms: window_start_ms
                .checked_add(offset)
                .ok_or("fixture timestamp overflow")?,
            value_milli,
        });
    }
    let (source_id, metric_unit) = match check {
        MQ => (
            "cloudwatch:AWS/AmazonMQ:CurrentConnectionsCount:Maximum",
            MetricUnit::Count,
        ),
        DOCDB => (
            "cloudwatch:AWS/DocDB:CPUUtilization:Maximum",
            MetricUnit::Percent,
        ),
    };
    let provenance = SeriesProvenance {
        source_id: source_id.to_owned(),
        source_evidence_id: "response/aiwother06".to_owned(),
        origin: SampleOrigin::CloudWatchMetric {
            requested_start_ms: i64::try_from(window_start_ms)?,
            requested_at_ms: i64::try_from(OBSERVED_AT_MS)?,
        },
        metric_unit,
        scope: ResourceScope::Known {
            id: resource.id.as_str().to_owned(),
        },
        eligibility: ResourceEligibility::Eligible,
        completeness: SourceCompleteness::Complete,
    };
    Ok((provenance, observations, window_start_ms))
}

fn intake<'a>(
    check: CheckId,
    provenance: &'a SeriesProvenance,
    resource: ResourceKey,
    window_start_ms: u64,
    observations: &[observation::DailyMetricObservation],
    cleanup_blocked: bool,
) -> Result<(Evidence, projection::ObservationProvenance<'a>), Box<dyn Error>> {
    Ok(observation::evidence_from_daily_series(
        check,
        provenance,
        resource,
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        cleanup_blocked,
        observations,
    )?)
}

fn candidate<'a>(
    check: CheckId,
    provenance: &'a SeriesProvenance,
    resource: &'a ResourceKey,
    window_start_ms: u64,
    observations: &'a [observation::DailyMetricObservation],
    cleanup_blocked: bool,
) -> projection::CurrentObservation<'a> {
    projection::CurrentObservation {
        check,
        provenance,
        resource,
        period: PERIOD,
        window_start_ms,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        cleanup_blocked,
        observations,
    }
}

fn bound_report<'a>(
    keys: &'a [ResourceKey],
    findings: &'a [&'a Finding],
    bindings: &'a [FindingResourceBinding<'a>],
    source: &'a [u8],
) -> Result<(AssessmentView<'a>, ShareSafeReport<'a>), Box<dyn Error>> {
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| {
            let finding = findings
                .iter()
                .find(|finding| finding.subject_key() == key.id.as_str().as_bytes());
            let eligibility = finding
                .map(|finding| finding.envelope().context().eligibility())
                .unwrap_or(Eligibility::Eligible);
            let evidence_source = finding
                .map(|finding| finding.evidence_source())
                .unwrap_or(source);
            ResourceCoverageEvidence::new(key, eligibility, true, evidence_source)
        })
        .collect();
    let links: Vec<_> = keys
        .iter()
        .map(|key| {
            let evidence_source = findings
                .iter()
                .find(|finding| finding.subject_key() == key.id.as_str().as_bytes())
                .map(|finding| finding.evidence_source())
                .unwrap_or(source);
            (key, evidence_source)
        })
        .collect();
    let unknown_count = u32::try_from(
        coverage
            .iter()
            .filter(|item| item.eligibility() == Eligibility::Unknown)
            .count(),
    )?;
    let eligible_count = u32::try_from(
        coverage
            .iter()
            .filter(|item| item.eligibility() == Eligibility::Eligible)
            .count(),
    )?;
    let default_count = u32::try_from(
        coverage
            .iter()
            .filter(|item| item.eligibility() == Eligibility::DefaultResource)
            .count(),
    )?;
    let eligible_resources = if unknown_count == 0 {
        ResourceDenominator::Known {
            eligible: eligible_count,
            observed: eligible_count,
        }
    } else {
        ResourceDenominator::Unknown
    };
    let default_resources = if unknown_count == 0 {
        ResourceDenominator::Known {
            eligible: default_count,
            observed: default_count,
        }
    } else {
        ResourceDenominator::Unknown
    };
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "aiwother06",
            status: SectionStatus::Partial,
            findings,
            eligible_resources,
            default_resources,
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        bindings,
    )?;
    let assessment = builder.finish();
    let safe_report = share_view(&assessment, &RedactionPolicy::new(&[], &[], &[]))?;
    Ok((assessment, safe_report))
}

fn assert_unpriced_finding(
    finding: &Finding,
    check: CheckId,
    subject: &[u8],
) -> Result<(), Box<dyn Error>> {
    ensure_eq!(finding.rule_id(), check.as_str().as_bytes());
    ensure_eq!(finding.subject_key(), subject);
    ensure_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
    ensure_eq!(
        finding.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    ensure_eq!(finding.envelope().reason_code(), ReasonCode::FieldAbsent);
    Ok(())
}

fn assert_unpriced_input(
    input: &SavingsRecommendationInput<'_>,
    finding: &Finding,
) -> Result<(), Box<dyn Error>> {
    ensure_eq!(input.finding_id(), finding.stable_id());
    ensure_eq!(
        input.evidence_reference(),
        finding.selected_provenance().evidence_reference()
    );
    ensure_eq!(input.evidence_period(), finding.period());
    ensure!(input.amount().is_none());
    ensure_eq!(input.currency().as_str(), "USD");
    ensure_eq!(input.billing_period(), BillingPeriod::Monthly);
    Ok(())
}

fn expected_csv(rows: usize) -> String {
    let mut csv = SAVINGS_CSV_HEADER.to_owned();
    for _ in 0..rows {
        csv.push_str("123456789012,,USD,monthly,unknown\r\n");
    }
    csv
}

fn assert_publication<'a>(
    view: &AssessmentView<'a>,
    safe_report: &ShareSafeReport<'a>,
    candidates: &[projection::CurrentObservation<'_>],
    finding: &Finding,
    expected_rows: usize,
) -> Result<(), Box<dyn Error>> {
    let inputs = projection::current_savings_inputs(view, candidates)?;
    ensure_eq!(inputs.len(), expected_rows);
    for input in &inputs {
        assert_unpriced_input(input, finding)?;
    }
    let projected_rows =
        inventory_assessment::report::csv::savings::rows(view, safe_report, &inputs)?;
    for row in projected_rows {
        ensure_eq!(row.coverage(), "unknown");
    }
    ensure_eq!(
        projection::encode_current_savings_csv(view, safe_report, candidates)?,
        expected_csv(expected_rows)
    );
    Ok(())
}

fn assert_no_publication<'a>(
    view: &AssessmentView<'a>,
    safe_report: &ShareSafeReport<'a>,
    candidates: &[projection::CurrentObservation<'_>],
) -> Result<(), Box<dyn Error>> {
    ensure!(projection::current_savings_inputs(view, candidates)?.is_empty());
    ensure_eq!(
        projection::encode_current_savings_csv(view, safe_report, candidates)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

fn assert_conflicting_batch<'a>(
    view: &AssessmentView<'a>,
    safe_report: &ShareSafeReport<'a>,
    candidates: &[projection::CurrentObservation<'_>],
) {
    assert!(matches!(
        projection::encode_current_savings_csv(view, safe_report, candidates),
        Err(projection::CurrentProjectionError::ConflictingObservation)
    ));
}

fn exercise_deployed_id(check: CheckId) -> Result<(), Box<dyn Error>> {
    let key = resource_key(check)?;
    let subject = subject(check);
    ensure_eq!(key.id.as_str().as_bytes(), subject);
    ensure_eq!(rule_for(check).lookback_days, LOOKBACK_DAYS);
    ensure_eq!(rule_for(check).idle_threshold_milli, valid_value(check));

    let (provenance, observations, start) = series(check, &key, valid_value(check))?;
    let (evidence, source) = intake(check, &provenance, key.clone(), start, &observations, false)?;
    ensure_eq!(evidence.max_value, Some(valid_value(check)));
    ensure_eq!(classify(check, evidence), Classification::FindingUnpriced);
    ensure!(!projection::permits_priced_amount(check));
    let finding = projection::finding_for(check, subject, &evidence, source.clone())?
        .ok_or("deployed idle example did not produce a finding")?;
    assert_unpriced_finding(&finding, check, subject)?;

    let keys = [key.clone()];
    let findings = [&finding];
    let key_ref = keys.first().ok_or("fixture resource absent")?;
    let bindings = [FindingResourceBinding::new(&finding, key_ref)];
    let (view, safe_report) =
        bound_report(&keys, &findings, &bindings, provenance.source_id.as_bytes())?;
    let valid = candidate(check, &provenance, key_ref, start, &observations, false);
    assert_publication(&view, &safe_report, &[valid], &finding, 1)?;
    assert_publication(&view, &safe_report, &[valid, valid], &finding, 1)?;

    let mut active_observations = observations.clone();
    for observation in &mut active_observations {
        observation.value_milli = active_value(check);
    }
    let (active_evidence, active_source) = intake(
        check,
        &provenance,
        key.clone(),
        start,
        &active_observations,
        false,
    )?;
    ensure_eq!(active_evidence.max_value, Some(active_value(check)));
    ensure_eq!(
        classify(check, active_evidence),
        Classification::NotEligible
    );
    ensure!(projection::finding_for(check, subject, &active_evidence, active_source)?.is_none());
    let active = candidate(
        check,
        &provenance,
        key_ref,
        start,
        &active_observations,
        false,
    );
    assert_conflicting_batch(&view, &safe_report, &[valid, active]);
    assert_no_publication(&view, &safe_report, &[active])?;
    assert_publication(&view, &safe_report, &[valid], &finding, 1)?;

    let mut partial_observations = observations.clone();
    let partial_days = LOOKBACK_DAYS.checked_sub(1).ok_or("lookback underflow")?;
    partial_observations.truncate(usize::from(partial_days));
    let (partial_evidence, partial_source) = intake(
        check,
        &provenance,
        key.clone(),
        start,
        &partial_observations,
        false,
    )?;
    ensure_eq!(
        classify(check, partial_evidence),
        Classification::NotAssessed(NotAssessedReason::MissingInterval)
    );
    ensure!(
        projection::finding_for(check, subject, &partial_evidence, partial_source.clone())?
            .is_none()
    );
    let partial_finding =
        projection::not_assessed_finding(check, subject, &partial_evidence, partial_source)?
            .ok_or("partial interval did not produce explicit coverage")?;
    ensure_eq!(
        partial_finding.envelope().coverage_class(),
        CoverageClass::Partial
    );
    ensure_eq!(
        partial_finding.envelope().reason_code(),
        ReasonCode::PartialCoverage
    );
    let partial = candidate(
        check,
        &provenance,
        key_ref,
        start,
        &partial_observations,
        false,
    );
    assert_conflicting_batch(&view, &safe_report, &[valid, partial]);
    assert_no_publication(&view, &safe_report, &[partial])?;
    assert_publication(&view, &safe_report, &[valid], &finding, 1)?;

    let mut unknown_provenance = provenance.clone();
    unknown_provenance.scope = ResourceScope::Unknown {
        explanation: "dependency scope unavailable".to_owned(),
        evidence_id: "response/aiwother06-scope".to_owned(),
    };
    unknown_provenance.eligibility = ResourceEligibility::Unknown {
        explanation: "dependency scope unavailable".to_owned(),
        evidence_id: "response/aiwother06-scope".to_owned(),
    };
    let (unknown_evidence, unknown_source) = intake(
        check,
        &unknown_provenance,
        key.clone(),
        start,
        &observations,
        false,
    )?;
    ensure_eq!(
        classify(check, unknown_evidence),
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
    ensure!(
        projection::finding_for(check, subject, &unknown_evidence, unknown_source.clone())?
            .is_none()
    );
    let unknown_finding =
        projection::not_assessed_finding(check, subject, &unknown_evidence, unknown_source)?
            .ok_or("unknown scope did not produce explicit coverage")?;
    assert_unpriced_finding(&unknown_finding, check, subject)?;
    let unknown = candidate(
        check,
        &unknown_provenance,
        key_ref,
        start,
        &observations,
        false,
    );
    assert_conflicting_batch(&view, &safe_report, &[valid, unknown]);
    assert_no_publication(&view, &safe_report, &[unknown])?;
    assert_publication(&view, &safe_report, &[valid], &finding, 1)?;

    let mut missing_signal = evidence;
    missing_signal.max_value = None;
    ensure_eq!(
        classify(check, missing_signal),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    ensure!(projection::finding_for(check, subject, &missing_signal, source.clone())?.is_none());
    let missing_finding =
        projection::not_assessed_finding(check, subject, &missing_signal, source.clone())?
            .ok_or("missing signal did not produce explicit coverage")?;
    assert_unpriced_finding(&missing_finding, check, subject)?;
    let finding_view = view.findings().next().ok_or("current finding absent")?;
    ensure!(matches!(
        projection::savings_recommendation(check, subject, &missing_signal, &finding_view),
        Err(projection::ProjectionError::UnmatchedFinding)
    ));

    let wrong_kind = match check {
        MQ => ResourceKind::DocumentDbCluster,
        DOCDB => ResourceKind::AmazonMqBroker,
    };
    let mut wrong_kind_evidence = evidence;
    wrong_kind_evidence.kind = wrong_kind;
    ensure_eq!(
        classify(check, wrong_kind_evidence),
        Classification::NotEligible
    );
    ensure!(projection::finding_for(check, subject, &wrong_kind_evidence, source)?.is_none());

    let (protected_evidence, protected_source) =
        intake(check, &provenance, key.clone(), start, &observations, true)?;
    ensure!(protected_evidence.protected);
    ensure_eq!(
        classify(check, protected_evidence),
        Classification::FindingUnpriced
    );
    ensure!(cleanup_guidance(check, &protected_evidence).is_none());
    let protected_finding =
        projection::finding_for(check, subject, &protected_evidence, protected_source)?
            .ok_or("protected idle example lost its finding")?;
    assert_unpriced_finding(&protected_finding, check, subject)?;
    let protected = candidate(check, &provenance, key_ref, start, &observations, true);
    assert_publication(&view, &safe_report, &[protected], &finding, 1)?;
    assert_publication(&view, &safe_report, &[valid], &finding, 1)?;
    Ok(())
}

#[test]
fn deployed_public_consumers_preserve_threshold_adverse_and_recovery_results()
-> Result<(), Box<dyn Error>> {
    exercise_deployed_id(MQ)?;
    exercise_deployed_id(DOCDB)
}

#[test]
fn public_intake_rejects_invalid_native_values_and_covers_docdb_below_threshold()
-> Result<(), Box<dyn Error>> {
    let mq_key = resource_key(MQ)?;
    for value in [-1, 1] {
        let (provenance, observations, start) = series(MQ, &mq_key, value)?;
        let result = observation::evidence_from_daily_series(
            MQ,
            &provenance,
            mq_key.clone(),
            observation::ObservationWindow {
                period: PERIOD,
                window_start_ms: start,
                observed_at_ms: OBSERVED_AT_MS,
            },
            1000,
            false,
            &observations,
        );
        ensure!(matches!(
            result,
            Err(observation::ObservationError::InvalidValue)
        ));
    }

    let docdb_key = resource_key(DOCDB)?;
    for (value, expected) in [
        (999, Classification::FindingUnpriced),
        (1000, Classification::FindingUnpriced),
        (1001, Classification::NotEligible),
    ] {
        let (provenance, observations, start) = series(DOCDB, &docdb_key, value)?;
        let (evidence, _) = intake(
            DOCDB,
            &provenance,
            docdb_key.clone(),
            start,
            &observations,
            false,
        )?;
        ensure_eq!(classify(DOCDB, evidence), expected);
    }
    Ok(())
}
