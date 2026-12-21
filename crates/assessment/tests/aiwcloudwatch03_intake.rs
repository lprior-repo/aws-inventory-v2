//! aiwcloudwatch03 — intake-to-CSV integration through the CloudWatch adapter.
//!
//! Proves the vertical behavior: a classified CloudWatch observation enters
//! through [`record_cloudwatch_observation`], the current section projects a
//! [`SavingsRecommendationInput`] bound to the exact finding, and
//! [`encode_savings_csv`] emits the account/amount/currency/period/coverage
//! row. Isolation: metric and alarm findings carry distinct rule IDs and only
//! the requested rule's recommendation is priced. Invalid-after-valid: a
//! rejected observation leaves the previously published section current with
//! its original price; the next valid observation replaces normally and the
//! prior section is retired to history. No fallback to history: a projection
//! for a period the current section does not carry is refused.
//!
//! Recording and publishing are separate turns: a published section borrows
//! its findings snapshot, not the ledger, so the ledger stays writable between
//! publications. Each publication uses its own snapshot variable, declared
//! before the builder, and every snapshot outlives the sections built from it.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    FindingLog, ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate};
use inventory_assessment::waste::wcloudwatch03::CloudWatchRateQuote;
use inventory_fleet_core::Partition;
use inventory_assessment::waste::wcloudwatch03::intake::{
    ALARM_RULE_ID, CloudWatchIntakeError, CloudWatchIntakeOutcome, CloudWatchObservation,
    CloudWatchProjectionError, METRIC_RULE_ID, cloudwatch_resource_key,
    cloudwatch_subject_findings, cloudwatch_subject_key, current_savings_recommendation,
    current_savings_recommendations, observation_amount, publish_cloudwatch_section,
    record_cloudwatch_observation, rule_id_for,
};
use inventory_assessment::waste::wcloudwatch03::pack::{PackInput, evaluate_pack};
use inventory_assessment::waste::wcloudwatch03::{
    AlarmKind, CheckId, CloudWatchEvidence, CloudWatchPolicy, NamespaceClass, ResourceKind,
};
use inventory_core::inventory::{ResourceId, ResourceKey};

fn metric_key(id: &str) -> Result<inventory_core::inventory::ResourceKey, Box<dyn Error>> {
    Ok(cloudwatch_resource_key(
        "123456789012",
        "us-east-1",
        "AWS::CloudWatch::Metric",
        id,
    )?)
}

fn alarm_key(id: &str) -> Result<inventory_core::inventory::ResourceKey, Box<dyn Error>> {
    Ok(cloudwatch_resource_key(
        "123456789012",
        "us-east-1",
        "AWS::CloudWatch::Alarm",
        id,
    )?)
}

fn catalog_quote(check: CheckId) -> CloudWatchRateQuote {
    let (sku, unit, amount) = match check {
        CheckId::UnusedCustomMetrics => ("CW-METRIC-SKU", "Metrics", "2"),
        CheckId::OrphanedPaidAlarms => ("CW-ALARM-SKU", "Alarms", "10"),
    };
    let dimension = format!("{sku}.CW-OD.SharedRate");
    let source = serde_json::to_vec(&serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2025-01-01T00:00:00Z",
        "products": {
            (sku): {"sku": sku, "attributes": {
                "regionCode": "us-east-1", "servicecode": "AmazonCloudWatch"
            }}
        },
        "terms": {"OnDemand": {(sku): {
            (format!("{sku}.CW-OD")): {
                "sku": sku,
                "offerTermCode": "CW-OD",
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"operation": "", "purchaseOption": "Standard"},
                "priceDimensions": {(dimension.clone()): {
                    "rateCode": dimension,
                    "description": "CloudWatch monthly unit",
                    "unit": unit,
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }
        }}}
    }))
    .expect("CloudWatch price fixture serializes");
    let region = inventory_core::inventory::Region::parse("us-east-1")
        .expect("fixture region is valid");
    let index = ingest_offer_file(Partition::Aws, region.clone(), &source)
        .expect("CloudWatch price fixture indexes");
    let candidates = [RateCandidate { sku, dimension_code: &dimension }];
    let dimensions = [("regionCode", "us-east-1"), ("servicecode", "AmazonCloudWatch")];
    let term_attributes = [("operation", ""), ("purchaseOption", "Standard")];
    let applicable_to: [&str; 0] = [];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: "AmazonCloudWatch",
        dimensions: &dimensions,
        candidates: &candidates,
        term_attributes: &term_attributes,
        applicable_to: &applicable_to,
        term_type: "OnDemand",
        currency: Currency::parse("USD").expect("USD is supported"),
        at: PriceInstant::parse("2025-01-01T00:00:00Z").expect("fixture date is valid"),
        tier: 0,
    };
    CloudWatchRateQuote::resolve(check, &index, query)
        .expect("CloudWatch monthly quote resolves from the fixture index")
}

