//! Public-consumer regressions for the two deployed Other waste policies.
//! These tests use the same typed price-index ingestion and observation
//! adapter as callers, rather than the policy's private unit-test adapters.

use std::error::Error;

use inventory_assessment::{
    prices::{
        p01::PriceDate,
        p02::{PriceIndex, PriceInstant, ingest_offer_file},
        quote::{ItemPricingError, ItemRateError, RateCandidate, UnpricedReason},
    },
    waste::wother02::{
        AwsSource, Classification, ControlScope, Currency, DependencyScope, DeployedQuantity,
        Guidance, Measurement, MoneyThreshold, NoEconomicClaimReason, NotAssessedReason,
        PolicySignalEvidence, RateUnit, Region, ResourceEvidence, ResourceKind, ScopedRate,
        SignalCoverage, SignalKind,
        consumer::{
            PolicyId, PolicyPriceSelection, PolicyReport, QuoteFailure, ReportEntry,
            ScopedEvidence, evaluate, evaluate_batch, evaluate_observations,
        },
    },
};
use inventory_core::inventory::Region as AwsRegion;
use inventory_fleet_core::Partition;
use serde_json::json;

type TestResult<T> = Result<T, Box<dyn Error>>;

const ACCOUNT: u64 = 123456789012;
const SUBJECT: u64 = 42;
const SCOPE: DependencyScope = DependencyScope {
    account_id: ACCOUNT,
    region: Region::UsEast1,
};

fn threshold(amount_micros: i128) -> MoneyThreshold {
    MoneyThreshold {
        amount_micros,
        currency: Currency::Usd,
    }
}

/// A deployed observation with a pre-resolved rate is intentional: the quote
/// adapter must replace it on success and discard it on a failed lookup.
fn observation(policy: PolicyId) -> ScopedEvidence {
    let (deployment_source, signal, kind, deployed, unused_quantity, unit, amount_micros) =
        match policy {
            PolicyId::IdleOpenSearchDomain => (
                AwsSource::OpenSearchDescribeDomains,
                SignalKind::OpenSearchSearchTraffic,
                ResourceKind::OpenSearchDomain,
                DeployedQuantity {
                    nodes: Some(5),
                    provisioned_throughput_mbps: None,
                },
                4,
                RateUnit::NodeMonth,
                58_400_000,
            ),
            PolicyId::UnusedEfsThroughput => (
                AwsSource::EfsDescribeFileSystems,
                SignalKind::EfsThroughputUtilization,
                ResourceKind::EfsFileSystem,
                DeployedQuantity {
                    nodes: None,
                    provisioned_throughput_mbps: Some(64),
                },
                40,
                RateUnit::MbpsMonth,
                3_000_000,
            ),
        };
    ScopedEvidence {
        dependency: Some(SCOPE),
        subject: Some(SUBJECT),
        deployment_source,
        signal_source: AwsSource::CloudWatchGetMetricData,
        signal,
        evidence: ResourceEvidence {
            kind,
            deployed,
            signal: match policy {
                PolicyId::IdleOpenSearchDomain => PolicySignalEvidence::OpenSearch {
                    request_count: Some(0),
                    standby: Some(false),
                    search_index_retention: Some(false),
                    coverage: Some(SignalCoverage::Complete),
                },
                PolicyId::UnusedEfsThroughput => PolicySignalEvidence::Efs {
                    p95_utilization_percent: Some(20),
                    active_mount_consumers: Some(false),
                    minimum_throughput_mbps: Some(0),
                    coverage: Some(SignalCoverage::Complete),
                },
            },
            measurement: Measurement {
                unused_quantity: Some(unused_quantity),
                lookback_days: Some(45),
                exclusions_applied: false,
            },
            control: ControlScope::None,
        },
        rate: Some(ScopedRate {
            dependency: Some(SCOPE),
            subject: Some(SUBJECT),
            currency: Currency::Usd,
            unit,
            amount_micros,
        }),
    }
}

