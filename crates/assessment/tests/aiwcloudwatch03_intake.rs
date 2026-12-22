use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    FindingLog, ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder, ViewError, scoped_resource_subject_key,
};
use inventory_assessment::prices::p01::Currency;
use inventory_assessment::prices::p02::{PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{ItemRateQuery, RateCandidate};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv, rows as savings_rows,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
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
use inventory_assessment::waste::wcloudwatch03::{
    CloudWatchPriceFailure, CloudWatchRateQuote, NotAssessedReason,
};
use inventory_core::inventory::ResourceKey;
use inventory_fleet_core::Partition;

mod fallible_assertions {
    macro_rules! fallible_assert {
        ($condition:expr $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other(format!(
                "assertion failed: {}",
                stringify!($condition)
            )).into());
        }
    };
    ($condition:expr, $($argument:tt)+) => {
        if !$condition {
            return Err(std::io::Error::other(format!($($argument)+)).into());
        }
    };
}

    macro_rules! fallible_assert_eq {
    ($actual:expr, $expected:expr $(,)?) => {
        let actual = &$actual;
        let expected = &$expected;
        if actual != expected {
            return Err(std::io::Error::other(format!(
                "assertion failed: actual `{:?}` did not equal expected `{:?}`",
                actual, expected
            )).into());
        }
    };
    ($actual:expr, $expected:expr, $($argument:tt)+) => {
        let actual = &$actual;
        let expected = &$expected;
        if actual != expected {
            return Err(std::io::Error::other(format!($($argument)+)).into());
        }
    };
}

    macro_rules! fallible_assert_ne {
        ($actual:expr, $expected:expr $(,)?) => {
            let actual = &$actual;
            let expected = &$expected;
            if actual == expected {
                return Err(std::io::Error::other(format!(
                    "assertion failed: actual `{:?}` equaled unexpected `{:?}`",
                    actual, expected
                ))
                .into());
            }
        };
    }

    pub(crate) use {fallible_assert, fallible_assert_eq, fallible_assert_ne};
}

fn test_some<T>(value: Option<T>) -> Result<T, std::io::Error> {
    value.ok_or_else(|| std::io::Error::other("expected a valid test subject"))
}

fn test_first<T>(values: &[T]) -> Result<&T, std::io::Error> {
    values
        .first()
        .ok_or_else(|| std::io::Error::other("expected at least one value"))
}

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

fn catalog_quote(
    check: CheckId,
    alarm_kind: Option<AlarmKind>,
) -> Result<CloudWatchRateQuote, Box<dyn Error>> {
    catalog_quote_for_region(check, alarm_kind, "us-east-1")
}

fn catalog_quote_for_region(
    check: CheckId,
    alarm_kind: Option<AlarmKind>,
    region: &str,
) -> Result<CloudWatchRateQuote, Box<dyn Error>> {
    let (sku, unit, amount) = match check {
        CheckId::UnusedCustomMetrics => ("CW-METRIC-SKU", "Metrics", "2"),
        CheckId::OrphanedPaidAlarms => ("CW-ALARM-SKU", "Alarms", "10"),
    };
    let dimension = format!("{sku}.CW-OD.SharedRate");
    let mut product_attributes = serde_json::json!({
        "regionCode": region,
        "servicecode": "AmazonCloudWatch"
    });
    if let Some(kind) = alarm_kind
        && let Some(attributes) = product_attributes.as_object_mut()
    {
        attributes.entry("alarmType".to_owned()).or_insert_with(|| {
            serde_json::json!(match kind {
                AlarmKind::StandardResolution => "Standard Resolution",
                AlarmKind::HighResolution => "High Resolution",
                AlarmKind::Composite => "Composite",
            })
        });
    }
    let source = serde_json::to_vec(&serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2025-01-01T00:00:00Z",
        "products": {
            (sku): {"sku": sku, "attributes": product_attributes}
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
    }))?;
    let region = inventory_core::inventory::Region::parse(region)?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), &source)?;
    let candidates = [RateCandidate {
        sku,
        dimension_code: &dimension,
    }];
    let mut dimensions = vec![
        ("regionCode", region.as_str()),
        ("servicecode", "AmazonCloudWatch"),
    ];
    if let Some(kind) = alarm_kind {
        dimensions.push((
            "alarmType",
            match kind {
                AlarmKind::StandardResolution => "Standard Resolution",
                AlarmKind::HighResolution => "High Resolution",
                AlarmKind::Composite => "Composite",
            },
        ));
    }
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
        currency: Currency::parse("USD")?,
        at: PriceInstant::parse("2025-01-01T00:00:00Z")?,
        tier: 0,
    };
    CloudWatchRateQuote::resolve(check, alarm_kind, &index, query).map_err(|error| {
        std::io::Error::other(format!(
            "CloudWatch test quote resolution failed: {error:?}"
        ))
        .into()
    })
}

fn metric_evidence(count: i128) -> Result<CloudWatchEvidence, Box<dyn Error>> {
    Ok(CloudWatchEvidence {
        resource_kind: ResourceKind::CustomMetric,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: count,
        datapoints: Some(0),
        dependency_references: Some(0),
        alarm_kind: None,
        alarm_metric_present: None,
        orphaned_alarm_count: None,
        lookback_days: Some(30),
        rate_quote: Some(catalog_quote(CheckId::UnusedCustomMetrics, None)?),
        rate_failure: None,
        protection: Some(false),
        retention_days: Some(1),
    })
}

fn alarm_evidence(count: i128) -> Result<CloudWatchEvidence, Box<dyn Error>> {
    Ok(CloudWatchEvidence {
        resource_kind: ResourceKind::Alarm,
        namespace_class: NamespaceClass::CustomNamespace,
        unused_metric_count: 0,
        datapoints: None,
        dependency_references: Some(0),
        alarm_kind: Some(AlarmKind::StandardResolution),
        alarm_metric_present: Some(false),
        orphaned_alarm_count: Some(count),
        lookback_days: Some(14),
        rate_quote: Some(catalog_quote(
            CheckId::OrphanedPaidAlarms,
            Some(AlarmKind::StandardResolution),
        )?),
        rate_failure: None,
        protection: Some(false),
        retention_days: None,
    })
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
    Ok(
        if replacing && matches!(outcome, CloudWatchIntakeOutcome::Published) {
            CloudWatchIntakeOutcome::Replaced
        } else {
            outcome
        },
    )
}

