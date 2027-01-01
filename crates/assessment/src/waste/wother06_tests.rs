use super::observation;
use super::projection;
use super::projection::{ObservationProvenance, SUBJECT_DOCDB, SUBJECT_MQ, finding_for};
use super::{
    CheckId, Classification, Evidence, MetricId, NotAssessedReason, RULES, ResourceKind, Signal,
    SignalUnit, classify, cleanup_guidance, rule_for,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::meter::{
    MetricUnit, ResourceEligibility, ResourceScope, SampleOrigin, SeriesProvenance,
    SourceCompleteness,
};
use crate::evidence::view::FindingResourceBinding;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use std::error::Error;
#[cfg(all(test, not(flux)))]
#[path = "wother06_consumer_tests.rs"]
mod consumer_tests;

const SOURCE: &[u8] = b"wother06/test-evidence";
const PERIOD: u64 = 1;
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const MQ: CheckId = CheckId::UnusedMqBroker;
const DOCDB: CheckId = CheckId::IdleDocumentDbCluster;

fn ev(kind: ResourceKind, signal: Signal, unit: SignalUnit, max: Option<i64>) -> Evidence {
    Evidence {
        kind,
        scope_matches: true,
        signal,
        unit,
        metric: match (kind, signal) {
            (ResourceKind::AmazonMqBroker, Signal::Connections) => {
                MetricId::AmazonMqCurrentConnectionsMaximum
            }
            (ResourceKind::DocumentDbCluster, Signal::CpuPercent) => {
                MetricId::DocumentDbCpuUtilizationMaximum
            }
            _ => rule_for(MQ).metric,
        },
        observed_days: 30,
        window_complete: true,
        max_value: max.and_then(|value| value.checked_mul(1000)),
        protected: false,
    }
}

fn mq_idle() -> Evidence {
    ev(
        ResourceKind::AmazonMqBroker,
        Signal::Connections,
        SignalUnit::Count,
        Some(0),
    )
}

fn rule_evidence(check: CheckId) -> Evidence {
    match check {
        CheckId::UnusedMqBroker => mq_idle(),
        CheckId::IdleDocumentDbCluster => docdb_idle(),
    }
}

fn docdb_idle() -> Evidence {
    ev(
        ResourceKind::DocumentDbCluster,
        Signal::CpuPercent,
        SignalUnit::Percent,
        Some(1),
    )
}

fn with_max(mut e: Evidence, max: Option<i64>) -> Evidence {
    e.max_value = max.and_then(|value| value.checked_mul(1000));
    e
}

fn view_for<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
    bindings: &'a [FindingResourceBinding<'a>],
) -> Result<crate::evidence::view::AssessmentView<'a>, Box<dyn Error>> {
    use crate::evidence::view::{
        ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
        SectionStatus, ViewBuilder,
    };
    let coverage: Vec<_> = keys
        .iter()
        .map(|key| {
            let finding = findings
                .iter()
                .find(|finding| finding.subject_key() == key.id.as_str().as_bytes());
            let eligibility = finding
                .map(|item_finding| item_finding.envelope().context().eligibility())
                .unwrap_or(Eligibility::Eligible);
            let source = finding
                .map(|item_finding| item_finding.evidence_source())
                .unwrap_or(SOURCE);
            ResourceCoverageEvidence::new(key, eligibility, true, source)
        })
        .collect();
    let links: Vec<_> = keys
        .iter()
        .map(|key| {
            let source = findings
                .iter()
                .find(|finding| finding.subject_key() == key.id.as_str().as_bytes())
                .map(|finding| finding.evidence_source())
                .unwrap_or(SOURCE);
            (key, source)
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
            id: "wother06",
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
    Ok(builder.finish())
}

fn test_provenance(
    known_scope: bool,
    resource: ResourceKey,
) -> Result<ObservationProvenance<'static>, Box<dyn Error>> {
    let period = PERIOD;
    let window_end_ms = OBSERVED_AT_MS;
    let window_start_ms = window_end_ms
        .checked_sub(2_592_000_000)
        .ok_or("fixture window underflow")?;
    Ok(ObservationProvenance {
        resource,
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([1; 32]),
        period,
        window_start_ms,
        window_end_ms,
        context: if known_scope {
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?
        } else {
            EvidenceContext::unknown_scope(Eligibility::Unknown)
        },
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        cleanup_blocked: false,
    })
}