fn metric_evidence(count: i128) -> CloudWatchEvidence {
    CloudWatchEvidence {
        resource_kind: ResourceKind::CustomMetric,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: count,
        datapoints: Some(0),
        dependency_references: Some(0),
        alarm_kind: None,
        alarm_metric_present: None,
        orphaned_alarm_count: None,
        lookback_days: Some(30),
        rate_quote: Some(catalog_quote(CheckId::UnusedCustomMetrics)),
        rate_failure: None,
        protection: Some(false),
        retention_days: Some(1),
    }
}

fn alarm_evidence(count: i128) -> CloudWatchEvidence {
    CloudWatchEvidence {
        resource_kind: ResourceKind::Alarm,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: 0,
        datapoints: None,
        dependency_references: Some(0),
        alarm_kind: Some(AlarmKind::StandardResolution),
        alarm_metric_present: Some(false),
        orphaned_alarm_count: Some(count),
        lookback_days: Some(14),
        rate_quote: Some(catalog_quote(CheckId::OrphanedPaidAlarms)),
        rate_failure: None,
        protection: Some(false),
        retention_days: None,
    }
}

fn observation<'a>(
    check: CheckId,
    evidence: CloudWatchEvidence,
    resource: &'a inventory_core::inventory::ResourceKey,
    period: u64,
) -> CloudWatchObservation<'a> {
    CloudWatchObservation {
        check,
        evidence,
        policy: CloudWatchPolicy::default_policy(),
        resource,
        evidence_source: b"cloudwatch:DescribeAlarms",
        evidence_reference: EvidenceReference::from_bytes([11u8; 32]),
        period,
        observed_at_ms: 1_735_689_600_000,
    }
}

/// One ledger turn plus publication from a fresh snapshot. Duplicate turns do
/// not republish, so a replay leaves the section and its history untouched.
fn turn<'a>(
    log: &mut FindingLog,
    builder: &mut ViewBuilder<'a>,
    snapshot: &'a mut Vec<Finding>,
    observation: CloudWatchObservation<'a>,
    section_id: &'a str,
) -> Result<CloudWatchIntakeOutcome, CloudWatchIntakeError> {
    let replacing = builder.section(section_id).is_some();
    let outcome = record_cloudwatch_observation(log, observation)?;
    if matches!(outcome, CloudWatchIntakeOutcome::Duplicate) {
        return Ok(outcome);
    }
    *snapshot = cloudwatch_subject_findings(log, observation.resource);
    publish_cloudwatch_section(snapshot, builder, observation, section_id)?;
    Ok(if replacing {
        CloudWatchIntakeOutcome::Replaced
    } else {
        outcome
    })
}

