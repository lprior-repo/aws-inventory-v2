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
    AmountBasis, EvidenceReference, Finding, ResourceScope,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p02::ingest_offer_file;
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::report::csv::savings::{
    SAVINGS_CSV_HEADER, SavingsInputError, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wcloudwatch04::{
    CLOUDWATCH_RULES, CheckId, Classification, CloudWatchAssessment, CloudWatchAssessmentInput,
    CloudWatchPolicy, CloudWatchResourceEvidence, NotAssessedReason, ResourceKind,
    SavingsProjectionError, StreamRates, assess_cloudwatch_resource, savings_recommendation,
    savings_recommendations,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const SCOPE: &[u8] = b"aws/123456789012";
const STREAM_OFFER: &str = r#"{"formatVersion":"v1.0","publicationDate":"2025-01-01T00:00:00Z","products":{"CW-STREAM-SKU":{"sku":"CW-STREAM-SKU","productFamily":"Metrics","attributes":{"regionCode":"us-east-1","servicecode":"AmazonCloudWatch"}}},"terms":{"OnDemand":{"CW-STREAM-SKU":{"CW-STREAM-SKU.T1":{"sku":"CW-STREAM-SKU","offerTermCode":"T1","effectiveDate":"2024-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"CW-STREAM-SKU.T1.Update":{"rateCode":"CW-STREAM-SKU.T1.Update","description":"metric update","unit":"MetricUpdate","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.003"}}}}}}}}"#;
macro_rules! ensure_eq {
    ($left:expr, $right:expr) => {
        if &($left) != &($right) {
            return Err(std::io::Error::other(concat!(
                "assertion failed: ", stringify!($left), " == ", stringify!($right)
            )).into());
        }
    };
    ($left:expr, $right:expr,) => {
        if &($left) != &($right) {
            return Err(std::io::Error::other(concat!(
                "assertion failed: ", stringify!($left), " == ", stringify!($right)
            )).into());
        }
    };
    ($left:expr, $right:expr, $($arg:tt)+) => {
        if &($left) != &($right) {
            return Err(std::io::Error::other(format!($($arg)+)).into());
        }
    };
}
macro_rules! ensure_ne {
    ($left:expr, $right:expr) => {
        if &($left) == &($right) {
            return Err(std::io::Error::other(concat!(
                "assertion failed: ", stringify!($left), " != ", stringify!($right)
            )).into());
        }
    };
    ($left:expr, $right:expr,) => {
        if &($left) == &($right) {
            return Err(std::io::Error::other(concat!(
                "assertion failed: ", stringify!($left), " != ", stringify!($right)
            )).into());
        }
    };
    ($left:expr, $right:expr, $($arg:tt)+) => {
        if &($left) == &($right) {
            return Err(std::io::Error::other(format!($($arg)+)).into());
        }
    };
}
macro_rules! ensure {
    ($condition:expr) => {
        if !$condition {
            return Err(std::io::Error::other(concat!(
                "assertion failed: ", stringify!($condition)
            )).into());
        }
    };
    ($condition:expr,) => {
        if !$condition {
            return Err(std::io::Error::other(concat!(
                "assertion failed: ", stringify!($condition)
            )).into());
        }
    };
    ($condition:expr, $($arg:tt)+) => {
        if !$condition {
            return Err(std::io::Error::other(format!($($arg)+)).into());
        }
    };
}

fn dashboard_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::CloudWatch::Dashboard")?,
        id: ResourceId::parse("dashboard-prod")?,
    })
}

#[test]
fn duplicate_evidence_distinguishes_full_resource_subjects() -> Result<(), Box<dyn Error>> {
    let first_key = stream_key()?;
    let first = assess(input(
        CheckId::UnusedMetricStream,
        &first_key,
        stream_evidence(),
        b"cw://stream-first-region",
    ))?;
    let mut second_key = first_key.clone();
    second_key.region = Region::parse("eu-west-1")?;
    let mut second_input = input(
        CheckId::UnusedMetricStream,
        &second_key,
        stream_evidence(),
        b"cw://stream-second-region",
    );
    second_input.evidence_reference = EvidenceReference::from_bytes([18; 32]);
    let second = assess(second_input)?;
    ensure_ne!(first.finding().stable_id(), second.finding().stable_id());
    ensure_ne!(first.resource(), second.resource());
    ensure_eq!(
        publish(&[&first, &second])?,
        expected_rows(Some("3000"), "known", 2)
    );
    Ok(())
}