fn safe_report<'data>(
    view: &inventory_assessment::evidence::view::AssessmentView<'data>,
) -> Result<inventory_assessment::report::redaction::ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [inventory_core::inventory::AccountId; 0] = [];
    let resources: [inventory_core::inventory::ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

#[test]
fn observation_amount_requires_matching_region_and_date_context() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let policy = CloudWatchPolicy::default_policy();
    let key = alarm_key("alarm/context")?;
    let evidence = alarm_evidence(3)?;
    assert_eq!(
        observation_amount(
            CheckId::OrphanedPaidAlarms,
            evidence,
            policy,
            key.region.as_str(),
            None,
        ),
        None,
    );
    assert_eq!(
        observation_amount(
            CheckId::OrphanedPaidAlarms,
            evidence,
            policy,
            "eu-west-1",
            Some((2025, 1, 1)),
        ),
        None,
    );
    assert_eq!(
        observation_amount(
            CheckId::OrphanedPaidAlarms,
            evidence,
            policy,
            key.region.as_str(),
            Some((2025, 1, 2)),
        ),
        None,
    );
    assert_eq!(
        observation_amount(
            CheckId::OrphanedPaidAlarms,
            evidence,
            policy,
            key.region.as_str(),
            Some((2025, 2, 29)),
        ),
        None,
    );
    assert_eq!(
        observation_amount(
            CheckId::OrphanedPaidAlarms,
            evidence,
            policy,
            key.region.as_str(),
            Some((2025, 1, 1)),
        ),
        Some(30_000_000),
    );
    Ok(())
}

#[test]
fn priced_observation_flows_intake_to_csv_row() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let key = alarm_key("alarm/orphaned")?;
    let policy = CloudWatchPolicy::default_policy();
    let amount = observation_amount(
        CheckId::OrphanedPaidAlarms,
        alarm_evidence(3)?,
        policy,
        key.region.as_str(),
        Some((2025, 1, 1)),
    )
    .ok_or("priced observation required")?;
    assert_eq!(amount, 30_000_000, "3 alarms × $10, in USD micros");

    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let obs = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1);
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
fn metric_retention_exclusion_revokes_and_restores_current_recommendation()
-> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let resource = metric_key("metric/app/retained")?;
    let mut log = FindingLog::new();
    let mut priced_snapshot = Vec::new();
    let mut retained_snapshot = Vec::new();
    let mut recovered_snapshot = Vec::new();
    let mut amount = String::new();
    let mut builder = ViewBuilder::new();
    let eligible_evidence = metric_evidence(40)?;
    assert_eq!(eligible_evidence.resource_kind, ResourceKind::CustomMetric);
    assert_eq!(
        eligible_evidence.namespace_class,
        NamespaceClass::CustomNamespace
    );
    assert_eq!(eligible_evidence.unused_metric_count, 40);
    assert_eq!(eligible_evidence.datapoints, Some(0));
    assert_eq!(eligible_evidence.dependency_references, Some(0));
    assert_eq!(eligible_evidence.lookback_days, Some(30));
    assert!(eligible_evidence.rate_quote.is_some());
    assert_eq!(eligible_evidence.rate_failure, None);
    assert_eq!(eligible_evidence.protection, Some(false));
    let priced = observation(
        CheckId::UnusedCustomMetrics,
        eligible_evidence,
        &resource,
        1,
    );
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut priced_snapshot,
            priced,
            "metric-retention",
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    {
        let recommendation = current_savings_recommendation(
            &builder,
            &priced,
            "metric-retention",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(
            recommendation.amount().map(|value| value.as_str()),
            Some("80")
        );
    }

    let mut retained_evidence = eligible_evidence;
    retained_evidence.retention_days = Some(15);
    assert_eq!(
        inventory_assessment::waste::wcloudwatch03::classify(
            CheckId::UnusedCustomMetrics,
            retained_evidence,
            CloudWatchPolicy::default_policy(),
            resource.region.as_str(),
            Some((2025, 1, 1)),
        ),
        inventory_assessment::waste::wcloudwatch03::Classification::Excluded(
            inventory_assessment::waste::wcloudwatch03::ExclusionReason::Retention,
        )
    );
    let retained = observation(
        CheckId::UnusedCustomMetrics,
        retained_evidence,
        &resource,
        2,
    );
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut retained_snapshot,
            retained,
            "metric-retention",
        ),
        Ok(CloudWatchIntakeOutcome::NoMatch)
    );
    let current = cloudwatch_subject_findings(&log, &resource);
    assert_eq!(current.len(), 1);
    assert_eq!(
        test_first(&current)?.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        test_first(&current)?.envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &retained,
            "metric-retention",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(
            CloudWatchIntakeError::NoMatch
        ))
    ));

    let mut recovered_evidence = eligible_evidence;
    recovered_evidence.retention_days = Some(14);
    let recovered = observation(
        CheckId::UnusedCustomMetrics,
        recovered_evidence,
        &resource,
        3,
    );
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut recovered_snapshot,
            recovered,
            "metric-retention",
        ),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    let recommendation = current_savings_recommendation(
        &builder,
        &recovered,
        "metric-retention",
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(recommendation.evidence_period(), 3);
    assert_eq!(
        recommendation.amount().map(|value| value.as_str()),
        Some("80")
    );
    Ok(())
}