fn safe_report<'view, 'data>(
    view: &'view inventory_assessment::evidence::view::AssessmentView<'data>,
) -> Result<inventory_assessment::report::redaction::ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [inventory_core::inventory::AccountId; 0] = [];
    let resources: [inventory_core::inventory::ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

#[test]
fn priced_observation_flows_intake_to_csv_row() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/orphaned")?;
    let policy = CloudWatchPolicy::default_policy();
    let amount =
        observation_amount(CheckId::OrphanedPaidAlarms, alarm_evidence(3), policy).expect("priced");
    assert_eq!(amount, 30_000_000, "3 alarms × $10, in USD micros");

    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let obs = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            obs,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let recommendation = current_savings_recommendation(
        &builder,
        &obs,
        "cloudwatch-alarm",
        &mut amount_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let view = builder.finish();
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,30,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn both_checks_stay_isolated_across_intake_and_csv() -> Result<(), Box<dyn Error>> {
    let metric_res = metric_key("metric/app/latency")?;
    let alarm_res = alarm_key("alarm/orphaned")?;
    let policy = CloudWatchPolicy::default_policy();
    let metric_amount =
        observation_amount(CheckId::UnusedCustomMetrics, metric_evidence(40), policy)
            .expect("priced");
    let alarm_amount =
        observation_amount(CheckId::OrphanedPaidAlarms, alarm_evidence(3), policy).expect("priced");
    assert_eq!(metric_amount, 80_000_000, "40 metrics × $2, in USD micros");
    assert_eq!(alarm_amount, 30_000_000);

    let mut log = FindingLog::new();
    let mut metric_snapshot = Vec::new();
    let mut alarm_snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let metric_obs = observation(
        CheckId::UnusedCustomMetrics,
        metric_evidence(40),
        &metric_res,
        1,
    );
    let alarm_obs = observation(
        CheckId::OrphanedPaidAlarms,
        alarm_evidence(3),
        &alarm_res,
        1,
    );
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut metric_snapshot,
            metric_obs,
            "cloudwatch-metric"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut alarm_snapshot,
            alarm_obs,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    assert_eq!(log.entries().len(), 2);

    // Pack boundary: each ID prices only its own evidence.
    let pack = evaluate_pack(
        &[
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: inventory_assessment::waste::wcloudwatch03::pack::SubjectKey::new(
                    "123456789012",
                    "us-east-1",
                    "metric/app/latency",
                )
                .expect("valid subject"),
                evidence: metric_evidence(40),
            },
            PackInput {
                check: CheckId::OrphanedPaidAlarms,
                subject: inventory_assessment::waste::wcloudwatch03::pack::SubjectKey::new(
                    "123456789012",
                    "us-east-1",
                    "alarm/orphaned",
                )
                .expect("valid subject"),
                evidence: alarm_evidence(3),
            },
        ],
        policy,
    );
    let inventory_assessment::waste::wcloudwatch03::pack::PackOutcome::Published(findings) = pack
    else {
        return Err("pack should publish".into());
    };
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].monthly_savings, 30);
    assert_eq!(findings[1].monthly_savings, 80);

    // CSV: the metric section projects only the metric finding at its price.
    let metric_rec = current_savings_recommendation(
        &builder,
        &metric_obs,
        "cloudwatch-metric",
        &mut amount_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let view = builder.finish();
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[metric_rec])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,80,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn invalid_after_valid_keeps_prior_price_and_recovery_replaces() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/recovery")?;
    let mut log = FindingLog::new();
    let mut valid_snapshot = Vec::new();
    let mut recovered_snapshot = Vec::new();
    let mut prior_buffer = String::new();
    let mut recovered_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let valid = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut valid_snapshot,
            valid,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );

    // Missing rate evidence is rejected by the classified adapter before any
    // section is touched, so the prior section stays current at 30.
    let invalid = CloudWatchObservation {
        evidence: {
            let mut evidence = alarm_evidence(4);
            evidence.rate_quote = None;
            evidence.rate_failure = Some(
                inventory_assessment::waste::wcloudwatch03::CloudWatchPriceFailure::CurrencyAbsent,
            );
            evidence
        },
        evidence_reference: EvidenceReference::from_bytes([12u8; 32]),
        observed_at_ms: 1_735_689_600_001,
        ..observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 2)
    };
    assert_eq!(
        record_cloudwatch_observation(&mut log, invalid),
        Err(CloudWatchIntakeError::NotAssessed(
            inventory_assessment::waste::wcloudwatch03::NotAssessedReason::PriceUnavailable(
                inventory_assessment::waste::wcloudwatch03::CloudWatchPriceFailure::CurrencyAbsent
            )
        ))
    );
    assert_eq!(
        log.entries().len(),
        1,
        "rejected turn leaves the ledger untouched"
    );
    let prior = current_savings_recommendation(
        &builder,
        &valid,
        "cloudwatch-alarm",
        &mut prior_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(prior.evidence_period(), 1);
    assert_eq!(prior.amount().map(|amount| amount.as_str()), Some("30"));

    // Recovery: the next valid observation replaces normally and the CSV now
    // carries the recovered price at the new period.
    let recovered = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(1), &key, 3);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut recovered_snapshot,
            recovered,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    let rec = current_savings_recommendation(
        &builder,
        &recovered,
        "cloudwatch-alarm",
        &mut recovered_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let view = builder.finish();
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[rec])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,10,USD,monthly,known\r\n")
    );
    // The prior section retired to history: the current view keeps exactly one
    // section; history is not scanned for a fallback price.
    assert_eq!(view.sections().len(), 1);
    assert_eq!(view.historical_sections().len(), 1);
    Ok(())
}