#[test]
fn recommendation_rejects_rebound_or_unproven_priced_claims() -> Result<(), Box<dyn Error>> {
    let key = stream_key()?;
    let mut missing_quantity = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stream-unproven",
    );
    missing_quantity.evidence.monthly_metric_records = None;
    let resolved_missing_quantity = assess(missing_quantity)?;
    ensure_eq!(resolved_missing_quantity.resource(), &key);
    let view = view_for(&[&resolved_missing_quantity])?;
    let section = view
        .section("wcloudwatch04")
        .ok_or_else(|| std::io::Error::other("CloudWatch section is missing"))?;
    ensure_eq!(section.status(), SectionStatus::Partial);
    ensure_eq!(
        section.eligible_resources(),
        ResourceDenominator::Known {
            eligible: 1,
            observed: 1
        }
    );
    ensure_eq!(
        publish(&[&resolved_missing_quantity])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    ensure_eq!(
        publish(&[&resolved_missing_quantity, &resolved_missing_quantity])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    let candidate = resolved_missing_quantity.candidate(&view)?;
    let recommendations = savings_recommendations(&[candidate])?;
    ensure_eq!(recommendations.len(), 1);
    ensure_eq!(
        encode_savings_csv(&view, &safe_report(&view)?, &recommendations)?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    let recommendation = savings_recommendation(
        candidate.check,
        candidate.finding,
        candidate.classification,
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure_eq!(
        encode_savings_csv(&view, &safe_report(&view)?, &[recommendation])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    ensure!(
        savings_recommendation(
            candidate.check,
            candidate.finding,
            Classification::Priced {
                monthly_savings: 3_000_000_000,
            },
            Some("3000"),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );

    let mut missing_scope = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stream-wrong-scope",
    );
    missing_scope.dependency_scope = Some(b"aws/210987654321");
    let resolved_missing_scope = assess(missing_scope)?;
    ensure_eq!(
        resolved_missing_scope.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    ensure_eq!(resolved_missing_scope.amount(), None);
    let resolved_view = view_for(&[&resolved_missing_scope])?;
    let next_section = resolved_view
        .section("wcloudwatch04")
        .ok_or_else(|| std::io::Error::other("CloudWatch section is missing"))?;
    ensure_eq!(
        next_section.eligible_resources(),
        ResourceDenominator::Unknown
    );
    ensure_eq!(
        next_section.default_resources(),
        ResourceDenominator::Unknown
    );
    ensure_eq!(next_section.status(), SectionStatus::Partial);
    ensure_eq!(
        publish(&[&resolved_missing_scope])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    let resolved_candidate = resolved_missing_scope.candidate(&resolved_view)?;
    let resolved_recommendations = savings_recommendations(&[resolved_candidate])?;
    ensure_eq!(resolved_recommendations.len(), 1);
    ensure_eq!(
        encode_savings_csv(
            &resolved_view,
            &safe_report(&resolved_view)?,
            &resolved_recommendations
        )?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    ensure!(
        savings_recommendation(
            resolved_candidate.check,
            resolved_candidate.finding,
            Classification::Priced {
                monthly_savings: 3_000_000_000,
            },
            Some("3000"),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );

    let dashboard_key = dashboard_key()?;
    let wrong_kind = assess(input(
        CheckId::UnusedMetricStream,
        &dashboard_key,
        dashboard_evidence(),
        b"cw://stream-wrong-kind",
    ))?;
    let candidate_view = view_for(&[&wrong_kind])?;
    let matched_candidate = wrong_kind.candidate(&candidate_view)?;
    ensure!(
        savings_recommendation(
            matched_candidate.check,
            matched_candidate.finding,
            Classification::Priced {
                monthly_savings: 3_000_000_000,
            },
            Some("3000"),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    Ok(())
}

fn stream_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::CloudWatch::MetricStream")?,
        id: ResourceId::parse("stream-0abc1234")?,
    })
}

fn dashboard_evidence() -> CloudWatchResourceEvidence {
    CloudWatchResourceEvidence {
        resource_kind: ResourceKind::Dashboard,
        last_update_days_ago: Some(91),
        last_delivery_days_ago: Some(0),
        monthly_metric_records: Some(0),
        cleanup_protected_or_retained: Some(false),
    }
}

fn stream_evidence() -> CloudWatchResourceEvidence {
    CloudWatchResourceEvidence {
        resource_kind: ResourceKind::MetricStream,
        last_update_days_ago: Some(0),
        last_delivery_days_ago: Some(8),
        monthly_metric_records: Some(1_000_000),
        cleanup_protected_or_retained: Some(false),
    }
}

fn stream_rate_with_offer(resource: &ResourceKey, observed_at_ms: u64, offer: &str) -> StreamRates {
    let region = resource.region.as_str();
    let inner_offer = offer.replace("us-east-1", region);
    let index = ingest_offer_file(
        Partition::Aws,
        resource.region.clone(),
        inner_offer.as_bytes(),
    );
    assert!(
        index.is_ok(),
        "well-formed synthetic CloudWatch offer fixture"
    );
    let Ok(resolved_index) = index else {
        return StreamRates::unresolved();
    };
    StreamRates::resolve(
        &resolved_index,
        resource,
        "CW-STREAM-SKU",
        "CW-STREAM-SKU.T1.Update",
        &[("regionCode", region), ("servicecode", "AmazonCloudWatch")],
        observed_at_ms,
    )
}

fn stream_rates(resource: &ResourceKey, observed_at_ms: u64) -> StreamRates {
    stream_rate_with_offer(resource, observed_at_ms, STREAM_OFFER)
}

fn input<'a>(
    check: CheckId,
    resource: &'a ResourceKey,
    evidence: CloudWatchResourceEvidence,
    source: &'a [u8],
) -> CloudWatchAssessmentInput<'a> {
    CloudWatchAssessmentInput {
        check,
        resource,
        evidence,
        policy: CloudWatchPolicy::default_policy(),
        rates: stream_rates(resource, OBSERVED_AT_MS),
        evidence_source: source,
        evidence_reference: EvidenceReference::from_bytes([17; 32]),
        dependency_scope: Some(SCOPE),
        observed_at_ms: OBSERVED_AT_MS,
        observation_period: 17,
    }
}

fn assess(input: CloudWatchAssessmentInput<'_>) -> Result<CloudWatchAssessment, Box<dyn Error>> {
    Ok(assess_cloudwatch_resource(input)?)
}

fn view_for<'a>(
    assessments: &[&'a CloudWatchAssessment],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    if assessments.is_empty() {
        return Err("at least one assessment is required".into());
    }
    let findings: Vec<&'a Finding> = assessments
        .iter()
        .map(|assessment| (*assessment).finding())
        .collect();
    let bindings: Vec<FindingResourceBinding<'a>> = assessments
        .iter()
        .map(|assessment| {
            FindingResourceBinding::new((*assessment).finding(), (*assessment).resource())
        })
        .collect();
    let mut coverage = Vec::new();
    for assessment in assessments {
        if coverage
            .iter()
            .any(|existing: &ResourceCoverageEvidence<'a>| {
                existing.resource() == (*assessment).resource()
            })
        {
            continue;
        }
        let context = assessment.finding().selected_context();
        let scope_known = context.scope() != ResourceScope::Unknown;
        let observed = scope_known
            && !matches!(
                assessment.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
        coverage.push(ResourceCoverageEvidence::new(
            (*assessment).resource(),
            context.eligibility(),
            observed,
            (*assessment).finding().evidence_source(),
        ));
    }
    let source_links: Vec<(&'a ResourceKey, &'a [u8])> = assessments
        .iter()
        .map(|assessment| {
            (
                (*assessment).resource(),
                (*assessment).finding().evidence_source(),
            )
        })
        .collect();
    let mut eligible = 0u32;
    let mut observed_eligible = 0u32;
    let mut defaults = 0u32;
    let mut observed_defaults = 0u32;
    let mut unknown = 0u32;
    for resource in &coverage {
        match resource.eligibility() {
            inventory_assessment::evidence::fact::Eligibility::Eligible => {
                eligible = eligible
                    .checked_add(1)
                    .ok_or_else(|| std::io::Error::other("eligible resource count overflow"))?;
                observed_eligible = observed_eligible
                    .checked_add(u32::from(resource.observed()))
                    .ok_or_else(|| {
                        std::io::Error::other("observed eligible resource count overflow")
                    })?;
            }
            inventory_assessment::evidence::fact::Eligibility::DefaultResource => {
                defaults = defaults
                    .checked_add(1)
                    .ok_or_else(|| std::io::Error::other("default resource count overflow"))?;
                observed_defaults = observed_defaults
                    .checked_add(u32::from(resource.observed()))
                    .ok_or_else(|| {
                        std::io::Error::other("observed default resource count overflow")
                    })?;
            }
            inventory_assessment::evidence::fact::Eligibility::Unknown => {
                unknown = unknown
                    .checked_add(1)
                    .ok_or_else(|| std::io::Error::other("unknown resource count overflow"))?;
            }
        }
    }
    let (denominator, default_denominator) = if unknown == 0 {
        (
            ResourceDenominator::Known {
                eligible,
                observed: observed_eligible,
            },
            ResourceDenominator::Known {
                eligible: defaults,
                observed: observed_defaults,
            },
        )
    } else {
        (ResourceDenominator::Unknown, ResourceDenominator::Unknown)
    };
    let complete = assessments.iter().all(|assessment| {
        let context = assessment.finding().selected_context();
        context.scope() != ResourceScope::Unknown
            && matches!(
                assessment.classification(),
                Classification::Priced { .. }
                    | Classification::BelowThreshold { .. }
                    | Classification::NotEligible
            )
    });
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wcloudwatch04",
            status: if complete {
                SectionStatus::Complete
            } else {
                SectionStatus::Partial
            },
            findings: &findings,
            eligible_resources: denominator,
            default_resources: default_denominator,
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn safe_report<'data>(
    view: &AssessmentView<'data>,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn publish(assessments: &[&CloudWatchAssessment]) -> Result<String, Box<dyn Error>> {
    let view = view_for(assessments)?;
    let candidates: Vec<_> = assessments
        .iter()
        .map(|assessment| (*assessment).candidate(&view))
        .collect::<Result<_, _>>()?;
    let recommendations = savings_recommendations(&candidates)?;
    let safe = safe_report(&view)?;
    Ok(encode_savings_csv(&view, &safe, &recommendations)?)
}

fn expected_rows(amount: Option<&str>, coverage: &str, count: usize) -> String {
    let mut csv = SAVINGS_CSV_HEADER.to_string();
    for _ in 0..count {
        csv.push_str(&format!(
            "123456789012,{},USD,monthly,{coverage}\r\n",
            amount.unwrap_or("")
        ));
    }
    csv
}

fn expected_row(amount: Option<&str>, coverage: &str) -> String {
    expected_rows(amount, coverage, 1)
}

#[test]
fn cloudwatch_rule_table_pins_sources_policy_units_and_remediation() {
    assert_eq!(CLOUDWATCH_RULES.len(), 2);
    let [dashboard, stream] = CLOUDWATCH_RULES;
    assert_eq!(dashboard.id, "wcloudwatch04.dormant_dashboard");
    assert_eq!(dashboard.resource_kind, ResourceKind::Dashboard);
    assert_eq!(dashboard.source, "cloudwatch:ListDashboards.LastModified");
    assert_eq!(dashboard.signal, "last dashboard update");
    assert_eq!(dashboard.unit, "whole days");
    assert_eq!(dashboard.lookback_days, 90);
    assert_eq!(dashboard.monthly_threshold_usd_micros, None);
    assert!(dashboard.exclusions.contains("protected or retained"));
    assert!(dashboard.remediation.contains("no billing claim"));
    assert_eq!(stream.id, "wcloudwatch04.unused_metric_stream");
    assert_eq!(stream.resource_kind, ResourceKind::MetricStream);
    assert!(stream.source.contains("date-"));
    assert!(stream.source.contains("USD-bound AWS offer evidence"));
    assert_eq!(
        stream.signal,
        "last delivery and monthly metric update quantity"
    );
    assert!(stream.unit.contains("updates/month"));
    assert!(stream.unit.contains("USD micros per 1,000 updates"));
    assert_eq!(stream.lookback_days, 7);
    assert_eq!(stream.monthly_threshold_usd_micros, Some(100_000_000));
    assert!(stream.exclusions.contains("protected or retained"));
    assert!(stream.remediation.contains("dependency validation"));
}

#[test]
fn dormant_dashboard_flags_hygiene_only_and_stream_flags_priced() -> Result<(), Box<dyn Error>> {
    let dashboard_key = dashboard_key()?;
    let stream_key = stream_key()?;
    let cases = [
        (
            CheckId::DormantDashboard,
            &dashboard_key,
            dashboard_evidence(),
            b"cw://dashboard-prod".as_slice(),
            Classification::UnpricedHygiene,
            None,
            expected_row(None, UNKNOWN_SAVINGS_COVERAGE),
        ),
        (
            CheckId::UnusedMetricStream,
            &stream_key,
            stream_evidence(),
            b"cw://stream-success".as_slice(),
            Classification::Priced {
                monthly_savings: 3_000_000_000,
            },
            Some("3000"),
            expected_row(Some("3000"), "known"),
        ),
    ];
    for (check, key, evidence, source, expected, amount, csv) in cases {
        let assessment = assess(input(check, key, evidence, source))?;
        ensure_eq!(assessment.classification(), expected);
        ensure_eq!(assessment.amount(), amount);
        ensure_eq!(assessment.finding().rule_id(), check.as_str().as_bytes());
        ensure_eq!(assessment.finding().evidence_source(), source);
        if check == CheckId::DormantDashboard {
            ensure_eq!(
                assessment.finding().envelope().amount_basis(),
                AmountBasis::Absent
            );
        }
        ensure_eq!(publish(&[&assessment])?, csv);

        let other = match check {
            CheckId::DormantDashboard => CheckId::UnusedMetricStream,
            CheckId::UnusedMetricStream => CheckId::DormantDashboard,
        };
        let isolated = assess(input(other, key, evidence, source))?;
        ensure_eq!(isolated.classification(), Classification::NotEligible);
        ensure_eq!(isolated.amount(), None);
        ensure_eq!(publish(&[&isolated])?, SAVINGS_CSV_HEADER);
    }
    Ok(())
}

#[test]
fn dashboard_lookback_boundary_is_checked_through_public_consumer() -> Result<(), Box<dyn Error>> {
    let key = dashboard_key()?;
    let mut at_boundary = input(
        CheckId::DormantDashboard,
        &key,
        dashboard_evidence(),
        b"cw://dashboard-boundary-active",
    );
    at_boundary.evidence.last_update_days_ago = Some(90);
    let active = assess(at_boundary)?;
    ensure_eq!(active.classification(), Classification::NotEligible);
    ensure_eq!(active.amount(), None);
    ensure_eq!(
        active.finding().rule_id(),
        CheckId::DormantDashboard.as_str().as_bytes()
    );
    ensure_eq!(
        active.finding().evidence_source(),
        b"cw://dashboard-boundary-active"
    );
    ensure_eq!(publish(&[&active])?, SAVINGS_CSV_HEADER);

    let mut beyond_boundary = input(
        CheckId::DormantDashboard,
        &key,
        dashboard_evidence(),
        b"cw://dashboard-boundary-dormant",
    );
    beyond_boundary.evidence.last_update_days_ago = Some(91);
    let dormant = assess(beyond_boundary)?;
    ensure_eq!(dormant.classification(), Classification::UnpricedHygiene);
    ensure_eq!(dormant.amount(), None);
    ensure_eq!(
        dormant.finding().rule_id(),
        CheckId::DormantDashboard.as_str().as_bytes()
    );
    ensure_eq!(
        dormant.finding().evidence_source(),
        b"cw://dashboard-boundary-dormant"
    );
    ensure_eq!(
        dormant.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    ensure_eq!(
        publish(&[&dormant])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    Ok(())
}

#[test]
fn stream_offer_resolver_rejects_currency_unit_date_and_scope_mismatches()
-> Result<(), Box<dyn Error>> {
    let key = stream_key()?;
    let valid_index =
        ingest_offer_file(Partition::Aws, key.region.clone(), STREAM_OFFER.as_bytes())?;
    let valid_rate = StreamRates::resolve(
        &valid_index,
        &key,
        "CW-STREAM-SKU",
        "CW-STREAM-SKU.T1.Update",
        &[
            ("regionCode", key.region.as_str()),
            ("servicecode", "AmazonCloudWatch"),
        ],
        OBSERVED_AT_MS,
    );
    let mut arbitrary = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://resolved-price-control",
    );
    arbitrary.rates = valid_rate;
    ensure_eq!(
        assess(arbitrary)?.classification(),
        Classification::Priced {
            monthly_savings: 3_000_000_000
        }
    );
    let observation_at_noon = OBSERVED_AT_MS + 12 * 60 * 60 * 1000;
    let future_publication = STREAM_OFFER.replace("2025-01-01T00:00:00Z", "2025-01-01T23:59:00Z");
    ensure_eq!(
        stream_rate_with_offer(&key, observation_at_noon, &future_publication),
        StreamRates::unresolved()
    );
    let future_publication_index = ingest_offer_file(
        Partition::Aws,
        key.region.clone(),
        future_publication.as_bytes(),
    )?;
    ensure_eq!(
        StreamRates::resolve(
            &future_publication_index,
            &key,
            "CW-STREAM-SKU",
            "CW-STREAM-SKU.T1.Update",
            &[
                ("regionCode", key.region.as_str()),
                ("servicecode", "AmazonCloudWatch"),
            ],
            observation_at_noon,
        ),
        StreamRates::unresolved()
    );
    let same_instant_publication =
        STREAM_OFFER.replace("2025-01-01T00:00:00Z", "2025-01-01T12:00:00Z");
    ensure_ne!(
        stream_rate_with_offer(&key, observation_at_noon, &same_instant_publication),
        StreamRates::unresolved()
    );
    let wrong_currency = STREAM_OFFER.replace("\"USD\":\"0.003\"", "\"EUR\":\"0.003\"");
    ensure_eq!(
        stream_rate_with_offer(&key, OBSERVED_AT_MS, &wrong_currency),
        StreamRates::unresolved()
    );
    let mut future_publication_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://future-publication-stream-rate",
    );
    future_publication_input.observed_at_ms = observation_at_noon;
    future_publication_input.rates =
        stream_rate_with_offer(&key, observation_at_noon, &future_publication);
    assert_rejected_after_valid(
        future_publication_input,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
        &expected_row(None, UNKNOWN_SAVINGS_COVERAGE),
    )?;
    let mut wrong_currency_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://wrong-currency-stream-rate",
    );
    wrong_currency_input.rates = stream_rate_with_offer(&key, OBSERVED_AT_MS, &wrong_currency);
    let wrong_currency_assessment = assess(wrong_currency_input)?;
    ensure_eq!(
        wrong_currency_assessment.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(wrong_currency_assessment.amount(), None);
    ensure_eq!(wrong_currency_assessment.resource(), &key);
    ensure_eq!(
        publish(&[&wrong_currency_assessment])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    let wrong_unit = STREAM_OFFER.replace("MetricUpdate", "Requests");
    ensure_eq!(
        stream_rate_with_offer(&key, OBSERVED_AT_MS, &wrong_unit),
        StreamRates::unresolved()
    );
    let stale = STREAM_OFFER.replace("2025-01-01T00:00:00Z", "2024-12-31T00:00:00Z");
    ensure_eq!(
        stream_rate_with_offer(&key, OBSERVED_AT_MS, &stale),
        StreamRates::unresolved()
    );
    let future_effective = STREAM_OFFER.replace("2024-01-01T00:00:00Z", "2025-01-02T00:00:00Z");
    ensure_eq!(
        stream_rate_with_offer(&key, OBSERVED_AT_MS, &future_effective),
        StreamRates::unresolved()
    );
    let wrong_caller_rate = StreamRates::resolve(
        &valid_index,
        &key,
        "CALLER-SUPPLIED-PRICE",
        "CW-STREAM-SKU.T1.Update",
        &[
            ("regionCode", key.region.as_str()),
            ("servicecode", "AmazonCloudWatch"),
        ],
        OBSERVED_AT_MS,
    );
    ensure_eq!(wrong_caller_rate, StreamRates::unresolved());
    let mut unbound_sku_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://unbound-arbitrary-sku",
    );
    unbound_sku_input.rates = wrong_caller_rate;
    let unbound_sku_assessment = assess(unbound_sku_input)?;
    ensure_eq!(
        unbound_sku_assessment.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(unbound_sku_assessment.amount(), None);
    ensure_eq!(unbound_sku_assessment.resource(), &key);
    ensure_eq!(
        publish(&[&unbound_sku_assessment])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    let alternate_price_offer = STREAM_OFFER.replace("0.003", "0.007");
    let mut alternate_price_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://alternate-indexed-rate",
    );
    alternate_price_input.rates =
        stream_rate_with_offer(&key, OBSERVED_AT_MS, &alternate_price_offer);
    let alternate_price_assessment = assess(alternate_price_input)?;
    ensure_eq!(
        alternate_price_assessment.classification(),
        Classification::Priced {
            monthly_savings: 7_000_000_000,
        }
    );
    ensure_eq!(alternate_price_assessment.amount(), Some("7000"));
    ensure_eq!(alternate_price_assessment.resource(), &key);
    ensure_eq!(
        alternate_price_assessment.finding().evidence_source(),
        b"cw://alternate-indexed-rate"
    );
    ensure_eq!(
        alternate_price_assessment
            .finding()
            .envelope()
            .amount_basis(),
        AmountBasis::Gross {
            usd_micros: 7_000_000_000,
        }
    );
    ensure_eq!(
        publish(&[&alternate_price_assessment])?,
        expected_row(Some("7000"), "known")
    );
    let arbitrary_sku_offer = STREAM_OFFER.replace("CW-STREAM-SKU", "CALLER-SUPPLIED-PRICE");
    let arbitrary_sku_index = ingest_offer_file(
        Partition::Aws,
        key.region.clone(),
        arbitrary_sku_offer.as_bytes(),
    )?;
    let arbitrary_bound_rate = StreamRates::resolve(
        &arbitrary_sku_index,
        &key,
        "CALLER-SUPPLIED-PRICE",
        "CALLER-SUPPLIED-PRICE.T1.Update",
        &[
            ("regionCode", key.region.as_str()),
            ("servicecode", "AmazonCloudWatch"),
        ],
        OBSERVED_AT_MS,
    );
    ensure_ne!(arbitrary_bound_rate, StreamRates::unresolved());
    let mut arbitrary_sku_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://arbitrary-sku-stream-rate",
    );
    arbitrary_sku_input.rates = arbitrary_bound_rate;
    let arbitrary_sku_assessment = assess(arbitrary_sku_input)?;
    ensure_eq!(
        arbitrary_sku_assessment.classification(),
        Classification::Priced {
            monthly_savings: 3_000_000_000
        }
    );
    ensure_eq!(arbitrary_sku_assessment.amount(), Some("3000"));
    ensure_eq!(
        publish(&[&arbitrary_sku_assessment])?,
        expected_row(Some("3000"), "known")
    );
    ensure_eq!(
        stream_rates(&key, OBSERVED_AT_MS + 86_400_000),
        StreamRates::unresolved()
    );
    let mut same_day_stale = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://same-day-stale-stream-rate",
    );
    same_day_stale.observed_at_ms += 60_000;
    let same_day_stale_assessment = assess(same_day_stale)?;
    ensure_eq!(
        same_day_stale_assessment.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(same_day_stale_assessment.amount(), None);
    let not_yet_effective = STREAM_OFFER.replace("2024-01-01T00:00:00Z", "2025-01-02T00:00:00Z");
    ensure_eq!(
        stream_rate_with_offer(&key, OBSERVED_AT_MS, &not_yet_effective),
        StreamRates::unresolved()
    );
    let mut stale_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stale-stream-rate",
    );
    stale_input.observed_at_ms += 86_400_000;
    let stale_assessment = assess(stale_input)?;
    ensure_eq!(
        stale_assessment.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(stale_assessment.amount(), None);
    let offer = STREAM_OFFER.replace("us-east-1", key.region.as_str());
    let index = ingest_offer_file(Partition::Aws, key.region.clone(), offer.as_bytes())?;
    ensure_eq!(
        StreamRates::resolve(
            &index,
            &key,
            "CW-STREAM-SKU",
            "CW-STREAM-SKU.T1.Update",
            &[
                ("regionCode", "eu-west-1"),
                ("servicecode", "AmazonCloudWatch")
            ],
            OBSERVED_AT_MS,
        ),
        StreamRates::unresolved()
    );
    let mut mismatched = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stream-rate-rebound",
    );
    let mut other_key = key.clone();
    other_key.id = ResourceId::parse("stream-another")?;
    mismatched.rates = stream_rates(&key, OBSERVED_AT_MS);
    mismatched.resource = &other_key;
    let rebound = assess(mismatched)?;
    ensure_eq!(
        rebound.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(rebound.amount(), None);
    ensure_eq!(rebound.resource(), &other_key);
    ensure_eq!(
        publish(&[&rebound])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );
    Ok(())
}

#[test]
fn stream_offer_effective_transition_uses_observation_instant() -> Result<(), Box<dyn Error>> {
    let key = stream_key()?;
    let transition = STREAM_OFFER.replace("2024-01-01T00:00:00Z", "2025-01-01T12:00:00Z");
    let before = OBSERVED_AT_MS;
    let after = before + 12 * 60 * 60 * 1000;
    ensure_eq!(
        stream_rate_with_offer(&key, before, &transition),
        StreamRates::unresolved()
    );
    let resolved = stream_rate_with_offer(&key, after, &transition);
    let mut after_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://effective-transition-after",
    );
    after_input.observed_at_ms = after;
    after_input.rates = resolved;
    let after_assessment = assess(after_input)?;
    ensure_eq!(
        after_assessment.classification(),
        Classification::Priced {
            monthly_savings: 3_000_000_000,
        }
    );
    let mut stale_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://effective-transition-stale",
    );
    stale_input.observed_at_ms = before;
    stale_input.rates = resolved;
    ensure_eq!(
        assess(stale_input)?.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let mut same_day_stale = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://effective-transition-same-day-stale",
    );
    same_day_stale.observed_at_ms = before + 1_000;
    same_day_stale.rates = stream_rate_with_offer(&key, before, STREAM_OFFER);
    ensure_eq!(
        assess(same_day_stale)?.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    Ok(())
}
#[test]
fn stream_savings_projects_through_the_real_csv_consumer() -> Result<(), Box<dyn Error>> {
    let key = stream_key()?;
    let assessment = assess(input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stream-success",
    ))?;
    ensure_eq!(assessment.amount(), Some("3000"));
    ensure_eq!(
        assessment.finding().envelope().amount_basis(),
        AmountBasis::Gross {
            usd_micros: 3_000_000_000,
        }
    );
    ensure_eq!(
        publish(&[&assessment, &assessment])?,
        expected_row(Some("3000"), "known")
    );

    let view = view_for(&[&assessment])?;
    let candidate = assessment.candidate(&view)?;
    let invalid = SavingsProjectionError::InvalidInput;
    for (amount, currency, period, expected) in [
        (
            Some("3001"),
            "EUR",
            BillingPeriod::Annual,
            SavingsProjectionError::AmountMismatch,
        ),
        (
            Some("3000"),
            "EUR",
            BillingPeriod::Annual,
            invalid(SavingsInputError::InvalidCurrency),
        ),
        (
            Some("3000"),
            "USD",
            BillingPeriod::Annual,
            invalid(SavingsInputError::InvalidAmount),
        ),
    ] {
        ensure_eq!(
            savings_recommendation(
                CheckId::UnusedMetricStream,
                candidate.finding,
                candidate.classification,
                amount,
                currency,
                period,
            )
            .err(),
            Some(expected)
        );
    }
    for amount in [Some("-3000"), None] {
        ensure!(
            savings_recommendation(
                CheckId::UnusedMetricStream,
                candidate.finding,
                candidate.classification,
                amount,
                "USD",
                BillingPeriod::Monthly,
            )
            .is_err()
        );
    }
    Ok(())
}

fn assert_rejected_after_valid(
    adverse: CloudWatchAssessmentInput<'_>,
    expected: Classification,
    expected_csv: &str,
) -> Result<(), Box<dyn Error>> {
    let key = stream_key()?;
    let valid = assess(input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stream-success",
    ))?;
    ensure_eq!(publish(&[&valid])?, expected_row(Some("3000"), "known"));
    let rejected = assess(adverse)?;
    ensure_eq!(rejected.classification(), expected);
    ensure_eq!(rejected.amount(), None);
    ensure_eq!(rejected.resource(), &key);
    ensure_eq!(publish(&[&rejected])?, expected_csv);
    if matches!(expected, Classification::NotAssessed(_)) {
        let view = view_for(&[&rejected])?;
        let candidate = rejected.candidate(&view)?;
        let recommendations = savings_recommendations(&[candidate])?;
        ensure_eq!(recommendations.len(), 1);
        ensure_eq!(
            encode_savings_csv(&view, &safe_report(&view)?, &recommendations)?,
            expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
        );
    }
    Ok(())
}

#[test]
fn rejected_case_then_recovery_through_the_real_consumer() -> Result<(), Box<dyn Error>> {
    let key = stream_key()?;
    let unknown = expected_row(None, UNKNOWN_SAVINGS_COVERAGE);

    let mut missing_field = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://missing-records",
    );
    missing_field.evidence.monthly_metric_records = None;
    assert_rejected_after_valid(
        missing_field,
        Classification::NotAssessed(NotAssessedReason::MissingRecordQuantity),
        &unknown,
    )?;

    let mut missing_rate = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://missing-rate",
    );
    missing_rate.rates = StreamRates::unresolved();
    assert_rejected_after_valid(
        missing_rate,
        Classification::NotAssessed(NotAssessedReason::MissingRate),
        &unknown,
    )?;

    let mut missing_observation = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://missing-observation",
    );
    missing_observation.evidence.last_delivery_days_ago = None;
    assert_rejected_after_valid(
        missing_observation,
        Classification::NotAssessed(NotAssessedReason::MissingObservation),
        &unknown,
    )?;

    let mut missing_scope = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://missing-scope",
    );
    missing_scope.dependency_scope = None;
    assert_rejected_after_valid(
        missing_scope,
        Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
        &unknown,
    )?;

    let mut missing_protection = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://missing-protection",
    );
    missing_protection.evidence.cleanup_protected_or_retained = None;
    assert_rejected_after_valid(
        missing_protection,
        Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus),
        &unknown,
    )?;

    let mut active = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stream-active",
    );
    active.evidence.last_delivery_days_ago = Some(7);
    assert_rejected_after_valid(active, Classification::NotEligible, SAVINGS_CSV_HEADER)?;

    let recovered = assess(input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stream-recovered",
    ))?;
    ensure_eq!(publish(&[&recovered])?, expected_row(Some("3000"), "known"));

    let dashboard_key = dashboard_key()?;
    let dashboard_valid = assess(input(
        CheckId::DormantDashboard,
        &dashboard_key,
        dashboard_evidence(),
        b"cw://dashboard-valid",
    ))?;
    ensure_eq!(
        dashboard_valid.classification(),
        Classification::UnpricedHygiene
    );
    ensure_eq!(publish(&[&dashboard_valid])?, unknown);
    ensure_eq!(publish(&[&dashboard_valid, &dashboard_valid])?, unknown);
    let mut dashboard_missing = input(
        CheckId::DormantDashboard,
        &dashboard_key,
        dashboard_evidence(),
        b"cw://dashboard-missing",
    );
    dashboard_missing.evidence.last_update_days_ago = None;
    let dashboard_rejected = assess(dashboard_missing)?;
    ensure_eq!(
        dashboard_rejected.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    ensure_eq!(dashboard_rejected.amount(), None);
    ensure_eq!(dashboard_rejected.resource(), &dashboard_key);
    ensure_eq!(
        dashboard_rejected.finding().evidence_source(),
        b"cw://dashboard-missing"
    );
    ensure_eq!(publish(&[&dashboard_rejected])?, unknown);
    let mut dashboard_active = input(
        CheckId::DormantDashboard,
        &dashboard_key,
        dashboard_evidence(),
        b"cw://dashboard-active",
    );
    dashboard_active.evidence.last_update_days_ago = Some(90);
    let resolved_dashboard_active = assess(dashboard_active)?;
    ensure_eq!(
        resolved_dashboard_active.classification(),
        Classification::NotEligible
    );
    ensure_eq!(publish(&[&resolved_dashboard_active])?, SAVINGS_CSV_HEADER);
    let dashboard_recovered = assess(input(
        CheckId::DormantDashboard,
        &dashboard_key,
        dashboard_evidence(),
        b"cw://dashboard-recovered",
    ))?;
    ensure_eq!(
        dashboard_recovered.classification(),
        Classification::UnpricedHygiene
    );
    ensure_eq!(publish(&[&dashboard_recovered])?, unknown);
    Ok(())
}