fn catalog() -> TestResult<PriceIndex> {
    let term = |sku: &str, dimension: &str, unit: &str, amount: &str| {
        let rate_code = format!("{sku}.ondemand.{dimension}");
        json!({
            "sku": sku,
            "offerTermCode": "ondemand",
            "effectiveDate": "2026-12-01",
            "termAttributes": {"operation": ""},
            "priceDimensions": {
            (rate_code.clone()): {
                "rateCode": rate_code,
                    "description": "deterministic public-consumer fixture",
                    "unit": unit,
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }
            }
        })
    };
    let bytes = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-02T00:00:00Z",
        "products": {
            "OS-SKU": {"sku": "OS-SKU", "attributes": {
                "regionCode": "us-east-1", "servicecode": "AmazonES"
            }},
            "EFS-SKU": {"sku": "EFS-SKU", "attributes": {
                "regionCode": "us-east-1", "servicecode": "AmazonEFS"
            }}
        },
        "terms": {"OnDemand": {
            "OS-SKU": {"OS-SKU.ondemand": term("OS-SKU", "OS-hourly", "Hrs", "0.08")},
            "EFS-SKU": {"EFS-SKU.ondemand": term("EFS-SKU", "EFS-throughput", "MBps-Mo", "3.00")}
        }}
    }))?;
    let region = AwsRegion::parse("us-east-1")?;
    Ok(ingest_offer_file(Partition::Aws, region, &bytes)?)
}

fn report_for(
    policy: PolicyId,
    observations: &[ScopedEvidence],
    threshold: MoneyThreshold,
    index: &PriceIndex,
    sku: &str,
) -> TestResult<PolicyReport> {
    let dimension = match policy {
        PolicyId::IdleOpenSearchDomain => "OS-SKU.ondemand.OS-hourly",
        PolicyId::UnusedEfsThroughput => "EFS-SKU.ondemand.EFS-throughput",
    };
    let candidates = [RateCandidate {
        sku,
        dimension_code: dimension,
    }];
    let term_attributes = [("operation", "")];
    Ok(evaluate_observations(
        policy,
        observations,
        threshold,
        index,
        PolicyPriceSelection {
            candidates: &candidates,
            term_attributes: &term_attributes,
            applicable_to: &[],
            term_type: "OnDemand",
            at: PriceInstant::parse("2026-12-20")?,
            tier: 0,
        },
    ))
}

fn only_entry(report: &PolicyReport) -> &ReportEntry {
    assert_eq!(report.entries.len(), 1, "unexpected report entries");
    &report.entries[0]
}

fn assert_priced(entry: &ReportEntry, policy: PolicyId, expected_cost: i128) {
    assert_eq!(entry.result.policy_id, policy.as_str());
    assert_eq!(entry.result.account_id, Some(ACCOUNT));
    assert_eq!(entry.result.region, Some(Region::UsEast1));
    assert_eq!(entry.result.subject, Some(SUBJECT));
    assert_eq!(
        entry.result.classification,
        Classification::Priced {
            monthly_savings: expected_cost
        }
    );
    assert_eq!(entry.result.guidance, Guidance::Cleanup);
}

fn assert_quote(
    entry: &ReportEntry,
    index: &PriceIndex,
    policy: PolicyId,
    expected_rate: i128,
) -> TestResult<()> {
    let quote = entry
        .quote
        .ok_or("successful evaluation must carry its quote")?;
    let expected_unit = match policy {
        PolicyId::IdleOpenSearchDomain => RateUnit::NodeMonth,
        PolicyId::UnusedEfsThroughput => RateUnit::MbpsMonth,
    };
    assert_eq!(quote.rate.dependency, Some(SCOPE));
    assert_eq!(quote.rate.subject, Some(SUBJECT));
    assert_eq!(quote.rate.currency, Currency::Usd);
    assert_eq!(quote.rate.unit, expected_unit);
    assert_eq!(quote.rate.amount_micros, expected_rate);
    assert_eq!(quote.source_date, PriceDate::parse("2026-12-02")?);
    assert_eq!(quote.evaluated_at, PriceInstant::parse("2026-12-20")?);
    assert_eq!(quote.effective_date, PriceDate::parse("2026-12-01")?);
    assert_eq!(quote.source_sha256, *index.source_sha256());
    assert_ne!(quote.source_sha256, [0; 32]);
    Ok(())
}