fn proven_daily_series(
    check: CheckId,
    resource: &ResourceKey,
    value: i64,
) -> Result<
    (
        SeriesProvenance,
        Vec<observation::DailyMetricObservation>,
        u64,
    ),
    Box<dyn Error>,
> {
    let observed_at_ms = OBSERVED_AT_MS;
    let window_start_ms = observed_at_ms
        .checked_sub(2_592_000_000)
        .ok_or("fixture window underflow")?;
    let mut observations = Vec::new();
    observations.try_reserve_exact(usize::from(super::LOOKBACK_DAYS))?;
    for index in 0..usize::from(super::LOOKBACK_DAYS) {
        let offset = u64::try_from(index)?
            .checked_mul(86_400_000)
            .ok_or("day offset overflow")?;
        observations.push(observation::DailyMetricObservation {
            day_start_ms: window_start_ms.checked_add(offset).ok_or("day overflow")?,
            value_milli: value.checked_mul(1000).ok_or("signal overflow")?,
        });
    }
    let metric_unit = match rule_for(check).signal {
        Signal::Connections => MetricUnit::Count,
        Signal::CpuPercent => MetricUnit::Percent,
    };
    let source_id = match check {
        CheckId::UnusedMqBroker => "cloudwatch:AWS/AmazonMQ:CurrentConnectionsCount:Maximum",
        CheckId::IdleDocumentDbCluster => "cloudwatch:AWS/DocDB:CPUUtilization:Maximum",
    };
    let provenance = SeriesProvenance {
        source_id: source_id.to_owned(),
        source_evidence_id: "response/wother06-fixture".to_owned(),
        origin: SampleOrigin::CloudWatchMetric {
            requested_start_ms: i64::try_from(window_start_ms)?,
            requested_at_ms: i64::try_from(observed_at_ms)?,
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

fn assert_rejected_metric_ids(
    check: CheckId,
    provenance: &mut SeriesProvenance,
    resource: &ResourceKey,
    start: u64,
    observations: &[observation::DailyMetricObservation],
    wrong_metrics: &[&str],
) {
    for wrong_metric in wrong_metrics {
        provenance.source_id = (*wrong_metric).to_owned();
        assert!(matches!(
            observation::evidence_from_daily_series(
                check,
                provenance,
                resource.clone(),
                observation::ObservationWindow {
                    period: PERIOD,
                    window_start_ms: start,
                    observed_at_ms: OBSERVED_AT_MS,
                },
                1000,
                false,
                observations,
            ),
            Err(observation::ObservationError::InvalidMeterEvidence),
        ));
    }
}

fn recovered_metric_finding(
    check: CheckId,
    provenance: &mut SeriesProvenance,
    resource: ResourceKey,
    start: u64,
    observations: &[observation::DailyMetricObservation],
    expected_metric: &str,
) -> Result<Finding, Box<dyn Error>> {
    provenance.source_id = expected_metric.to_owned();
    let (evidence, source) = observation::evidence_from_daily_series(
        check,
        provenance,
        resource,
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        observations,
    )?;
    assert_eq!(classify(check, evidence), Classification::FindingUnpriced);
    finding_for(check, check_subject(check), &evidence, source)?
        .ok_or_else(|| "expected recovered finding".into())
}

fn check_subject(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::UnusedMqBroker => SUBJECT_MQ,
        CheckId::IdleDocumentDbCluster => SUBJECT_DOCDB,
    }
}
#[test]
fn daily_metric_adapter_rejects_other_metrics_and_recovers() -> Result<(), Box<dyn Error>> {
    let resource = broker_key()?;
    let (mut provenance, observations, start) = proven_daily_series(MQ, &resource, 0)?;
    assert!(
        observation::evidence_from_daily_series(
            MQ,
            &provenance,
            resource.clone(),
            observation::ObservationWindow {
                period: PERIOD,
                window_start_ms: start,
                observed_at_ms: OBSERVED_AT_MS,
            },
            1000,
            false,
            &observations,
        )
        .is_ok()
    );
    assert_wrong_metric_unit_rejected(MQ, &provenance, &resource, start, &observations);
    assert_rejected_metric_ids(
        MQ,
        &mut provenance,
        &resource,
        start,
        &observations,
        &[
            "cloudwatch:AWS/EC2:CPUUtilization:Average",
            "cloudwatch:AWS/AmazonMQ:CurrentConnectionsCount:Average",
            "cloudwatch:AWS/AmazonMQ:OtherConnectionsCount:Maximum",
        ],
    );
    let finding = recovered_metric_finding(
        MQ,
        &mut provenance,
        resource,
        start,
        &observations,
        "cloudwatch:AWS/AmazonMQ:CurrentConnectionsCount:Maximum",
    )?;
    assert_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(
        finding.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(finding.envelope().reason_code(), ReasonCode::FieldAbsent);

    let docdb_resource = cluster_key()?;
    let (mut docdb_provenance, docdb_observations, docdb_start) =
        proven_daily_series(DOCDB, &docdb_resource, 1)?;
    assert_rejected_metric_ids(
        DOCDB,
        &mut docdb_provenance,
        &docdb_resource,
        docdb_start,
        &docdb_observations,
        &["cloudwatch:AWS/DocDB:CPUUtilization:Average"],
    );
    let docdb_finding = recovered_metric_finding(
        DOCDB,
        &mut docdb_provenance,
        docdb_resource,
        docdb_start,
        &docdb_observations,
        "cloudwatch:AWS/DocDB:CPUUtilization:Maximum",
    )?;
    assert_eq!(docdb_finding.envelope().amount_basis(), AmountBasis::Absent);
    Ok(())
}

#[test]
fn docdb_fractional_percentages_are_not_truncated_below_the_idle_threshold()
-> Result<(), Box<dyn Error>> {
    let key = cluster_key()?;
    let (provenance, mut observations, start) = proven_daily_series(DOCDB, &key, 1)?;
    for observation in &mut observations {
        observation.value_milli = 1000;
    }
    let (at_threshold, _) = observation::evidence_from_daily_series(
        DOCDB,
        &provenance,
        key.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    assert_eq!(at_threshold.max_value, Some(1000));
    assert_eq!(
        classify(DOCDB, at_threshold),
        Classification::FindingUnpriced
    );
    for observation in &mut observations {
        observation.value_milli = 1001;
    }
    let (above_threshold, _) = observation::evidence_from_daily_series(
        DOCDB,
        &provenance,
        key,
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &observations,
    )?;
    assert_eq!(above_threshold.max_value, Some(1001));
    assert_eq!(
        classify(DOCDB, above_threshold),
        Classification::NotEligible
    );
    Ok(())
}

fn missing_day_finding(
    provenance: &SeriesProvenance,
    resource: &ResourceKey,
    start: u64,
    observations: &[observation::DailyMetricObservation],
) -> Result<Finding, Box<dyn Error>> {
    let missing_day = observations.get(..29).ok_or("short fixture")?;
    let (evidence, source) = observation::evidence_from_daily_series(
        DOCDB,
        provenance,
        resource.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        missing_day,
    )?;
    assert_eq!(
        classify(DOCDB, evidence),
        Classification::NotAssessed(NotAssessedReason::MissingInterval)
    );
    projection::not_assessed_finding(DOCDB, SUBJECT_DOCDB, &evidence, source)?
        .ok_or_else(|| "missing-interval finding absent".into())
}

fn rejected_gap_finding(
    provenance: &SeriesProvenance,
    resource: &ResourceKey,
    start: u64,
    observations: &[observation::DailyMetricObservation],
) -> Result<Finding, Box<dyn Error>> {
    let mut skipped = observations.to_vec();
    if skipped.len() > 20 {
        skipped.remove(20);
    }
    let (evidence, source) = observation::evidence_from_daily_series(
        DOCDB,
        provenance,
        resource.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        &skipped,
    )?;
    assert_eq!(
        classify(DOCDB, evidence),
        Classification::NotAssessed(NotAssessedReason::MissingInterval)
    );
    projection::not_assessed_finding(DOCDB, SUBJECT_DOCDB, &evidence, source)?
        .ok_or_else(|| "skipped-interval finding absent".into())
}

fn rejected_partial_series(
    provenance: &SeriesProvenance,
    resource: &ResourceKey,
    start: u64,
    observations: &[observation::DailyMetricObservation],
) -> Result<Finding, Box<dyn Error>> {
    let mut partial = provenance.clone();
    partial.completeness = SourceCompleteness::Partial {
        explanation: "one day absent".to_owned(),
        evidence_id: "response/wother06-partial".to_owned(),
    };
    let (evidence, source) = observation::evidence_from_daily_series(
        DOCDB,
        &partial,
        resource.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        false,
        observations,
    )?;
    assert_eq!(
        classify(DOCDB, evidence),
        Classification::NotAssessed(NotAssessedReason::MissingInterval)
    );
    projection::not_assessed_finding(DOCDB, SUBJECT_DOCDB, &evidence, source)?
        .ok_or_else(|| "partial-series finding absent".into())
}

fn assert_wrong_metric_unit_rejected(
    check: CheckId,
    provenance: &SeriesProvenance,
    resource: &ResourceKey,
    start: u64,
    observations: &[observation::DailyMetricObservation],
) {
    let mut wrong = provenance.clone();
    wrong.metric_unit = match rule_for(check).unit {
        SignalUnit::Count => MetricUnit::Percent,
        SignalUnit::Percent => MetricUnit::Count,
    };
    assert!(matches!(
        observation::evidence_from_daily_series(
            check,
            &wrong,
            resource.clone(),
            observation::ObservationWindow {
                period: PERIOD,
                window_start_ms: start,
                observed_at_ms: OBSERVED_AT_MS,
            },
            1000,
            false,
            observations,
        ),
        Err(observation::ObservationError::InvalidMeterEvidence),
    ));
}

fn active_docdb_series(
    provenance: &SeriesProvenance,
    resource: &ResourceKey,
    start: u64,
    observations: &[observation::DailyMetricObservation],
) -> Result<Evidence, Box<dyn Error>> {
    let mut active = observations.to_vec();
    for observation in &mut active {
        observation.value_milli = 2_000;
    }
    let (evidence, _) = observation::evidence_from_daily_series(
        DOCDB,
        provenance,
        resource.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        true,
        &active,
    )?;
    Ok(evidence)
}

#[test]
fn daily_metric_adapter_rejects_gaps_wrong_units_and_active_values() -> Result<(), Box<dyn Error>> {
    let resource = cluster_key()?;
    let (provenance, observations, start) = proven_daily_series(DOCDB, &resource, 1)?;
    assert_wrong_metric_unit_rejected(DOCDB, &provenance, &resource, start, &observations);
    let (valid, _) = observation::evidence_from_daily_series(
        DOCDB,
        &provenance,
        resource.clone(),
        observation::ObservationWindow {
            period: PERIOD,
            window_start_ms: start,
            observed_at_ms: OBSERVED_AT_MS,
        },
        1000,
        true,
        &observations,
    )?;
    assert_eq!(classify(DOCDB, valid), Classification::FindingUnpriced);
    for finding in [
        missing_day_finding(&provenance, &resource, start, &observations)?,
        rejected_gap_finding(&provenance, &resource, start, &observations)?,
        rejected_partial_series(&provenance, &resource, start, &observations)?,
    ] {
        assert_eq!(finding.envelope().coverage_class(), CoverageClass::Partial);
        assert_eq!(
            finding.envelope().amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
    }
    let active = active_docdb_series(&provenance, &resource, start, &observations)?;
    assert!(active.protected);
    assert_eq!(classify(DOCDB, active), Classification::NotEligible);
    let mut out_of_order = observations.clone();
    out_of_order.swap(0, 1);
    assert!(matches!(
        observation::evidence_from_daily_series(
            DOCDB,
            &provenance,
            resource,
            observation::ObservationWindow {
                period: PERIOD,
                window_start_ms: start,
                observed_at_ms: OBSERVED_AT_MS,
            },
            1000,
            false,
            &out_of_order,
        ),
        Err(observation::ObservationError::InvalidDay),
    ));
    Ok(())
}

fn resource_key(
    kind_text: &'static str,
    id_text: &'static str,
) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind_text)?,
        id: ResourceId::parse(id_text)?,
    })
}

fn broker_key() -> Result<ResourceKey, Box<dyn Error>> {
    resource_key("AWS::AmazonMQ::Broker", "b-wother06")
}

fn cluster_key() -> Result<ResourceKey, Box<dyn Error>> {
    resource_key("AWS::DocDB::DBCluster", "docdb-wother06")
}

fn recommendation_for<'a>(
    assessment: &crate::evidence::view::AssessmentView<'a>,
    check: CheckId,
    evidence: &Evidence,
    subject: &[u8],
) -> Result<Vec<crate::report::csv::savings::SavingsRecommendationInput<'a>>, Box<dyn Error>> {
    let mut recommendations = Vec::new();
    for finding in assessment.findings() {
        if finding.finding().rule_id() == check.as_str().as_bytes()
            && finding.finding().subject_key() == subject
        {
            recommendations.push(super::projection::savings_recommendation(
                check, subject, evidence, &finding,
            )?);
        }
    }
    Ok(recommendations)
}