#[test]
fn both_checks_stay_isolated_across_intake_and_csv() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let metric_res = metric_key("metric/app/latency")?;
    let alarm_res = alarm_key("alarm/orphaned")?;
    let policy = CloudWatchPolicy::default_policy();
    let metric_amount = observation_amount(
        CheckId::UnusedCustomMetrics,
        metric_evidence(40)?,
        policy,
        metric_res.region.as_str(),
        Some((2025, 1, 1)),
    )
    .ok_or("priced observation required")?;
    let alarm_amount = observation_amount(
        CheckId::OrphanedPaidAlarms,
        alarm_evidence(3)?,
        policy,
        alarm_res.region.as_str(),
        Some((2025, 1, 1)),
    )
    .ok_or("priced observation required")?;
    assert_eq!(metric_amount, 80_000_000, "40 metrics × $2, in USD micros");
    assert_eq!(alarm_amount, 30_000_000);

    let mut log = FindingLog::new();
    let mut metric_snapshot = Vec::new();
    let mut alarm_snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let metric_obs = observation(
        CheckId::UnusedCustomMetrics,
        metric_evidence(40)?,
        &metric_res,
        1,
    );
    let alarm_obs = observation(
        CheckId::OrphanedPaidAlarms,
        alarm_evidence(3)?,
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

    let pack = evaluate_pack(
        &[
            PackInput {
                check: CheckId::UnusedCustomMetrics,
                subject: test_some(
                    inventory_assessment::waste::wcloudwatch03::pack::SubjectKey::new(
                        "123456789012",
                        "us-east-1",
                        "metric/app/latency",
                    ),
                )?,
                observed_at_ms: metric_obs.observed_at_ms,
                evidence: metric_evidence(40)?,
            },
            PackInput {
                check: CheckId::OrphanedPaidAlarms,
                subject: test_some(
                    inventory_assessment::waste::wcloudwatch03::pack::SubjectKey::new(
                        "123456789012",
                        "us-east-1",
                        "alarm/orphaned",
                    ),
                )?,
                observed_at_ms: alarm_obs.observed_at_ms,
                evidence: alarm_evidence(3)?,
            },
        ],
        policy,
    );
    let inventory_assessment::waste::wcloudwatch03::pack::PackOutcome::Published(findings) = pack
    else {
        return Err("pack should publish".into());
    };
    assert_eq!(findings.len(), 2);
    let mut savings = findings.iter().map(|finding| finding.monthly_savings);
    assert_eq!(savings.next(), Some(30_000_000));
    assert_eq!(savings.next(), Some(80_000_000));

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
fn missing_rate_revokes_stale_price_and_recovery_replaces() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let key = alarm_key("alarm/recovery")?;
    let mut log = FindingLog::new();
    let mut valid_snapshot = Vec::new();
    let mut unavailable_snapshot = Vec::new();
    let mut recovered_snapshot = Vec::new();
    let mut prior_buffer = String::new();
    let mut invalid_buffer = String::new();
    let mut recovered_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let valid = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1);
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
    let stale_recommendation = current_savings_recommendation(
        &builder,
        &valid,
        "cloudwatch-alarm",
        &mut prior_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        stale_recommendation.amount().map(|amount| amount.as_str()),
        Some("30")
    );

    let invalid = CloudWatchObservation {
        evidence: {
            let mut evidence = alarm_evidence(4)?;
            evidence.rate_quote = None;
            evidence.rate_failure = Some(CloudWatchPriceFailure::CurrencyAbsent);
            evidence
        },
        evidence_reference: EvidenceReference::from_bytes([12u8; 32]),
        observed_at_ms: 1_735_689_600_001,
        ..observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 2)
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut unavailable_snapshot,
            invalid,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::NotAssessed(
            NotAssessedReason::PriceUnavailable(CloudWatchPriceFailure::CurrencyAbsent)
        ))
    );
    let unavailable_findings = cloudwatch_subject_findings(&log, &key);
    assert_eq!(unavailable_findings.len(), 1);
    assert_eq!(
        test_first(&unavailable_findings)?
            .envelope()
            .coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        test_first(&unavailable_findings)?.envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &invalid,
            "cloudwatch-alarm",
            &mut invalid_buffer,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(
            CloudWatchIntakeError::NotAssessed(NotAssessedReason::PriceUnavailable(
                CloudWatchPriceFailure::CurrencyAbsent
            ))
        ))
    ));

    let recovered = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(1)?, &key, 3);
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
    let historical_match = view
        .historical_sections()
        .iter()
        .flat_map(|section| section.findings())
        .find(|finding| finding.stable_id() == stale_recommendation.finding_id())
        .ok_or("stale recommendation should bind to historical finding")?;
    assert_eq!(historical_match.resource(), &key);
    let safe = safe_report(&view)?;
    let stale_rows = savings_rows(&view, &safe, &[stale_recommendation])?.collect::<Vec<_>>();
    assert!(stale_rows.is_empty());
    let stale_csv = encode_savings_csv(&view, &safe, &[stale_recommendation])?;
    assert_eq!(stale_csv, SAVINGS_CSV_HEADER);
    let recovered_rows = savings_rows(&view, &safe, &[rec])?.collect::<Vec<_>>();
    assert_eq!(recovered_rows.len(), 1);
    assert_eq!(recovered_rows[0].finding_id(), rec.finding_id());
    let csv = encode_savings_csv(&view, &safe, &[rec])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,10,USD,monthly,known\r\n")
    );
    assert_eq!(recovered_buffer, "10");
    assert_eq!(view.sections().len(), 1);
    assert_eq!(view.historical_sections().len(), 2);
    Ok(())
}

#[test]
fn rejected_observation_cannot_emit_prior_savings_csv_row() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let key = alarm_key("alarm/rejected-savings")?;
    let mut log = FindingLog::new();
    let mut valid_snapshot = Vec::new();
    let mut unavailable_snapshot = Vec::new();
    let mut prior_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let valid = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1);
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
    let stale = current_savings_recommendation(
        &builder,
        &valid,
        "cloudwatch-alarm",
        &mut prior_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(stale.amount().map(|amount| amount.as_str()), Some("30"));
    let invalid = CloudWatchObservation {
        evidence: {
            let mut evidence = alarm_evidence(4)?;
            evidence.rate_quote = None;
            evidence.rate_failure = Some(CloudWatchPriceFailure::CurrencyAbsent);
            evidence
        },
        evidence_reference: EvidenceReference::from_bytes([12u8; 32]),
        observed_at_ms: 1_735_689_600_001,
        ..observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 2)
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut unavailable_snapshot,
            invalid,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::NotAssessed(
            NotAssessedReason::PriceUnavailable(CloudWatchPriceFailure::CurrencyAbsent)
        ))
    );
    let view = builder.finish();
    let historical = view
        .historical_sections()
        .iter()
        .flat_map(|section| section.findings())
        .find(|finding| finding.stable_id() == stale.finding_id())
        .ok_or("prior recommendation should identify its historical finding")?;
    assert_eq!(historical.resource(), &key);
    let safe = safe_report(&view)?;
    let rows = savings_rows(&view, &safe, &[stale])?.collect::<Vec<_>>();
    assert!(rows.is_empty());
    assert_eq!(
        encode_savings_csv(&view, &safe, &[stale])?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn projection_refuses_period_not_in_current_section() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let key = alarm_key("alarm/stale")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let valid = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1);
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
    let stale = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 9);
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
fn paired_projection_rejects_different_periods() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let key = alarm_key("alarm/mixed-periods")?;
    let mut log = FindingLog::new();
    let mut metric_snapshot = Vec::new();
    let mut alarm_snapshot = Vec::new();
    let mut builder = ViewBuilder::new();
    let metric = observation(CheckId::UnusedCustomMetrics, metric_evidence(40)?, &key, 1);
    let alarm = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 2);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut metric_snapshot,
            metric,
            "cloudwatch-metric"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut alarm_snapshot,
            alarm,
            "cloudwatch-alarm"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    assert!(matches!(
        current_savings_recommendations(
            &builder,
            [metric, alarm],
            "cloudwatch-metric",
            [&mut String::new(), &mut String::new()],
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::ObservationMismatch)
    ));
    Ok(())
}