#[test]
fn threshold_exact_either_side_and_duplicate_evidence() -> Result<(), Box<dyn Error>> {
    let key = stream_key()?;
    const REPO_GROUNDED_RATE_USD_MICROS_PER_THOUSAND: i128 = 3_000_000;
    let threshold = 34 * REPO_GROUNDED_RATE_USD_MICROS_PER_THOUSAND;
    let equality_offer = STREAM_OFFER.replace("0.003", "0.1");
    let mut equality_evidence = stream_evidence();
    equality_evidence.monthly_metric_records = Some(1);
    let mut equality_input = input(
        CheckId::UnusedMetricStream,
        &key,
        equality_evidence,
        b"cw://stream-threshold-equality",
    );
    equality_input.rates = stream_rate_with_offer(&key, OBSERVED_AT_MS, &equality_offer);
    let equality_assessment = assess(equality_input)?;
    ensure_eq!(
        equality_assessment.classification(),
        Classification::Priced {
            monthly_savings: 100_000_000,
        }
    );
    ensure_eq!(equality_assessment.amount(), Some("100"));
    ensure_eq!(
        publish(&[&equality_assessment])?,
        expected_row(Some("100"), "known")
    );

    for (records, expected, expected_basis, amount, csv) in [
        (
            33_000,
            Classification::BelowThreshold {
                monthly_cost: 99_000_000,
            },
            AmountBasis::Gross {
                usd_micros: 99_000_000,
            },
            None,
            SAVINGS_CSV_HEADER.to_string(),
        ),
        (
            34_000,
            Classification::Priced {
                monthly_savings: 102_000_000,
            },
            AmountBasis::Gross {
                usd_micros: 102_000_000,
            },
            Some("102"),
            expected_row(Some("102"), "known"),
        ),
        (
            35_000,
            Classification::Priced {
                monthly_savings: 105_000_000,
            },
            AmountBasis::Gross {
                usd_micros: 105_000_000,
            },
            Some("105"),
            expected_row(Some("105"), "known"),
        ),
    ] {
        let mut evidence = stream_evidence();
        evidence.monthly_metric_records = Some(records);
        let mut input = input(
            CheckId::UnusedMetricStream,
            &key,
            evidence,
            b"cw://stream-threshold",
        );
        input.policy = CloudWatchPolicy {
            stream_flag_threshold: threshold,
            ..CloudWatchPolicy::default_policy()
        };
        let assessment = assess(input)?;
        ensure_eq!(assessment.classification(), expected);
        ensure_eq!(
            assessment.finding().envelope().amount_basis(),
            expected_basis
        );
        ensure_eq!(assessment.amount(), amount);
        ensure_eq!(publish(&[&assessment])?, csv);
        if amount.is_some() {
            ensure_eq!(publish(&[&assessment, &assessment])?, csv);
        } else {
            let view = view_for(&[&assessment])?;
            let candidate = assessment.candidate(&view)?;
            ensure!(
                savings_recommendation(
                    candidate.check,
                    candidate.finding,
                    candidate.classification,
                    candidate.amount,
                    candidate.currency,
                    candidate.period,
                )
                .is_err()
            );
        }
    }

    for (check, current_key, evidence, source, active_at, inactive_at) in [
        (
            CheckId::DormantDashboard,
            dashboard_key()?,
            dashboard_evidence(),
            b"cw://dashboard-boundary".as_slice(),
            90,
            91,
        ),
        (
            CheckId::UnusedMetricStream,
            stream_key()?,
            stream_evidence(),
            b"cw://stream-boundary".as_slice(),
            7,
            8,
        ),
    ] {
        let mut active_evidence = evidence;
        if check == CheckId::DormantDashboard {
            active_evidence.last_update_days_ago = Some(active_at);
        } else {
            active_evidence.last_delivery_days_ago = Some(active_at);
        }
        let active = assess(input(check, &current_key, active_evidence, source))?;
        ensure_eq!(active.classification(), Classification::NotEligible);
        ensure_eq!(active.amount(), None);
        ensure_eq!(publish(&[&active])?, SAVINGS_CSV_HEADER);
        let mut flagged_evidence = evidence;
        if check == CheckId::DormantDashboard {
            flagged_evidence.last_update_days_ago = Some(inactive_at);
        } else {
            flagged_evidence.last_delivery_days_ago = Some(inactive_at);
        }
        let flagged = assess(input(check, &current_key, flagged_evidence, source))?;
        match check {
            CheckId::DormantDashboard => {
                ensure_eq!(flagged.classification(), Classification::UnpricedHygiene);
                ensure_eq!(
                    flagged.finding().envelope().amount_basis(),
                    AmountBasis::Absent
                );
                ensure_eq!(
                    publish(&[&flagged])?,
                    expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
                );
            }
            CheckId::UnusedMetricStream => {
                ensure_eq!(
                    flagged.classification(),
                    Classification::Priced {
                        monthly_savings: 3_000_000_000,
                    }
                );
                ensure_eq!(
                    flagged.finding().envelope().amount_basis(),
                    AmountBasis::Gross {
                        usd_micros: 3_000_000_000,
                    }
                );
                ensure_eq!(flagged.amount(), Some("3000"));
                ensure_eq!(publish(&[&flagged])?, expected_row(Some("3000"), "known"));
            }
        }
    }

    let mut protected_evidence = stream_evidence();
    protected_evidence.cleanup_protected_or_retained = Some(true);
    let protected = assess(input(
        CheckId::UnusedMetricStream,
        &key,
        protected_evidence,
        b"cw://stream-protected",
    ))?;
    ensure_eq!(protected.classification(), Classification::NotEligible);
    ensure_eq!(protected.amount(), None);
    ensure_eq!(publish(&[&protected])?, SAVINGS_CSV_HEADER);

    let dashboard_key = dashboard_key()?;
    let mut retained_evidence = dashboard_evidence();
    retained_evidence.cleanup_protected_or_retained = Some(true);
    let retained = assess(input(
        CheckId::DormantDashboard,
        &dashboard_key,
        retained_evidence,
        b"cw://dashboard-retained",
    ))?;
    ensure_eq!(retained.classification(), Classification::NotEligible);
    ensure_eq!(retained.amount(), None);
    ensure_eq!(publish(&[&retained])?, SAVINGS_CSV_HEADER);

    let mut missing_dashboard_protection = dashboard_evidence();
    missing_dashboard_protection.cleanup_protected_or_retained = None;
    let inner_missing_dashboard_protection = assess(input(
        CheckId::DormantDashboard,
        &dashboard_key,
        missing_dashboard_protection,
        b"cw://dashboard-missing-protection",
    ))?;
    ensure_eq!(
        inner_missing_dashboard_protection.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingProtectionStatus)
    );
    ensure_eq!(inner_missing_dashboard_protection.amount(), None);
    ensure_eq!(
        publish(&[&inner_missing_dashboard_protection])?,
        expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
    );

    let mut at_input = input(
        CheckId::UnusedMetricStream,
        &key,
        stream_evidence(),
        b"cw://stream-conflict",
    );
    at_input.evidence.monthly_metric_records = Some(34_000);
    at_input.rates = stream_rate_with_offer(&key, OBSERVED_AT_MS, STREAM_OFFER);
    let at = assess(at_input)?;
    let expected_at = expected_row(Some("102"), "known");
    ensure_eq!(publish(&[&at])?, expected_at);
    ensure_eq!(publish(&[&at, &at])?, expected_at);
    let mut conflicting_input = at_input;
    conflicting_input.evidence_reference = EvidenceReference::from_bytes([18; 32]);
    let conflicting = assess(conflicting_input)?;
    ensure_eq!(at.classification(), conflicting.classification());
    ensure_eq!(at.amount(), conflicting.amount());
    ensure_eq!(publish(&[&conflicting])?, expected_at);
    ensure!(publish(&[&at, &conflicting]).is_err());
    ensure!(publish(&[&conflicting, &at]).is_err());
    ensure_eq!(publish(&[&at])?, expected_at);

    let mut above_input = at_input;
    above_input.evidence.monthly_metric_records = Some(101_000);
    let above = assess(above_input)?;
    ensure!(publish(&[&at, &above]).is_err());
    ensure!(publish(&[&above, &at]).is_err());
    ensure_eq!(publish(&[&at])?, expected_at);
    Ok(())
}