#[test]
fn mq_zero_connections_flags_unpriced() {
    let c = classify(MQ, mq_idle());
    assert_eq!(c, Classification::FindingUnpriced);
    assert!(c.is_unpriced_finding());
    assert!(!c.is_not_assessed());
}

#[test]
fn each_policy_uses_its_exact_idle_threshold() {
    for (check, at, above) in [(MQ, 0, 1), (DOCDB, 1, 2)] {
        assert_eq!(
            classify(check, with_max(rule_evidence(check), Some(at))),
            Classification::FindingUnpriced,
        );
        assert_eq!(
            classify(check, with_max(rule_evidence(check), Some(above))),
            Classification::NotEligible,
        );
    }
}

#[test]
fn docdb_cpu_at_threshold_flags_unpriced() {
    let c = classify(DOCDB, docdb_idle());
    assert_eq!(c, Classification::FindingUnpriced);
}

#[test]
fn table_has_distinct_rules_and_never_permits_priced_amounts() {
    assert_eq!(RULES.len(), 2);
    assert_eq!(RULES.first().map(|rule| rule.id), Some(MQ));
    assert_eq!(RULES.get(1).map(|rule| rule.id), Some(DOCDB));
    assert_ne!(
        RULES.first().map(|rule| rule.kind),
        RULES.get(1).map(|rule| rule.kind)
    );
    assert_eq!(rule_for(MQ).idle_threshold_milli, 0);
    assert_eq!(rule_for(DOCDB).idle_threshold_milli, 1000);
    assert_eq!(rule_for(MQ).lookback_days, 30);
    assert_eq!(rule_for(DOCDB).lookback_days, 30);
    assert!(!projection::permits_priced_amount(MQ));
    assert!(!projection::permits_priced_amount(DOCDB));
}