fn monthly_cloudwatch_amount_rejects_annual_period_without_csv_claim() -> Result<(), Box<dyn Error>>
{
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let key = alarm_key("alarm/monthly-only")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let observation = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(1)?, &key, 1);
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
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let key = alarm_key("alarm/conflict")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let valid = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1);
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
    let conflicting = CloudWatchObservation {
        evidence: alarm_evidence(4)?,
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

    let mut fresh_log = FindingLog::new();
    let mut fresh_snapshot = Vec::new();
    let mut fresh_buffer = String::new();
    let mut fresh_builder = ViewBuilder::new();
    let other = CloudWatchObservation {
        evidence: alarm_evidence(5)?,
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
        evidence: alarm_evidence(3)?,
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
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let key = alarm_key("alarm/replay")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let first = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1);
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
fn active_metric_signal_revokes_current_price_then_recovery_republishes()
-> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let resource = metric_key("metric/active-counterexample")?;
    let priced = observation(
        CheckId::UnusedCustomMetrics,
        metric_evidence(40)?,
        &resource,
        1,
    );
    let mut log = FindingLog::new();
    let mut priced_snapshot = Vec::new();
    let mut active_snapshot = Vec::new();
    let mut recovered_snapshot = Vec::new();
    let mut builder = ViewBuilder::new();
    let mut amount = String::new();
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut priced_snapshot,
            priced,
            "metric-active"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let current = current_savings_recommendation(
        &builder,
        &priced,
        "metric-active",
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(current.amount().map(|value| value.as_str()), Some("80"));
    let active = CloudWatchObservation {
        evidence: CloudWatchEvidence {
            datapoints: Some(1),
            ..priced.evidence
        },
        period: 2,
        observed_at_ms: priced.observed_at_ms + 1,
        ..priced
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut active_snapshot,
            active,
            "metric-active"
        ),
        Ok(CloudWatchIntakeOutcome::NoMatch)
    );
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &active,
            "metric-active",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(_))
    ));
    assert_eq!(log.entries().len(), 2);
    assert_eq!(cloudwatch_subject_findings(&log, &resource).len(), 1);
    let recovered = CloudWatchObservation {
        period: 3,
        observed_at_ms: priced.observed_at_ms + 2,
        ..priced
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut recovered_snapshot,
            recovered,
            "metric-active"
        ),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    let current = current_savings_recommendation(
        &builder,
        &recovered,
        "metric-active",
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(current.amount().map(|value| value.as_str()), Some("80"));
    assert_eq!(cloudwatch_subject_findings(&log, &resource).len(), 1);
    Ok(())
}