#[test]
fn projection_refuses_period_not_in_current_section() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/stale")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let valid = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            valid,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let stale = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 9);
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &stale,
            "cloudwatch-alarm",
            &mut amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::FindingNotFound)
    );
    Ok(())
}

#[test]
fn monthly_cloudwatch_amount_rejects_annual_period_without_csv_claim() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/monthly-only")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let observation = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(1), &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            observation,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &observation,
            "cloudwatch-alarm",
            &mut amount_buffer,
            "USD",
            BillingPeriod::Annual,
        ),
        Err(CloudWatchProjectionError::UnsupportedBillingPeriod)
    );
    assert!(amount_buffer.is_empty());
    Ok(())
}

#[test]
fn rule_ids_stay_stable_per_check() {
    assert_eq!(rule_id_for(CheckId::UnusedCustomMetrics), METRIC_RULE_ID);
    assert_eq!(rule_id_for(CheckId::OrphanedPaidAlarms), ALARM_RULE_ID);
    assert_eq!(METRIC_RULE_ID, b"wcloudwatch03.unused_custom_metrics");
    assert_eq!(ALARM_RULE_ID, b"wcloudwatch03.orphaned_paid_alarms");
}

#[test]
fn conflicting_amount_replay_is_rejected_atomically_before_publish() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/conflict")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let valid = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            valid,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    // Same identity, different classified amount: rejected before the ledger
    // or any section is touched.
    let conflicting = CloudWatchObservation {
        evidence: alarm_evidence(4),
        evidence_reference: EvidenceReference::from_bytes([15u8; 32]),
        ..valid
    };
    assert_eq!(
        record_cloudwatch_observation(&mut log, conflicting),
        Err(CloudWatchIntakeError::ConflictingObservation)
    );
    assert_eq!(log.entries().len(), 1);
    let current = current_savings_recommendation(
        &builder,
        &valid,
        "cloudwatch-alarm",
        &mut amount_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(current.amount().map(|amount| amount.as_str()), Some("30"));
    let view = builder.finish();
    assert_eq!(view.sections().len(), 1);
    assert_eq!(view.historical_sections().len(), 0);

    // Reverse order on a fresh ledger: the first amount publishes, the
    // conflicting replay is rejected and the published price survives.
    let mut fresh_log = FindingLog::new();
    let mut fresh_snapshot = Vec::new();
    let mut fresh_buffer = String::new();
    let mut fresh_builder = ViewBuilder::new();
    let other = CloudWatchObservation {
        evidence: alarm_evidence(5),
        ..valid
    };
    assert_eq!(
        turn(
            &mut fresh_log,
            &mut fresh_builder,
            &mut fresh_snapshot,
            other,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let back = CloudWatchObservation {
        evidence: alarm_evidence(3),
        evidence_reference: EvidenceReference::from_bytes([16u8; 32]),
        ..valid
    };
    assert_eq!(
        record_cloudwatch_observation(&mut fresh_log, back),
        Err(CloudWatchIntakeError::ConflictingObservation)
    );
    assert_eq!(fresh_log.entries().len(), 1);
    let fresh_current = current_savings_recommendation(
        &fresh_builder,
        &other,
        "cloudwatch-alarm",
        &mut fresh_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        fresh_current.amount().map(|amount| amount.as_str()),
        Some("50")
    );
    let fresh_view = fresh_builder.finish();
    assert_eq!(fresh_view.sections().len(), 1);
    assert_eq!(fresh_view.historical_sections().len(), 0);
    Ok(())
}

#[test]
fn same_value_replay_is_idempotent_across_intake() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/replay")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let first = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            first,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let replay = CloudWatchObservation {
        evidence_reference: EvidenceReference::from_bytes([17u8; 32]),
        ..first
    };
    assert_eq!(
        record_cloudwatch_observation(&mut log, replay),
        Ok(CloudWatchIntakeOutcome::Duplicate)
    );
    assert_eq!(log.entries().len(), 1, "replay adds no second finding");
    let invalid_replay = CloudWatchObservation {
        evidence_source: b"",
        ..replay
    };
    assert!(matches!(
        record_cloudwatch_observation(&mut log, invalid_replay),
        Err(CloudWatchIntakeError::Fact(_))
    ));
    assert_eq!(
        log.entries().len(),
        1,
        "invalid replay cannot bypass validation"
    );
    let recommendation = current_savings_recommendation(
        &builder,
        &first,
        "cloudwatch-alarm",
        &mut amount_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(recommendation.evidence_period(), 1);
    assert_eq!(
        recommendation.amount().map(|amount| amount.as_str()),
        Some("30")
    );
    let view = builder.finish();
    assert_eq!(view.sections().len(), 1);
    assert_eq!(view.historical_sections().len(), 0);
    Ok(())
}

#[test]
fn both_ids_project_one_recommendation_each_from_one_section() -> Result<(), Box<dyn Error>> {
    let resource = cloudwatch_resource_key(
        "123456789012",
        "us-east-1",
        "AWS::CloudWatch::Alarm",
        "alarm/both",
    )?;
    let mut log = FindingLog::new();
    let mut metric_snapshot = Vec::new();
    let mut alarm_snapshot = Vec::new();
    let mut metric_amount_buffer = String::new();
    let mut alarm_amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let metric_obs = CloudWatchObservation {
        check: CheckId::UnusedCustomMetrics,
        evidence: metric_evidence(40),
        ..observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &resource, 1)
    };
    let alarm_obs = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &resource, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut metric_snapshot,
            metric_obs,
            "cloudwatch-both"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut alarm_snapshot,
            alarm_obs,
            "cloudwatch-both"
        ),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    assert_eq!(
        log.entries().len(),
        2,
        "one finding per rule ID and subject"
    );
    let recommendations = current_savings_recommendations(
        &builder,
        [metric_obs, alarm_obs],
        "cloudwatch-both",
        [&mut metric_amount_buffer, &mut alarm_amount_buffer],
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(recommendations.len(), 2);
    let amounts: Vec<Option<&str>> = recommendations
        .iter()
        .map(|r| r.amount().map(|a| a.as_str()))
        .collect();
    assert_eq!(amounts, vec![Some("80"), Some("30")]);
    let view = builder.finish();
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &recommendations)?;
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(rows.len(), 2);
    assert!(rows.contains(&"123456789012,80,USD,monthly,known"));
    assert!(rows.contains(&"123456789012,30,USD,monthly,known"));
    Ok(())
}