#[test]
fn mq_hygiene_finding_only_matches_its_own_id() {
    let docdb_on_mq = ev(
        ResourceKind::DocumentDbCluster,
        Signal::Connections,
        SignalUnit::Count,
        Some(0),
    );
    assert_eq!(classify(MQ, docdb_on_mq), Classification::NotEligible);
}

#[test]
fn mq_one_connection_is_not_eligible() {
    let c = ev(
        ResourceKind::AmazonMqBroker,
        Signal::Connections,
        SignalUnit::Count,
        Some(1),
    );
    assert_eq!(classify(MQ, c), Classification::NotEligible);
}

#[test]
fn docdb_cpu_above_threshold_is_not_eligible() {
    let c = ev(
        ResourceKind::DocumentDbCluster,
        Signal::CpuPercent,
        SignalUnit::Percent,
        Some(2),
    );
    assert_eq!(classify(DOCDB, c), Classification::NotEligible);
}

#[test]
fn docdb_threshold_boundary_is_exact() {
    let at = ev(
        ResourceKind::DocumentDbCluster,
        Signal::CpuPercent,
        SignalUnit::Percent,
        Some(1),
    );
    let above = ev(
        ResourceKind::DocumentDbCluster,
        Signal::CpuPercent,
        SignalUnit::Percent,
        Some(2),
    );
    assert_eq!(classify(DOCDB, at), Classification::FindingUnpriced);
    assert_eq!(classify(DOCDB, above), Classification::NotEligible);
}