fn cases() -> [(PolicyId, &'static str, i128, i128); 2] {
    [
        (
            PolicyId::IdleOpenSearchDomain,
            "OS-SKU",
            58_400_000,
            233_600_000,
        ),
        (
            PolicyId::UnusedEfsThroughput,
            "EFS-SKU",
            3_000_000,
            120_000_000,
        ),
    ]
}

#[test]
fn deployed_quote_consumers_isolate_ids_and_recover_after_adverse_evidence() -> TestResult<()> {
    let index = catalog()?;
    for (policy, sku, expected_rate, expected_cost) in cases() {
        let observation = observation(policy);
        let valid = report_for(policy, &[observation], threshold(100_000_000), &index, sku)?;
        let valid_entry = only_entry(&valid);
        assert_priced(valid_entry, policy, expected_cost);
        assert_eq!(valid_entry.quote_failure, None);
        assert_quote(valid_entry, &index, policy, expected_rate)?;

        // Repeating the accepted observation through the consuming boundary
        // preserves the complete result and emits only one identity.
        let repeated = report_for(
            policy,
            &[observation, observation],
            threshold(100_000_000),
            &index,
            sku,
        )?;
        assert_eq!(repeated.entries.len(), 1);
        assert_eq!(repeated.entries[0], *valid_entry);

        let mut missing_lookback = observation;
        missing_lookback.evidence.measurement.lookback_days = None;
        let adverse = report_for(
            policy,
            &[missing_lookback],
            threshold(100_000_000),
            &index,
            sku,
        )?;
        let adverse_entry = only_entry(&adverse);
        assert_eq!(
            adverse_entry.result.classification,
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
        assert_eq!(adverse_entry.result.guidance, Guidance::NotRecommended);

        let mut missing_scope = observation;
        missing_scope.dependency = None;
        let adverse_scope = report_for(
            policy,
            &[missing_scope],
            threshold(100_000_000),
            &index,
            sku,
        )?;
        let adverse_scope_entry = only_entry(&adverse_scope);
        assert_eq!(adverse_scope_entry.result.account_id, None);
        assert_eq!(adverse_scope_entry.result.region, None);
        assert_eq!(adverse_scope_entry.result.subject, Some(SUBJECT));
        assert_eq!(
            adverse_scope_entry.result.classification,
            Classification::NotAssessed(NotAssessedReason::MissingDeploymentSource)
        );
        assert_eq!(
            adverse_scope_entry.result.guidance,
            Guidance::NotRecommended
        );
        assert_eq!(adverse_scope_entry.quote, None);
        assert_eq!(
            adverse_scope_entry.quote_failure,
            Some(QuoteFailure::ScopeMismatch)
        );

        // A missing SKU must discard even the supplied resolved rate and
        // publish an explicit unpriced reason, never a stale savings result.
        let missed = report_for(
            policy,
            &[observation],
            threshold(100_000_000),
            &index,
            "missing-sku",
        )?;
        let missed_entry = only_entry(&missed);
        assert_eq!(missed_entry.quote, None);
        assert_eq!(
            missed_entry.quote_failure,
            Some(QuoteFailure::Pricing(ItemPricingError::Selection(
                ItemRateError::Unpriced(UnpricedReason::SkuAbsent)
            )))
        );
        assert_eq!(
            missed_entry.result.classification,
            Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
        );
        assert_eq!(missed_entry.result.guidance, Guidance::NotRecommended);

        let recovered = report_for(policy, &[observation], threshold(100_000_000), &index, sku)?;
        assert_eq!(recovered.entries.len(), 1);
        assert_eq!(recovered.entries[0], *valid_entry);
    }
    Ok(())
}

#[test]
fn public_batch_boundaries_reject_conflicts_and_block_cleanup() -> TestResult<()> {
    let index = catalog()?;
    for (policy, sku, _expected_rate, expected_cost) in cases() {
        let observed = observation(policy);

        let exact = report_for(policy, &[observed], threshold(expected_cost), &index, sku)?;
        assert_priced(only_entry(&exact), policy, expected_cost);

        let above = report_for(
            policy,
            &[observed],
            threshold(expected_cost + 1),
            &index,
            sku,
        )?;
        assert_eq!(
            only_entry(&above).result.classification,
            Classification::BelowThreshold {
                cost: expected_cost
            }
        );
        assert_eq!(only_entry(&above).result.guidance, Guidance::NotRecommended);

        // A valid observation followed immediately by conflicting evidence
        // for the same identity must not leave the earlier quote or savings.
        let mut adverse = observed;
        adverse.evidence.measurement.lookback_days = None;
        let conflict = report_for(
            policy,
            &[observed, adverse],
            threshold(expected_cost),
            &index,
            sku,
        )?;
        assert_eq!(conflict.entries.len(), 1);
        let conflict_entry = only_entry(&conflict);
        assert_eq!(
            conflict_entry.result.classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
        assert_eq!(conflict_entry.result.guidance, Guidance::NotRecommended);
        assert_eq!(conflict_entry.quote, None);
        assert_eq!(conflict_entry.quote_failure, None);

        for control in [ControlScope::Protected, ControlScope::Retention] {
            let mut protected = observed;
            protected.evidence.control = control;
            let result = evaluate(policy, protected, threshold(expected_cost));
            assert_eq!(
                result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert_eq!(result.guidance, Guidance::BlockedByProtection);
        }

        let mut active = observed;
        active.evidence.measurement.unused_quantity = Some(0);
        let result = evaluate(policy, active, threshold(0));
        assert_eq!(
            result.classification,
            Classification::BelowThreshold { cost: 0 }
        );
        assert_eq!(result.guidance, Guidance::NotRecommended);

        let other_policy = match policy {
            PolicyId::IdleOpenSearchDomain => PolicyId::UnusedEfsThroughput,
            PolicyId::UnusedEfsThroughput => PolicyId::IdleOpenSearchDomain,
        };
        let no_match = evaluate_batch(
            policy,
            &[observation(other_policy)],
            threshold(expected_cost),
        );
        assert_eq!(no_match.len(), 1);
        assert_eq!(no_match[0].policy_id, policy.as_str());
        assert_eq!(no_match[0].classification, Classification::NotEligible);
        assert_eq!(no_match[0].guidance, Guidance::NotRecommended);
    }
    Ok(())
}

fn with_coverage(mut observation: ScopedEvidence, coverage: SignalCoverage) -> ScopedEvidence {
    match &mut observation.evidence.signal {
        PolicySignalEvidence::OpenSearch { coverage: slot, .. }
        | PolicySignalEvidence::Efs { coverage: slot, .. } => *slot = Some(coverage),
    }
    observation
}

#[test]
fn public_incomplete_or_missing_signal_is_not_assessed_without_savings() -> TestResult<()> {
    let index = catalog()?;
    for (policy, sku, _expected_rate, _expected_cost) in cases() {
        let incomplete = with_coverage(observation(policy), SignalCoverage::Incomplete);
        let report = report_for(policy, &[incomplete], threshold(100_000_000), &index, sku)?;
        let entry = only_entry(&report);
        assert_eq!(
            entry.result.classification,
            Classification::NotAssessed(NotAssessedReason::IncompleteSignalCoverage)
        );
        assert_eq!(entry.result.guidance, Guidance::NotRecommended);
        assert_eq!(entry.quote_failure, None);
    }

    let mut missing_p95 = observation(PolicyId::UnusedEfsThroughput);
    if let PolicySignalEvidence::Efs {
        p95_utilization_percent,
        ..
    } = &mut missing_p95.evidence.signal
    {
        *p95_utilization_percent = None;
    }
    let report = report_for(
        PolicyId::UnusedEfsThroughput,
        &[missing_p95],
        threshold(100_000_000),
        &index,
        "EFS-SKU",
    )?;
    let entry = only_entry(&report);
    assert_eq!(
        entry.result.classification,
        Classification::NotAssessed(NotAssessedReason::MissingPolicySignal)
    );
    assert_eq!(entry.result.guidance, Guidance::NotRecommended);
    assert_eq!(entry.quote_failure, None);
    Ok(())
}