#[test]
fn active_alarm_metric_revokes_current_price_then_recovery_republishes()
-> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let resource = alarm_key("alarm/active-counterexample")?;
    let priced = observation(
        CheckId::OrphanedPaidAlarms,
        alarm_evidence(3)?,
        &resource,
        1,
    );
    let mut log = FindingLog::new();
    let mut priced_snapshot = Vec::new();
    let mut active_snapshot = Vec::new();
    let mut recovered_snapshot = Vec::new();
    let mut builder = ViewBuilder::new();
    let mut amount = String::new();
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut priced_snapshot,
            priced,
            "alarm-active"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let current = current_savings_recommendation(
        &builder,
        &priced,
        "alarm-active",
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(current.amount().map(|value| value.as_str()), Some("30"));
    let active = CloudWatchObservation {
        evidence: CloudWatchEvidence {
            alarm_metric_present: Some(true),
            ..priced.evidence
        },
        period: 2,
        observed_at_ms: priced.observed_at_ms + 1,
        ..priced
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut active_snapshot,
            active,
            "alarm-active"
        ),
        Ok(CloudWatchIntakeOutcome::NoMatch)
    );
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &active,
            "alarm-active",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(_))
    ));
    assert_eq!(log.entries().len(), 2);
    assert_eq!(cloudwatch_subject_findings(&log, &resource).len(), 1);
    let recovered = CloudWatchObservation {
        period: 3,
        observed_at_ms: priced.observed_at_ms + 2,
        ..priced
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut recovered_snapshot,
            recovered,
            "alarm-active"
        ),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    let current = current_savings_recommendation(
        &builder,
        &recovered,
        "alarm-active",
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(current.amount().map(|value| value.as_str()), Some("30"));
    assert_eq!(cloudwatch_subject_findings(&log, &resource).len(), 1);
    Ok(())
}
#[test]
fn both_ids_project_one_recommendation_each_from_one_section() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let resource = cloudwatch_resource_key(
        "123456789012",
        "us-east-1",
        "AWS::CloudWatch::Alarm",
        "alarm/both",
    )?;
    let mut log = FindingLog::new();
    let mut metric_snapshot = Vec::new();
    let mut alarm_snapshot = Vec::new();
    let mut metric_absent_snapshot = Vec::new();
    let mut metric_recovered_snapshot = Vec::new();
    let mut metric_amount_buffer = String::new();
    let mut alarm_amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let metric_obs = CloudWatchObservation {
        check: CheckId::UnusedCustomMetrics,
        evidence: metric_evidence(40)?,
        ..observation(
            CheckId::OrphanedPaidAlarms,
            alarm_evidence(3)?,
            &resource,
            1,
        )
    };
    let alarm_obs = observation(
        CheckId::OrphanedPaidAlarms,
        alarm_evidence(3)?,
        &resource,
        1,
    );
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
    let mut missing_rate_metric = metric_evidence(40)?;
    missing_rate_metric.rate_quote = None;
    missing_rate_metric.rate_failure = Some(CloudWatchPriceFailure::CurrencyAbsent);
    let missing_metric = CloudWatchObservation {
        evidence: missing_rate_metric,
        evidence_reference: EvidenceReference::from_bytes([21u8; 32]),
        observed_at_ms: 1_735_689_600_001,
        ..metric_obs
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut metric_absent_snapshot,
            missing_metric,
            "cloudwatch-both"
        ),
        Ok(CloudWatchIntakeOutcome::NotAssessed(
            NotAssessedReason::PriceUnavailable(CloudWatchPriceFailure::CurrencyAbsent,)
        ))
    );
    assert!(matches!(
        current_savings_recommendations(
            &builder,
            [missing_metric, alarm_obs],
            "cloudwatch-both",
            [&mut metric_amount_buffer, &mut alarm_amount_buffer],
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(
            CloudWatchIntakeError::NotAssessed(_)
        ))
    ));
    assert_eq!(cloudwatch_subject_findings(&log, &resource).len(), 2);
    assert!(
        cloudwatch_subject_findings(&log, &resource)
            .iter()
            .any(|finding| { finding.envelope().amount_basis() == AmountBasis::Absent })
    );
    let unaffected_alarm = current_savings_recommendation(
        &builder,
        &alarm_obs,
        "cloudwatch-both",
        &mut alarm_amount_buffer,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        unaffected_alarm.amount().map(|amount| amount.as_str()),
        Some("30")
    );
    let recovered_metric = CloudWatchObservation {
        observed_at_ms: 1_735_689_600_002,
        ..observation(
            CheckId::UnusedCustomMetrics,
            metric_evidence(50)?,
            &resource,
            2,
        )
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut metric_recovered_snapshot,
            recovered_metric,
            "cloudwatch-both"
        ),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    let recovered_recommendations = current_savings_recommendations(
        &builder,
        [recovered_metric, alarm_obs],
        "cloudwatch-both",
        [&mut metric_amount_buffer, &mut alarm_amount_buffer],
        "USD",
        BillingPeriod::Monthly,
    )?;
    let recovered_amounts: Vec<Option<&str>> = recovered_recommendations
        .iter()
        .map(|recommendation| recommendation.amount().map(|amount| amount.as_str()))
        .collect();
    assert_eq!(recovered_amounts, vec![Some("100"), Some("30")]);
    let view = builder.finish();
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &recovered_recommendations)?;
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(rows.len(), 2);
    assert!(rows.contains(&"123456789012,100,USD,monthly,known"));
    assert!(rows.contains(&"123456789012,30,USD,monthly,known"));
    Ok(())
}

#[test]
fn priced_metric_survives_unassessed_alarm_in_shared_section() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let key = alarm_key("alarm/partial-metric")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut alarm_snapshot = Vec::new();
    let mut builder = ViewBuilder::new();
    let metric = observation(CheckId::UnusedCustomMetrics, metric_evidence(40)?, &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            metric,
            "cloudwatch-mixed"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let mut unavailable_evidence = alarm_evidence(3)?;
    unavailable_evidence.rate_quote = None;
    unavailable_evidence.rate_failure = Some(CloudWatchPriceFailure::CurrencyAbsent);
    let alarm = observation(CheckId::OrphanedPaidAlarms, unavailable_evidence, &key, 1);
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut alarm_snapshot,
            alarm,
            "cloudwatch-mixed"
        ),
        Ok(CloudWatchIntakeOutcome::NotAssessed(
            NotAssessedReason::PriceUnavailable(CloudWatchPriceFailure::CurrencyAbsent)
        ))
    );
    assert_eq!(
        builder
            .section("cloudwatch-mixed")
            .map(|section| section.status()),
        Some(SectionStatus::Partial)
    );
    let mut metric_amount = String::new();
    let recommendation = current_savings_recommendation(
        &builder,
        &metric,
        "cloudwatch-mixed",
        &mut metric_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        recommendation.amount().map(|amount| amount.as_str()),
        Some("80")
    );
    let mut alarm_amount = String::new();
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &alarm,
            "cloudwatch-mixed",
            &mut alarm_amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(
            CloudWatchIntakeError::NotAssessed(NotAssessedReason::PriceUnavailable(
                CloudWatchPriceFailure::CurrencyAbsent
            ))
        ))
    ));
    Ok(())
}

#[test]
fn both_ids_projection_refuses_partial_section_fail_closed() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let key = alarm_key("alarm/partial")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut metric_amount_buffer = String::new();
    let mut alarm_amount_buffer = String::new();
    let mut builder = ViewBuilder::new();
    let alarm_obs = observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1);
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
    let metric_obs = observation(CheckId::UnusedCustomMetrics, metric_evidence(40)?, &key, 1);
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
fn alarm_one_below_threshold_is_known_zero_at_current_consumer() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let resource = alarm_key("alarm/below-threshold")?;
    let policy = CloudWatchPolicy {
        alarms_flag_threshold: 10_000_001,
        ..CloudWatchPolicy::default_policy()
    };
    let current = CloudWatchObservation {
        policy,
        ..observation(
            CheckId::OrphanedPaidAlarms,
            alarm_evidence(1)?,
            &resource,
            11,
        )
    };
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            current,
            "alarm-below"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let findings = cloudwatch_subject_findings(&log, &resource);
    assert_eq!(findings.len(), 1);
    assert_eq!(test_first(&findings)?.period(), 11);
    assert_eq!(
        test_first(&findings)?.envelope().amount_basis(),
        AmountBasis::KnownZero
    );
    let mut amount = String::new();
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &current,
            "alarm-below",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::NoPricedAmount)
    );
    Ok(())
}