#[test]
fn mq_threshold_boundary_is_exact() {
    let at = ev(
        ResourceKind::AmazonMqBroker,
        Signal::Connections,
        SignalUnit::Count,
        Some(0),
    );
    let above = ev(
        ResourceKind::AmazonMqBroker,
        Signal::Connections,
        SignalUnit::Count,
        Some(1),
    );
    assert_eq!(classify(MQ, at), Classification::FindingUnpriced);
    assert_eq!(classify(MQ, above), Classification::NotEligible);
}

#[test]
fn missing_scope_is_not_assessed() {
    assert!(super::cleanup_guidance(MQ, &mq_idle()).is_some());
    let mut e = mq_idle();
    e.scope_matches = false;
    assert_eq!(
        classify(MQ, e),
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    );
    assert_eq!(super::cleanup_guidance(MQ, &e), None);
}

fn missing_scope_finding() -> Result<Finding, Box<dyn Error>> {
    let mut evidence = mq_idle();
    evidence.scope_matches = false;
    let source = test_provenance(false, broker_key()?)?;
    projection::not_assessed_finding(MQ, SUBJECT_MQ, &evidence, source)?
        .ok_or_else(|| "missing-scope finding absent".into())
}

fn partial_window_finding() -> Result<Finding, Box<dyn Error>> {
    let mut evidence = mq_idle();
    evidence.window_complete = false;
    evidence.observed_days = 29;
    let source = test_provenance(true, broker_key()?)?;
    projection::not_assessed_finding(MQ, SUBJECT_MQ, &evidence, source)?
        .ok_or_else(|| "partial finding absent".into())
}