#[test]
fn both_ids_projection_refuses_partial_section_fail_closed() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/partial")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut metric_amount_buffer = String::new();
    let mut alarm_amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let alarm_obs = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            alarm_obs,
            "cloudwatch-partial"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    // The metric rule is not in the section: the whole projection is refused,
    // never a partial single-ID result.
    let metric_obs = observation(CheckId::UnusedCustomMetrics, metric_evidence(40), &key, 1);
    assert_eq!(
        current_savings_recommendations(
            &builder,
            [metric_obs, alarm_obs],
            "cloudwatch-partial",
            [&mut metric_amount_buffer, &mut alarm_amount_buffer],
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::FindingNotFound)
    );
    Ok(())
}

#[test]
fn unpriced_observation_is_not_assessed_and_publishes_nothing() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/unpriced")?;
    let mut log = FindingLog::new();
    let builder = ViewBuilder::new();
    // Unresolvable rate: NotAssessed. The intake refuses the observation
    // outright rather than publishing a zero-savings row.
    let unpriced = CloudWatchObservation {
        evidence: {
            let mut evidence = alarm_evidence(3);
            evidence.rate_quote = None;
            evidence
        },
        ..observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 1)
    };
    assert_eq!(
        record_cloudwatch_observation(&mut log, unpriced),
        Err(CloudWatchIntakeError::NotAssessed(
            inventory_assessment::waste::wcloudwatch03::NotAssessedReason::MissingRate
        ))
    );
    assert!(log.entries().is_empty());
    let view = builder.finish();
    assert_eq!(view.sections().len(), 0);
    assert_eq!(view.historical_sections().len(), 0);
    Ok(())
}