#[test]
fn alarm_missing_observation_and_dependency_revoke_until_recovery() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let resource = alarm_key("alarm/signal-recovery")?;
    let mut log = FindingLog::new();
    let mut initial_snapshot = Vec::new();
    let mut missing_observation_snapshot = Vec::new();
    let mut observation_recovery_snapshot = Vec::new();
    let mut missing_dependency_snapshot = Vec::new();
    let mut dependency_recovery_snapshot = Vec::new();
    let mut builder = ViewBuilder::new();
    let valid = observation(
        CheckId::OrphanedPaidAlarms,
        alarm_evidence(3)?,
        &resource,
        1,
    );
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut initial_snapshot,
            valid,
            "alarm-signal"
        ),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    let mut amount = String::new();
    {
        let recommendation = current_savings_recommendation(
            &builder,
            &valid,
            "alarm-signal",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(recommendation.evidence_period(), 1);
        assert_eq!(
            recommendation.amount().map(|value| value.as_str()),
            Some("30")
        );
    }

    let mut missing_signal = alarm_evidence(3)?;
    missing_signal.alarm_metric_present = None;
    let missing_observation = CloudWatchObservation {
        observed_at_ms: 1_735_689_600_001,
        ..observation(CheckId::OrphanedPaidAlarms, missing_signal, &resource, 2)
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut missing_observation_snapshot,
            missing_observation,
            "alarm-signal",
        ),
        Ok(CloudWatchIntakeOutcome::NotAssessed(
            inventory_assessment::waste::wcloudwatch03::NotAssessedReason::MissingObservation
        ))
    );
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &missing_observation,
            "alarm-signal",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(
            CloudWatchIntakeError::NotAssessed(
                inventory_assessment::waste::wcloudwatch03::NotAssessedReason::MissingObservation
            )
        ))
    ));
    assert_eq!(cloudwatch_subject_findings(&log, &resource).len(), 1);
    assert_eq!(
        test_first(&cloudwatch_subject_findings(&log, &resource))?
            .envelope()
            .amount_basis(),
        AmountBasis::Absent
    );

    let observation_recovery = CloudWatchObservation {
        observed_at_ms: 1_735_689_600_002,
        ..observation(
            CheckId::OrphanedPaidAlarms,
            alarm_evidence(3)?,
            &resource,
            3,
        )
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut observation_recovery_snapshot,
            observation_recovery,
            "alarm-signal",
        ),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    {
        let recommendation = current_savings_recommendation(
            &builder,
            &observation_recovery,
            "alarm-signal",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(recommendation.evidence_period(), 3);
        assert_eq!(
            recommendation.amount().map(|value| value.as_str()),
            Some("30")
        );
    }

    let mut missing_scope = alarm_evidence(3)?;
    missing_scope.dependency_references = None;
    let missing_dependency = CloudWatchObservation {
        observed_at_ms: 1_735_689_600_003,
        ..observation(CheckId::OrphanedPaidAlarms, missing_scope, &resource, 4)
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut missing_dependency_snapshot,
            missing_dependency,
            "alarm-signal",
        ),
        Ok(CloudWatchIntakeOutcome::NotAssessed(
            inventory_assessment::waste::wcloudwatch03::NotAssessedReason::MissingDependencyScope
        ))
    );
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &missing_dependency,
            "alarm-signal",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(CloudWatchIntakeError::NotAssessed(
            inventory_assessment::waste::wcloudwatch03::NotAssessedReason::MissingDependencyScope
        )))
    ));
    assert_eq!(cloudwatch_subject_findings(&log, &resource).len(), 1);
    assert_eq!(
        test_first(&cloudwatch_subject_findings(&log, &resource))?
            .envelope()
            .amount_basis(),
        AmountBasis::Absent
    );

    let dependency_recovery = CloudWatchObservation {
        observed_at_ms: 1_735_689_600_004,
        ..observation(
            CheckId::OrphanedPaidAlarms,
            alarm_evidence(1)?,
            &resource,
            5,
        )
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut dependency_recovery_snapshot,
            dependency_recovery,
            "alarm-signal",
        ),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    let recommendation = current_savings_recommendation(
        &builder,
        &dependency_recovery,
        "alarm-signal",
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(recommendation.evidence_period(), 5);
    assert_eq!(
        recommendation.amount().map(|value| value.as_str()),
        Some("10")
    );
    Ok(())
}

struct RecoveryCase<'a> {
    snapshots: [&'a mut Vec<Finding>; 5],
    amount_buffer: &'a mut String,
    check: CheckId,
    resource: &'a ResourceKey,
    section_id: &'a str,
    priced: CloudWatchEvidence,
    recovered: CloudWatchEvidence,
}