fn invalid_value_finding() -> Result<Finding, Box<dyn Error>> {
    let evidence = with_max(mq_idle(), Some(-1));
    projection::not_assessed_finding(
        MQ,
        SUBJECT_MQ,
        &evidence,
        test_provenance(true, broker_key()?)?,
    )?
    .ok_or_else(|| "invalid finding absent".into())
}

fn missing_signal_finding() -> Result<Finding, Box<dyn Error>> {
    let evidence = with_max(mq_idle(), None);
    projection::not_assessed_finding(
        MQ,
        SUBJECT_MQ,
        &evidence,
        test_provenance(true, broker_key()?)?,
    )?
    .ok_or_else(|| "missing-signal finding absent".into())
}

#[test]
fn adverse_evidence_projects_unknown_not_zero() -> Result<(), Box<dyn Error>> {
    let unknown = missing_scope_finding()?;
    assert_eq!(unknown.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(
        unknown.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(unknown.envelope().reason_code(), ReasonCode::FieldAbsent);
    let partial = partial_window_finding()?;
    assert_eq!(partial.envelope().coverage_class(), CoverageClass::Partial);
    assert_eq!(
        partial.envelope().reason_code(),
        ReasonCode::PartialCoverage
    );
    let unreadable = invalid_value_finding()?;
    assert_eq!(
        unreadable.envelope().coverage_class(),
        CoverageClass::Unreadable
    );
    assert_eq!(
        unreadable.envelope().reason_code(),
        ReasonCode::SourceUnreadable
    );
    let absent = missing_signal_finding()?;
    assert_eq!(
        absent.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(absent.envelope().reason_code(), ReasonCode::FieldAbsent);
    assert_eq!(unknown.envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(
        partial.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(
        unreadable.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert_eq!(unreadable.envelope().confidence_permille(), 999);
    assert_eq!(absent.envelope().amount_basis(), AmountBasis::Absent);
    Ok(())
}

#[test]
fn adverse_evidence_rejects_wrong_identity_and_recovers() -> Result<(), Box<dyn Error>> {
    let mut partial = mq_idle();
    partial.window_complete = false;
    partial.observed_days = 29;
    let partial_finding = projection::not_assessed_finding(
        MQ,
        SUBJECT_MQ,
        &partial,
        test_provenance(true, broker_key()?)?,
    )?
    .ok_or("partial finding absent")?;
    assert_eq!(
        partial_finding.envelope().coverage_class(),
        CoverageClass::Partial
    );
    assert_eq!(
        partial_finding.envelope().reason_code(),
        ReasonCode::PartialCoverage
    );
    assert_eq!(
        partial_finding.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    let wrong = ev(
        ResourceKind::DocumentDbCluster,
        Signal::Connections,
        SignalUnit::Count,
        None,
    );
    assert_eq!(
        projection::not_assessed_finding(
            MQ,
            SUBJECT_MQ,
            &wrong,
            test_provenance(true, cluster_key()?)?,
        )?,
        None,
    );
    let valid = finding_for(
        MQ,
        SUBJECT_MQ,
        &mq_idle(),
        test_provenance(true, broker_key()?)?,
    )?
    .ok_or("valid finding missing")?;
    assert_eq!(classify(MQ, mq_idle()), Classification::FindingUnpriced);
    assert_eq!(valid.rule_id(), MQ.as_str().as_bytes());
    assert_eq!(valid.envelope().amount_basis(), AmountBasis::Absent);
    Ok(())
}

#[test]
fn partial_window_is_missing_interval() {
    let mut e = mq_idle();
    e.window_complete = false;
    assert_eq!(
        classify(MQ, e),
        Classification::NotAssessed(NotAssessedReason::MissingInterval)
    );
    let mut next_e = docdb_idle();
    next_e.observed_days = 29;
    assert_eq!(
        classify(DOCDB, next_e),
        Classification::NotAssessed(NotAssessedReason::MissingInterval)
    );
}

#[test]
fn absent_signal_is_missing_signal() {
    let c = classify(MQ, with_max(mq_idle(), None));
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
}

#[test]
fn wrong_metric_identity_is_not_assessed() {
    let wrong_metric = Evidence {
        metric: MetricId::DocumentDbCpuUtilizationMaximum,
        ..mq_idle()
    };
    assert_eq!(
        classify(MQ, wrong_metric),
        Classification::NotAssessed(NotAssessedReason::WrongSignal),
    );
    let next_wrong_metric = Evidence {
        metric: MetricId::AmazonMqCurrentConnectionsMaximum,
        ..docdb_idle()
    };
    assert_eq!(
        classify(DOCDB, next_wrong_metric),
        Classification::NotAssessed(NotAssessedReason::WrongSignal),
    );
}

#[test]
fn wrong_signal_or_unit_is_not_assessed() {
    let wrong_signal = ev(
        ResourceKind::AmazonMqBroker,
        Signal::CpuPercent,
        SignalUnit::Count,
        Some(0),
    );
    let wrong_unit = ev(
        ResourceKind::AmazonMqBroker,
        Signal::Connections,
        SignalUnit::Percent,
        Some(0),
    );
    let expected = Classification::NotAssessed(NotAssessedReason::WrongSignal);
    assert_eq!(classify(MQ, wrong_signal), expected);
    assert_eq!(classify(MQ, wrong_unit), expected);
}

#[test]
fn negative_observation_is_invalid_value() {
    let c = classify(DOCDB, with_max(docdb_idle(), Some(-1)));
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidValue)
    );
}

#[test]
fn wrong_kind_is_not_eligible_for_each_id() {
    let other = ev(
        ResourceKind::Other,
        Signal::Connections,
        SignalUnit::Count,
        Some(0),
    );
    let cluster_on_mq = ev(
        ResourceKind::DocumentDbCluster,
        Signal::Connections,
        SignalUnit::Count,
        Some(0),
    );
    let broker_on_docdb = ev(
        ResourceKind::AmazonMqBroker,
        Signal::CpuPercent,
        SignalUnit::Percent,
        Some(1),
    );
    assert_eq!(classify(MQ, other), Classification::NotEligible);
    assert_eq!(classify(MQ, cluster_on_mq), Classification::NotEligible);
    assert_eq!(
        classify(DOCDB, broker_on_docdb),
        Classification::NotEligible
    );
}

#[test]
fn protected_flag_blocks_cleanup_guidance_but_not_classification() {
    let mut retained = mq_idle();
    retained.protected = true;
    assert_eq!(classify(MQ, retained), Classification::FindingUnpriced);
    assert_eq!(super::cleanup_guidance(MQ, &retained), None);
    let mut evidence = docdb_idle();
    evidence.protected = true;
    assert_eq!(classify(DOCDB, evidence), Classification::FindingUnpriced);
    assert_eq!(super::cleanup_guidance(DOCDB, &evidence), None);
    assert_eq!(
        super::cleanup_guidance(DOCDB, &docdb_idle()),
        Some("Review retention and dependencies before deleting the idle cluster."),
    );
    assert_eq!(
        super::cleanup_guidance(MQ, &mq_idle()),
        Some("Review dependencies before deleting the unused broker.",)
    );
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(MQ.as_str(), "wother06.unused_mq_broker");
    assert_eq!(DOCDB.as_str(), "wother06.idle_documentdb_cluster");
    assert_eq!(MQ.eligible_kinds(), &["AWS::AmazonMQ::Broker"]);
    assert_eq!(DOCDB.eligible_kinds(), &["AWS::DocDB::DBCluster"]);
    assert_eq!(
        MQ.evidenced_signal(),
        "AWS/AmazonMQ CurrentConnectionsCount Maximum (Count)"
    );
    assert_eq!(
        DOCDB.evidenced_signal(),
        "AWS/DocDB CPUUtilization Maximum (Percent)"
    );
}

#[test]
fn finding_exists_exactly_for_flagged_classification() -> Result<(), Box<dyn Error>> {
    assert!(matches!(
        projection::finding_for(
            MQ,
            SUBJECT_MQ,
            &mq_idle(),
            test_provenance(false, broker_key()?)?
        ),
        Err(super::FactBuildError::Field),
    ));
    let active = ev(
        ResourceKind::AmazonMqBroker,
        Signal::Connections,
        SignalUnit::Count,
        Some(1),
    );
    let mut scoped_out = mq_idle();
    scoped_out.scope_matches = false;
    assert!(
        finding_for(
            MQ,
            SUBJECT_MQ,
            &mq_idle(),
            test_provenance(true, broker_key()?)?
        )?
        .is_some()
    );
    assert!(
        finding_for(
            DOCDB,
            SUBJECT_DOCDB,
            &docdb_idle(),
            test_provenance(true, cluster_key()?)?
        )?
        .is_some()
    );
    assert!(
        finding_for(
            MQ,
            SUBJECT_MQ,
            &active,
            test_provenance(true, broker_key()?)?
        )?
        .is_none()
    );
    assert!(
        finding_for(
            MQ,
            SUBJECT_MQ,
            &scoped_out,
            test_provenance(true, broker_key()?)?
        )?
        .is_none()
    );
    Ok(())
}