#[test]
fn same_alarm_id_in_two_regions_stays_independent() -> Result<(), Box<dyn Error>> {
    let east = cloudwatch_resource_key(
        "123456789012",
        "us-east-1",
        "AWS::CloudWatch::Alarm",
        "alarm/shared",
    )?;
    let west = cloudwatch_resource_key(
        "123456789012",
        "us-west-2",
        "AWS::CloudWatch::Alarm",
        "alarm/shared",
    )?;
    assert_ne!(cloudwatch_subject_key(&east), cloudwatch_subject_key(&west));

    let mut east_observation =
        observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &east, 7);
    let mut west_observation =
        observation(CheckId::OrphanedPaidAlarms, alarm_evidence(4), &west, 7);
    east_observation.evidence_reference = EvidenceReference::from_bytes([21u8; 32]);
    west_observation.evidence_reference = EvidenceReference::from_bytes([22u8; 32]);

    let mut log = FindingLog::new();
    assert_eq!(
        record_cloudwatch_observation(&mut log, east_observation),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    assert_eq!(
        record_cloudwatch_observation(&mut log, west_observation),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    assert_eq!(log.entries().len(), 2);

    let east_snapshot = cloudwatch_subject_findings(&log, &east);
    let west_snapshot = cloudwatch_subject_findings(&log, &west);
    assert_eq!(east_snapshot.len(), 1);
    assert_eq!(west_snapshot.len(), 1);
    let west_coverage = [ResourceCoverageEvidence::new(
        &west,
        Eligibility::Eligible,
        true,
        west_observation.evidence_source,
    )];
    let west_links = [
        (&east, west_observation.evidence_source),
        (&west, west_observation.evidence_source),
    ];
    let east_refs: Vec<&Finding> = east_snapshot.iter().collect();
    let west_refs: Vec<&Finding> = west_snapshot.iter().collect();
    let mut east_amount = String::new();
    let mut west_amount = String::new();
    let mut builder = ViewBuilder::new();
    publish_cloudwatch_section(
        &east_snapshot,
        &mut builder,
        east_observation,
        "cloudwatch-east",
    )?;
    builder.add_section(SectionInput {
        id: "cloudwatch-west",
        status: SectionStatus::Complete,
        findings: &west_refs,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &west_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &west_links,
        scope_explanations: &[],
        observed_at_ms: west_observation.observed_at_ms,
    })?;

    let east_recommendation = current_savings_recommendation(
        &builder,
        &east_observation,
        "cloudwatch-east",
        &mut east_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let west_recommendation = current_savings_recommendation(
        &builder,
        &west_observation,
        "cloudwatch-west",
        &mut west_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        east_recommendation.amount().map(|amount| amount.as_str()),
        Some("30")
    );
    assert_eq!(
        west_recommendation.amount().map(|amount| amount.as_str()),
        Some("40")
    );

    let wrong_region_coverage = [ResourceCoverageEvidence::new(
        &west,
        Eligibility::Eligible,
        true,
        east_observation.evidence_source,
    )];
    let wrong_region_links = [(&west, east_observation.evidence_source)];
    let wrong_region_bindings = [FindingResourceBinding::new(
        east_refs.first().copied().expect("east finding"),
        &west,
    )];
    let wrong_region = SectionInput {
        id: "cloudwatch-wrong-region",
        status: SectionStatus::Complete,
        findings: &east_refs,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &wrong_region_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &wrong_region_links,
        scope_explanations: &[],
        observed_at_ms: east_observation.observed_at_ms,
    };
    assert!(matches!(
        builder.add_section_with_finding_resources(wrong_region, &wrong_region_bindings),
        Err(ViewError::FindingWithoutEvidence)
    ));
    assert!(builder.section("cloudwatch-wrong-region").is_none());

    let view = builder.finish();
    assert_eq!(view.sections().len(), 2);
    let mut findings = view.findings();
    let first = findings.next().expect("east finding");
    let second = findings.next().expect("west finding");
    assert!(findings.next().is_none());
    assert_ne!(first.stable_id(), second.stable_id());
    assert!(
        (first.resource() == &east && second.resource() == &west)
            || (first.resource() == &west && second.resource() == &east)
    );
    Ok(())
}

#[test]
fn protected_alarm_is_no_match_and_publishes_no_cleanup_guidance() -> Result<(), Box<dyn Error>> {
    let key = alarm_key("alarm/protected")?;
    let mut log = FindingLog::new();
    let builder = ViewBuilder::new();
    let protected = CloudWatchObservation {
        evidence: {
            let mut evidence = alarm_evidence(3);
            evidence.protection = Some(true);
            evidence
        },
        ..observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3), &key, 1)
    };
    assert_eq!(
        record_cloudwatch_observation(&mut log, protected),
        Err(CloudWatchIntakeError::NoMatch)
    );
    assert!(log.entries().is_empty());
    let view = builder.finish();
    assert_eq!(view.sections().len(), 0);
    Ok(())
}