fn assert_unavailable_then_recovered<'a>(
    log: &mut FindingLog,
    builder: &mut ViewBuilder<'a>,
    case: RecoveryCase<'a>,
) -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let [
        priced_snapshot,
        absent_snapshot,
        recovered_snapshot,
        excluded_snapshot,
        final_snapshot,
    ] = case.snapshots;
    let amount_buffer = case.amount_buffer;
    let check = case.check;
    let key = case.resource;
    let id = case.section_id;
    let first = case.priced;
    let recovered = case.recovered;
    let priced = self::observation(check, first, key, 1);
    assert_eq!(
        turn(log, builder, priced_snapshot, priced, id),
        Ok(CloudWatchIntakeOutcome::Published)
    );
    {
        let current = current_savings_recommendation(
            builder,
            &priced,
            id,
            amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(
            current.amount().map(|value| value.as_str()),
            Some(match check {
                CheckId::UnusedCustomMetrics => "80",
                CheckId::OrphanedPaidAlarms => "30",
            })
        );
    }
    let mut missing = match check {
        CheckId::UnusedCustomMetrics => metric_evidence(40)?,
        CheckId::OrphanedPaidAlarms => alarm_evidence(3)?,
    };
    missing.rate_quote = None;
    missing.rate_failure = Some(CloudWatchPriceFailure::CurrencyAbsent);
    let absent = self::observation(check, missing, key, 2);
    assert_eq!(
        turn(log, builder, absent_snapshot, absent, id),
        Ok(CloudWatchIntakeOutcome::NotAssessed(
            NotAssessedReason::PriceUnavailable(CloudWatchPriceFailure::CurrencyAbsent,)
        ))
    );
    assert_eq!(
        builder.section(id).map(|section| section.findings().len()),
        Some(1)
    );
    assert!(matches!(
        current_savings_recommendation(
            builder,
            &absent,
            id,
            amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(
            CloudWatchIntakeError::NotAssessed(NotAssessedReason::PriceUnavailable(
                CloudWatchPriceFailure::CurrencyAbsent,
            ))
        ))
    ));
    assert_eq!(cloudwatch_subject_findings(log, key).len(), 1);
    assert_eq!(
        test_first(&cloudwatch_subject_findings(log, key))?
            .envelope()
            .amount_basis(),
        AmountBasis::Absent
    );
    let recovered = self::observation(check, recovered, key, 3);
    assert_eq!(
        turn(log, builder, recovered_snapshot, recovered, id),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    {
        let current = current_savings_recommendation(
            builder,
            &recovered,
            id,
            amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(
            current.amount().map(|value| value.as_str()),
            Some(match check {
                CheckId::UnusedCustomMetrics => "100",
                CheckId::OrphanedPaidAlarms => "10",
            })
        );
    }
    assert_eq!(cloudwatch_subject_findings(log, key).len(), 1);

    let mut excluded_evidence = match check {
        CheckId::UnusedCustomMetrics => metric_evidence(50)?,
        CheckId::OrphanedPaidAlarms => alarm_evidence(1)?,
    };
    excluded_evidence.protection = Some(true);
    let excluded = self::observation(check, excluded_evidence, key, 4);
    assert_eq!(
        turn(log, builder, excluded_snapshot, excluded, id),
        Ok(CloudWatchIntakeOutcome::NoMatch)
    );
    let current_findings = cloudwatch_subject_findings(log, key);
    assert_eq!(current_findings.len(), 1);
    assert_eq!(
        test_first(&current_findings)?.envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(
        test_first(&current_findings)?.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    assert!(matches!(
        current_savings_recommendation(
            builder,
            &excluded,
            id,
            amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(CloudWatchProjectionError::Intake(
            CloudWatchIntakeError::NoMatch
        ))
    ));
    let recovered_evidence = match check {
        CheckId::UnusedCustomMetrics => metric_evidence(50)?,
        CheckId::OrphanedPaidAlarms => alarm_evidence(1)?,
    };
    let recovered = self::observation(check, recovered_evidence, key, 5);
    assert_eq!(
        turn(log, builder, final_snapshot, recovered, id),
        Ok(CloudWatchIntakeOutcome::Replaced)
    );
    {
        let current = current_savings_recommendation(
            builder,
            &recovered,
            id,
            amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(
            current.amount().map(|value| value.as_str()),
            Some(match check {
                CheckId::UnusedCustomMetrics => "100",
                CheckId::OrphanedPaidAlarms => "10",
            })
        );
    }
    assert_eq!(cloudwatch_subject_findings(log, key).len(), 1);
    Ok(())
}

#[test]
fn missing_rate_revokes_both_rule_ids_until_current_quotes_recover() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let mut log = FindingLog::new();
    let mut metric_priced_snapshot = Vec::new();
    let mut metric_absent_snapshot = Vec::new();
    let mut metric_recovered_snapshot = Vec::new();
    let mut metric_excluded_snapshot = Vec::new();
    let mut metric_final_snapshot = Vec::new();
    let mut alarm_priced_snapshot = Vec::new();
    let mut alarm_absent_snapshot = Vec::new();
    let mut alarm_recovered_snapshot = Vec::new();
    let mut alarm_excluded_snapshot = Vec::new();
    let mut alarm_final_snapshot = Vec::new();
    let mut metric_helper_amount = String::new();
    let mut alarm_helper_amount = String::new();
    let mut metric_amount = String::new();
    let mut alarm_amount = String::new();
    let mut builder = ViewBuilder::new();
    let metric_resource = metric_key("metric-recovery")?;
    let alarm_resource = alarm_key("alarm-recovery")?;
    assert_unavailable_then_recovered(
        &mut log,
        &mut builder,
        RecoveryCase {
            snapshots: [
                &mut metric_priced_snapshot,
                &mut metric_absent_snapshot,
                &mut metric_recovered_snapshot,
                &mut metric_excluded_snapshot,
                &mut metric_final_snapshot,
            ],
            amount_buffer: &mut metric_helper_amount,
            check: CheckId::UnusedCustomMetrics,
            resource: &metric_resource,
            section_id: "metric-recovery",
            priced: metric_evidence(40)?,
            recovered: metric_evidence(50)?,
        },
    )?;
    assert_unavailable_then_recovered(
        &mut log,
        &mut builder,
        RecoveryCase {
            snapshots: [
                &mut alarm_priced_snapshot,
                &mut alarm_absent_snapshot,
                &mut alarm_recovered_snapshot,
                &mut alarm_excluded_snapshot,
                &mut alarm_final_snapshot,
            ],
            amount_buffer: &mut alarm_helper_amount,
            check: CheckId::OrphanedPaidAlarms,
            resource: &alarm_resource,
            section_id: "alarm-recovery",
            priced: alarm_evidence(3)?,
            recovered: alarm_evidence(1)?,
        },
    )?;
    assert_eq!(log.entries().len(), 10);
    assert!(log.entries().iter().all(|finding| {
        finding.envelope().amount_basis() != (AmountBasis::Gross { usd_micros: 0 })
    }));
    let metric_recovered = observation(
        CheckId::UnusedCustomMetrics,
        metric_evidence(50)?,
        &metric_resource,
        5,
    );
    let alarm_recovered = observation(
        CheckId::OrphanedPaidAlarms,
        alarm_evidence(1)?,
        &alarm_resource,
        5,
    );
    let metric_recommendation = current_savings_recommendation(
        &builder,
        &metric_recovered,
        "metric-recovery",
        &mut metric_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        metric_recommendation.amount().map(|amount| amount.as_str()),
        Some("100")
    );
    let alarm_recommendation = current_savings_recommendation(
        &builder,
        &alarm_recovered,
        "alarm-recovery",
        &mut alarm_amount,
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        alarm_recommendation.amount().map(|amount| amount.as_str()),
        Some("10")
    );
    assert_eq!(cloudwatch_subject_findings(&log, &metric_resource).len(), 1);
    assert_eq!(cloudwatch_subject_findings(&log, &alarm_resource).len(), 1);
    let view = builder.finish();
    let safe = safe_report(&view)?;
    let csv = encode_savings_csv(&view, &safe, &[metric_recommendation, alarm_recommendation])?;
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(rows.len(), 2, "one current claim per rule ID");
    assert!(rows.contains(&"123456789012,100,USD,monthly,known"));
    assert!(rows.contains(&"123456789012,10,USD,monthly,known"));
    assert_eq!(view.sections().len(), 2);
    assert_eq!(view.historical_sections().len(), 8);
    Ok(())
}

#[test]
fn unpriced_observation_is_recorded_without_a_savings_amount() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let key = alarm_key("alarm/unpriced")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut builder = ViewBuilder::new();
    let unpriced = CloudWatchObservation {
        evidence: {
            let mut evidence = alarm_evidence(3)?;
            evidence.rate_quote = None;
            evidence
        },
        ..observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1)
    };
    assert_eq!(
        turn(&mut log, &mut builder, &mut snapshot, unpriced, "unpriced"),
        Ok(CloudWatchIntakeOutcome::NotAssessed(
            inventory_assessment::waste::wcloudwatch03::NotAssessedReason::MissingRate
        ))
    );
    assert_eq!(builder.section("unpriced"), None);
    assert_eq!(log.entries().len(), 1);
    assert_eq!(
        test_first(log.entries())?.envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(
        test_first(log.entries())?.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    let view = builder.finish();
    assert_eq!(view.sections().len(), 0);
    assert_eq!(view.historical_sections().len(), 0);
    Ok(())
}

#[test]
fn same_alarm_id_in_two_regions_stays_independent() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{
        fallible_assert as assert, fallible_assert_eq as assert_eq, fallible_assert_ne as assert_ne,
    };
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
    let west_rate = catalog_quote_for_region(
        CheckId::OrphanedPaidAlarms,
        Some(AlarmKind::StandardResolution),
        "us-west-2",
    )?;
    assert_ne!(cloudwatch_subject_key(&east), cloudwatch_subject_key(&west));

    let mut east_observation =
        observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &east, 7);
    let mut west_observation =
        observation(CheckId::OrphanedPaidAlarms, alarm_evidence(4)?, &west, 7);
    west_observation.evidence.rate_quote = Some(west_rate);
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
    let west_bindings: Vec<_> = west_refs
        .iter()
        .map(|finding| FindingResourceBinding::new_scoped(finding, &west))
        .collect();
    let mut east_amount = String::new();
    let mut west_amount = String::new();
    let mut builder = ViewBuilder::new();
    publish_cloudwatch_section(
        &east_snapshot,
        &mut builder,
        east_observation,
        "cloudwatch-east",
    )?;
    builder.add_section_with_finding_resources(
        SectionInput {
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
        },
        &west_bindings,
    )?;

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
    let east_finding = east_refs.first().copied();
    assert!(east_finding.is_some(), "east finding is present");
    let Some(east_finding) = east_finding else {
        return Ok(());
    };
    let wrong_region_bindings = [FindingResourceBinding::new_scoped(east_finding, &west)];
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
    let first = findings.next();
    assert!(first.is_some(), "east finding is present");
    let Some(first) = first else {
        return Ok(());
    };
    let second = findings.next();
    assert!(second.is_some(), "west finding is present");
    let Some(second) = second else {
        return Ok(());
    };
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
    use fallible_assertions::fallible_assert_eq as assert_eq;
    let key = alarm_key("alarm/protected")?;
    let mut log = FindingLog::new();
    let mut snapshot = Vec::new();
    let mut builder = ViewBuilder::new();
    let protected = CloudWatchObservation {
        evidence: {
            let mut evidence = alarm_evidence(3)?;
            evidence.protection = Some(true);
            evidence
        },
        ..observation(CheckId::OrphanedPaidAlarms, alarm_evidence(3)?, &key, 1)
    };
    assert_eq!(
        turn(
            &mut log,
            &mut builder,
            &mut snapshot,
            protected,
            "protected"
        ),
        Ok(CloudWatchIntakeOutcome::NoMatch)
    );
    assert_eq!(log.entries().len(), 1);
    assert_eq!(
        test_first(log.entries())?.envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(
        test_first(log.entries())?.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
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
        let binding = if finding.subject_key() == scoped_resource_subject_key(resource).as_slice() {
            FindingResourceBinding::new_scoped(finding, resource)
        } else {
            FindingResourceBinding::new(finding, resource)
        };
        builder.add_section_with_finding_resources(input, &[binding])
    } else {
        builder.add_section(input)
    }
}

#[test]
fn valid_legacy_id_binding_stays_supported() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let legacy_id = "alarm/legacy-id";
    let legacy = alarm_key(legacy_id)?;
    let finding = subject_finding(legacy_id.as_bytes())?;
    let mut builder = ViewBuilder::new();
    add_subject_finding(&mut builder, &finding, &legacy, true)?;
    let view = builder.finish();
    let view_finding = view.findings().next();
    assert!(view_finding.is_some(), "legacy finding is present");
    assert_eq!(
        view_finding.map(|finding| finding.resource()),
        Some(&legacy)
    );
    Ok(())
}

#[test]
fn scoped_subject_key_publishes_with_scoped_binding() -> Result<(), Box<dyn Error>> {
    use fallible_assertions::{fallible_assert as assert, fallible_assert_eq as assert_eq};
    let resource = alarm_key("alarm/canonical")?;
    let scoped = scoped_resource_subject_key(&resource);
    assert_eq!(cloudwatch_subject_key(&resource), scoped);

    let finding = subject_finding(scoped.as_slice())?;
    let mut unbound_builder = ViewBuilder::new();
    assert!(matches!(
        add_subject_finding(&mut unbound_builder, &finding, &resource, false),
        Err(ViewError::FindingWithoutEvidence)
    ));
    assert!(unbound_builder.section("subject-linker").is_none());

    let mut builder = ViewBuilder::new();
    add_subject_finding(&mut builder, &finding, &resource, true)?;
    let view = builder.finish();
    let findings = [&finding];
    let source = b"subject-source";
    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&resource, source.as_slice())];
    let raw_binding = [FindingResourceBinding::new(&finding, &resource)];
    let mut raw_builder = ViewBuilder::new();
    let raw_input = SectionInput {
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
    assert!(matches!(
        raw_builder.add_section_with_finding_resources(raw_input, &raw_binding),
        Err(ViewError::FindingWithoutEvidence)
    ));
    let view_finding = view.findings().next();
    assert!(view_finding.is_some(), "canonical finding is present");
    assert_eq!(
        view_finding.map(|finding| finding.resource()),
        Some(&resource)
    );
    Ok(())
}