#[test]
fn boundary_rejects_mismatched_resource_evidence() -> Result<(), Box<dyn Error>> {
    let key = dashboard_key()?;
    let result = assess_cloudwatch_resource(input(
        CheckId::DormantDashboard,
        &key,
        stream_evidence(),
        b"cw://wrong-kind",
    ));
    ensure!(result.is_err());
    Ok(())
}

fn property_try<T, E: std::fmt::Display>(
    result: Result<T, E>,
) -> Result<T, proptest::test_runner::TestCaseError> {
    result.map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))
}

fn expected_thousands(records: i128) -> Result<i128, proptest::test_runner::TestCaseError> {
    let converted_records = u128::try_from(records)
        .map_err(|_| proptest::test_runner::TestCaseError::fail("negative record count"))?;
    let rounded = converted_records
        .checked_add(999)
        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("record ceiling overflow"))?;
    let thousands = rounded
        .checked_div(1_000)
        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("invalid record divisor"))?;
    i128::try_from(thousands)
        .map_err(|_| proptest::test_runner::TestCaseError::fail("thousand count overflow"))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC10C_0004),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_cloudwatch_ids_match_independent_boundary_oracles(
        dashboard_days in 0u16..=120,
        delivery_days in 0u16..=14,
        monthly_records in 1_000u32..=200_000,
    ) {
        let dashboard_key = property_try(dashboard_key())?;
        let mut dashboard_observation = dashboard_evidence();
        dashboard_observation.last_update_days_ago = Some(i128::from(dashboard_days));
        let dashboard = assess(input(
            CheckId::DormantDashboard,
            &dashboard_key,
            dashboard_observation,
            b"cw://property-dashboard",
        ));
        let resolved_dashboard = property_try(dashboard)?;
        prop_assert_eq!(resolved_dashboard.finding().rule_id(), b"wcloudwatch04.dormant_dashboard");
        prop_assert_eq!(resolved_dashboard.finding().evidence_source(), b"cw://property-dashboard");
        prop_assert_eq!(resolved_dashboard.amount(), None);
        let expected_dashboard = if dashboard_days > 90 {
            Classification::UnpricedHygiene
        } else {
            Classification::NotEligible
        };
        prop_assert_eq!(resolved_dashboard.classification(), expected_dashboard);
        let expected_dashboard_basis = if dashboard_days > 90 {
            AmountBasis::Absent
        } else {
            AmountBasis::KnownZero
        };
        prop_assert_eq!(resolved_dashboard.finding().envelope().amount_basis(), expected_dashboard_basis);
                let expected_dashboard_csv = if dashboard_days > 90 {
            expected_row(None, UNKNOWN_SAVINGS_COVERAGE)
        } else {
            SAVINGS_CSV_HEADER.to_string()
        };
        prop_assert_eq!(property_try(publish(&[&resolved_dashboard]))?, expected_dashboard_csv);

        let stream_key = property_try(stream_key())?;
        let mut stream_observation = stream_evidence();
        stream_observation.last_delivery_days_ago = Some(i128::from(delivery_days));
        stream_observation.monthly_metric_records = Some(i128::from(monthly_records));
        let stream = assess(input(
            CheckId::UnusedMetricStream,
            &stream_key,
            stream_observation,
            b"cw://property-stream",
        ));
        let resolved_stream = property_try(stream)?;
        prop_assert_eq!(resolved_stream.finding().rule_id(), b"wcloudwatch04.unused_metric_stream");
        prop_assert_eq!(resolved_stream.finding().evidence_source(), b"cw://property-stream");

        let thousands = monthly_records.div_ceil(1_000);
        let expected_micros = i128::from(thousands)
            .checked_mul(3_000_000)
            .ok_or_else(|| proptest::test_runner::TestCaseError::fail("expected cost overflow"))?;
        let expected_classification = if delivery_days <= 7 {
            Classification::NotEligible
        } else if expected_micros >= 100_000_000 {
            Classification::Priced { monthly_savings: expected_micros }
        } else {
            Classification::BelowThreshold { monthly_cost: expected_micros }
        };
        prop_assert_eq!(resolved_stream.classification(), expected_classification);
        if delivery_days > 7 && expected_micros >= 100_000_000 {
            let expected_amount = (expected_micros / 1_000_000).to_string();
            prop_assert_eq!(resolved_stream.amount(), Some(expected_amount.as_str()));
            prop_assert_eq!(
                resolved_stream.finding().envelope().amount_basis(),
                AmountBasis::Gross {
                    usd_micros: property_try(u64::try_from(expected_micros))?,
                },
            );
            prop_assert_eq!(
                property_try(publish(&[&resolved_stream]))?,
                expected_row(Some(&expected_amount), "known"),
            );
        } else if matches!(resolved_stream.classification(), Classification::NotAssessed(_)) {
            prop_assert_eq!(resolved_stream.amount(), None);
            prop_assert_eq!(
                property_try(publish(&[&resolved_stream]))?,
                expected_row(None, UNKNOWN_SAVINGS_COVERAGE),
            );
        } else {
            prop_assert_eq!(resolved_stream.amount(), None);
            let expected_basis = if delivery_days <= 7 {
                AmountBasis::KnownZero
            } else {
                AmountBasis::Gross {
                    usd_micros: property_try(u64::try_from(expected_micros))?,
                }
            };
            prop_assert_eq!(resolved_stream.finding().envelope().amount_basis(), expected_basis);
            prop_assert_eq!(
                property_try(publish(&[&resolved_stream]))?,
                SAVINGS_CSV_HEADER,
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC10C_0005),
        ..ProptestConfig::default()
    })]

    #[test]
    fn stream_classification_matches_independent_boundaries(
        records in -10i128..1_000_000i128,
        days in -10i128..200i128,
    ) {
    let policy = CloudWatchPolicy::default_policy();
    let key = property_try(stream_key())?;
    let rates = stream_rates(&key, OBSERVED_AT_MS);
    let mut evidence = stream_evidence();
    evidence.last_delivery_days_ago = Some(days);
    evidence.monthly_metric_records = Some(records);
    let classification = inventory_assessment::waste::wcloudwatch04::classify(
        CheckId::UnusedMetricStream,
        evidence,
        policy,
        rates,
    );
    match classification {
        Classification::Priced { monthly_savings } => {
            prop_assert!(days > policy.stream_lookback_days);
            prop_assert!(records >= 0);
            let thousands = expected_thousands(records)?;
            let expected_cost = thousands
                .checked_mul(3_000_000)
                .ok_or_else(|| proptest::test_runner::TestCaseError::fail("expected cost overflow"))?;
            prop_assert_eq!(monthly_savings, expected_cost);
        }
        Classification::BelowThreshold { monthly_cost } => {
            prop_assert!(days > policy.stream_lookback_days);
            prop_assert!(records >= 0);
            let thousands = expected_thousands(records)?;
            let expected_cost = thousands
                .checked_mul(3_000_000)
                .ok_or_else(|| proptest::test_runner::TestCaseError::fail("expected cost overflow"))?;
            prop_assert_eq!(monthly_cost, expected_cost);
        }
        Classification::NotAssessed(_) => {
            prop_assert!(days < 0 || records < 0);
        }
        Classification::NotEligible => {
            prop_assert!(days <= policy.stream_lookback_days && days >= 0);
        }
        Classification::UnpricedHygiene => prop_assert!(false),
    }
    }
}