fn subject_finding(subject: &[u8]) -> Result<Finding, Box<dyn Error>> {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        1,
        1_000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Ok(Finding::new(
        b"subject-linker-rule",
        b"1",
        subject,
        b"subject-source",
        EvidenceReference::from_bytes([41u8; 32]),
        1,
        envelope,
    )?)
}

fn add_subject_finding<'a>(
    builder: &mut ViewBuilder<'a>,
    finding: &'a Finding,
    resource: &'a ResourceKey,
    explicit_binding: bool,
) -> Result<(), ViewError> {
    let findings = [finding];
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        b"subject-source",
    )];
    let links = [(resource, b"subject-source".as_slice())];
    let input = SectionInput {
        id: "subject-linker",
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
        observed_at_ms: 1,
    };
    if explicit_binding {
        builder.add_section_with_finding_resources(
            input,
            &[FindingResourceBinding::new(finding, resource)],
        )
    } else {
        builder.add_section(input)
    }
}

#[test]
fn valid_legacy_id_shaped_like_another_canonical_key_stays_legacy() -> Result<(), Box<dyn Error>> {
    let other = alarm_key("alarm/canonical-other")?;
    let other_canonical = cloudwatch_subject_key(&other);
    let separator = other_canonical
        .iter()
        .position(|byte| *byte == 0)
        .expect("canonical namespace terminator");
    let legacy_id = format!(
        "aws-inventory/resource-key/v1:{}",
        std::str::from_utf8(&other_canonical[separator + 1..])?
    );
    assert!(ResourceId::is_valid(&legacy_id));

    let legacy = alarm_key(&legacy_id)?;
    let finding = subject_finding(legacy_id.as_bytes())?;
    let mut builder = ViewBuilder::new();
    add_subject_finding(&mut builder, &finding, &legacy, true)?;
    let view = builder.finish();
    assert_eq!(
        view.findings().next().expect("legacy finding").resource(),
        &legacy
    );
    Ok(())
}

#[test]
fn canonical_subject_namespace_is_disjoint_and_links_without_binding() -> Result<(), Box<dyn Error>>
{
    let resource = alarm_key("alarm/canonical")?;
    let canonical = cloudwatch_subject_key(&resource);
    let canonical_text = std::str::from_utf8(canonical.as_slice())?;
    assert!(!ResourceId::is_valid(canonical_text));

    let finding = subject_finding(canonical.as_slice())?;
    let mut builder = ViewBuilder::new();
    add_subject_finding(&mut builder, &finding, &resource, false)?;
    let view = builder.finish();
    assert_eq!(
        view.findings()
            .next()
            .expect("canonical finding")
            .resource(),
        &resource
    );
    Ok(())
}
