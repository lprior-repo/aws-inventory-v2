#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother02.rs"]
mod wother02;

use vstd::prelude::*;
use wother02::*;

verus! {

pub open spec fn measured_view(unused: i128) -> Measurement {
    Measurement { unused_quantity: Some(unused), lookback_days: Some(45), exclusions_applied: false }
}
pub open spec fn opensearch_ev_view(unused: i128, deployed: i128, control: ControlScope) -> ResourceEvidence {
    ResourceEvidence {
        signal: PolicySignalEvidence::OpenSearch {
            request_count: Some(0), standby: Some(false), search_index_retention: Some(false),
            coverage: Some(SignalCoverage::Complete),
        },
        kind: ResourceKind::OpenSearchDomain,
        deployed: DeployedQuantity { nodes: Some(deployed), provisioned_throughput_mbps: None },
        measurement: measured_view(unused),
        control,
    }
}
pub open spec fn efs_ev_view(unused: i128, deployed: i128, control: ControlScope) -> ResourceEvidence {
    ResourceEvidence {
        signal: PolicySignalEvidence::Efs {
            p95_utilization_percent: Some(20), active_mount_consumers: Some(false),
            minimum_throughput_mbps: Some(24), coverage: Some(SignalCoverage::Complete),
        },
        kind: ResourceKind::EfsFileSystem,
        deployed: DeployedQuantity { nodes: None, provisioned_throughput_mbps: Some(deployed) },
        measurement: measured_view(unused),
        control,
    }
}
pub open spec fn dependency_view() -> DependencyScope {
    DependencyScope { account_id: 123456789012, region: Region::UsEast1 }
}
pub open spec fn opensearch_scope_view() -> EvidenceScope {
    EvidenceScope {
        dependency: Some(dependency_view()), subject: Some(42),
        deployment_source: AwsSource::OpenSearchDescribeDomains,
        signal_source: AwsSource::CloudWatchGetMetricData, signal: SignalKind::OpenSearchSearchTraffic,
    }
}
pub open spec fn efs_scope_view() -> EvidenceScope {
    EvidenceScope {
        dependency: Some(dependency_view()), subject: Some(42),
        deployment_source: AwsSource::EfsDescribeFileSystems,
        signal_source: AwsSource::CloudWatchGetMetricData, signal: SignalKind::EfsThroughputUtilization,
    }
}
pub open spec fn node_rate_view() -> ScopedRate {
    ScopedRate { dependency: Some(dependency_view()), subject: Some(42), currency: Currency::Usd,
        unit: RateUnit::NodeMonth, amount_micros: 58_400_000 }
}
pub open spec fn mbps_rate_view() -> ScopedRate {
    ScopedRate { dependency: Some(dependency_view()), subject: Some(42), currency: Currency::Usd,
        unit: RateUnit::MbpsMonth, amount_micros: 3_000_000 }
}
pub open spec fn threshold_view(amount: i128) -> MoneyThreshold {
    MoneyThreshold { amount_micros: amount, currency: Currency::Usd }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(measured_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == measured_view(unused)))]
pub fn measured(unused: i128) -> Measurement {
    Measurement {
        unused_quantity: Some(unused),
        lookback_days: Some(45),
        exclusions_applied: false,
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(opensearch_ev_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == opensearch_ev_view(unused, deployed, control)))]
pub fn opensearch_ev(unused: i128, deployed: i128, control: ControlScope) -> ResourceEvidence {
    ResourceEvidence {
        signal: PolicySignalEvidence::OpenSearch {
            request_count: Some(0), standby: Some(false), search_index_retention: Some(false),
            coverage: Some(SignalCoverage::Complete),
        },
        kind: ResourceKind::OpenSearchDomain,
        deployed: DeployedQuantity { nodes: Some(deployed), provisioned_throughput_mbps: None },
        measurement: measured(unused),
        control,
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(efs_ev_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == efs_ev_view(unused, deployed, control)))]
pub fn efs_ev(unused: i128, deployed: i128, control: ControlScope) -> ResourceEvidence {
    ResourceEvidence {
        signal: PolicySignalEvidence::Efs {
            p95_utilization_percent: Some(20), active_mount_consumers: Some(false),
            minimum_throughput_mbps: Some(24), coverage: Some(SignalCoverage::Complete),
        },
        kind: ResourceKind::EfsFileSystem,
        deployed: DeployedQuantity { nodes: None, provisioned_throughput_mbps: Some(deployed) },
        measurement: measured(unused),
        control,
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(dependency_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == dependency_view()))]
pub fn dependency() -> DependencyScope {
    DependencyScope { account_id: 123456789012, region: Region::UsEast1 }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(opensearch_scope_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == opensearch_scope_view()))]
pub fn opensearch_scope() -> EvidenceScope {
    EvidenceScope {
        dependency: Some(dependency()),
        subject: Some(42),
        deployment_source: AwsSource::OpenSearchDescribeDomains,
        signal_source: AwsSource::CloudWatchGetMetricData,
        signal: SignalKind::OpenSearchSearchTraffic,
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(efs_scope_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == efs_scope_view()))]
pub fn efs_scope() -> EvidenceScope {
    EvidenceScope {
        dependency: Some(dependency()),
        subject: Some(42),
        deployment_source: AwsSource::EfsDescribeFileSystems,
        signal_source: AwsSource::CloudWatchGetMetricData,
        signal: SignalKind::EfsThroughputUtilization,
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(node_rate_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == node_rate_view()))]
pub fn node_rate() -> ScopedRate {
    ScopedRate {
        dependency: Some(dependency()),
        subject: Some(42),
        currency: Currency::Usd,
        unit: RateUnit::NodeMonth,
        amount_micros: 58_400_000,
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(mbps_rate_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == mbps_rate_view()))]
pub fn mbps_rate() -> ScopedRate {
    ScopedRate {
        dependency: Some(dependency()),
        subject: Some(42),
        currency: Currency::Usd,
        unit: RateUnit::MbpsMonth,
        amount_micros: 3_000_000,
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(threshold_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_view(amount)))]
pub fn threshold(amount: i128) -> MoneyThreshold {
    MoneyThreshold { amount_micros: amount, currency: Currency::Usd }
}

/// The accepted OpenSearch witness crosses the same scoped production core
/// used by consumer::evaluate, not a detached mirror.
fn witness_opensearch_priced() {
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    ) == Classification::Priced { monthly_savings: 233_600_000 });
    let result = assess_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    );
    assert(result.classification == Classification::Priced { monthly_savings: 233_600_000 });
    assert(result.guidance == Guidance::Cleanup);
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotEligible);
}

/// The accepted EFS witness prices measured unused MB/s, never the total
/// provisioned throughput, and is isolated from the OpenSearch ID.
fn witness_efs_priced_on_measured_unused() {
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        efs_ev(40, 64, ControlScope::None),
        efs_scope(),
        mbps_rate(),
        threshold(100_000_000),
    ) == Classification::Priced { monthly_savings: 120_000_000 });
    let result = assess_scoped(
        CheckId::UnusedEfsThroughput,
        efs_ev(40, 64, ControlScope::None),
        efs_scope(),
        mbps_rate(),
        threshold(100_000_000),
    );
    assert(result.classification == Classification::Priced { monthly_savings: 120_000_000 });
    assert(result.guidance == Guidance::Cleanup);
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        efs_ev(40, 64, ControlScope::None),
        efs_scope(),
        mbps_rate(),
        threshold(100_000_000),
    ) == Classification::NotEligible);
}

fn witness_missing_measurement_not_assessed() {
    let ev = ResourceEvidence {
        signal: PolicySignalEvidence::OpenSearch {
            request_count: Some(0), standby: Some(false), search_index_retention: Some(false),
            coverage: Some(SignalCoverage::Complete),
        },
        kind: ResourceKind::OpenSearchDomain,
        deployed: DeployedQuantity { nodes: Some(5), provisioned_throughput_mbps: None },
        measurement: Measurement {
            unused_quantity: None,
            lookback_days: Some(45),
            exclusions_applied: false,
        },
        control: ControlScope::None,
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        ev,
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::MissingMeasurement));
}

fn witness_missing_lookback_not_assessed() {
    let ev = ResourceEvidence {
        signal: PolicySignalEvidence::OpenSearch {
            request_count: Some(0), standby: Some(false), search_index_retention: Some(false),
            coverage: Some(SignalCoverage::Complete),
        },
        kind: ResourceKind::OpenSearchDomain,
        deployed: DeployedQuantity { nodes: Some(5), provisioned_throughput_mbps: None },
        measurement: Measurement {
            unused_quantity: Some(4),
            lookback_days: None,
            exclusions_applied: false,
        },
        control: ControlScope::None,
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        ev,
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::MissingLookback));
}

fn witness_missing_dependency_scope_not_assessed() {
    let scope = EvidenceScope {
        dependency: None,
        subject: Some(42),
        deployment_source: AwsSource::OpenSearchDescribeDomains,
        signal_source: AwsSource::CloudWatchGetMetricData,
        signal: SignalKind::OpenSearchSearchTraffic,
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        scope,
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::MissingDeploymentSource));
}

fn witness_cross_account_rate_no_economic_claim() {
    let rate = ScopedRate {
        dependency: Some(DependencyScope { account_id: 210987654321, region: Region::UsEast1 }),
        subject: Some(42),
        currency: Currency::Usd,
        unit: RateUnit::NodeMonth,
        amount_micros: 58_400_000,
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        rate,
        threshold(100_000_000),
    ) == Classification::NoEconomicClaim(NoEconomicClaimReason::ScopeMismatch));
}

/// Model the successful typed USD Hours quote: the published unit price is
/// 800,000,000 decimal-scaled units, queried for 730 hours, yielding
/// 584,000,000,000 scaled units. The shared production bridge converts
/// that exact amount to USD micros and preserves resource identity.
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == node_rate_view()))]
fn rate_from_typed_opensearch_quote() -> ScopedRate {
    let indexed_usd_amount = 800_000_000i128;
    let query_quantity_hours = 730i128;
    let quote_amount_scaled = indexed_usd_amount * query_quantity_hours;
    let rate = scoped_rate_from_quote_amount(
        dependency(),
        42,
        RateUnit::NodeMonth,
        QuoteUsageUnit::Hours,
        query_quantity_hours * 10_000_000_000,
        Currency::Usd,
        quote_amount_scaled,
    );
    assert(rate.is_Some());
    rate.unwrap()
}

fn witness_quote_bridge_rejects_invalid_currency_or_usage() {
    assert(scoped_rate_from_quote_amount(
        dependency(),
        42,
        RateUnit::NodeMonth,
        QuoteUsageUnit::Hours,
        7_300_000_000_000,
        Currency::Other,
        584_000_000_000,
    ).is_None());
    assert(scoped_rate_from_quote_amount(
        dependency(),
        42,
        RateUnit::NodeMonth,
        QuoteUsageUnit::Hours,
        10_000_000_000,
        Currency::Usd,
        584_000_000_000,
    ).is_None());
}

/// A previously priced observation is rejected when the typed lookup no
/// longer resolves; a later successful typed quote recovers through the
/// same amount bridge used by the production consumer.
fn witness_quote_rejection_then_recovery() {
    let typed_rate = rate_from_typed_opensearch_quote();
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        typed_rate,
        threshold(100_000_000),
    ) == Classification::Priced { monthly_savings: 233_600_000 });
    let ev = opensearch_ev(4, 5, ControlScope::None);
    let scope = opensearch_scope();
    let recovered_before_rejection = assess_scoped(
        CheckId::IdleOpenSearchDomain,
        ev,
        scope,
        rate_from_typed_opensearch_quote(),
        threshold(100_000_000),
    );
    assert(recovered_before_rejection.classification == Classification::Priced {
        monthly_savings: 233_600_000,
    });

    let rejected = assess_scoped_optional(
        CheckId::IdleOpenSearchDomain,
        ev,
        scope,
        None,
        threshold(100_000_000),
    );
    assert(rejected.classification == Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote));
    assert(rejected.guidance == Guidance::NotRecommended);

    let recovered = assess_scoped(
        CheckId::IdleOpenSearchDomain,
        ev,
        scope,
        rate_from_typed_opensearch_quote(),
        threshold(100_000_000),
    );
    assert(recovered.classification == Classification::Priced { monthly_savings: 233_600_000 });
    assert(recovered.guidance == Guidance::Cleanup);
}

fn witness_legacy_hourly_rate_rejected() {
    let legacy = scoped_rate_from_quote_amount(
        dependency(),
        42,
        RateUnit::NodeMonth,
        QuoteUsageUnit::Hours,
        10_000_000_000,
        Currency::Usd,
        800_000_000,
    );
    assert(legacy.is_None());
    assert(classify_scoped_optional(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        legacy,
        threshold(100_000_000),
    ) == Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote));
}

fn witness_missing_price_quote_no_economic_claim() {
    assert(classify_scoped_optional(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        None,
        threshold(100_000_000),
    ) == Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote));
}

fn witness_active_counterexample_does_not_match() {
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(0, 5, ControlScope::None),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    ) == Classification::BelowThreshold { cost: 0 });
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        efs_ev(40, 64, ControlScope::None),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotEligible);
}

fn witness_threshold_boundary() {
    assert(threshold_classification(120_000_000, 120_000_000) == Classification::Priced {
        monthly_savings: 120_000_000,
    });
    assert(threshold_classification(119_000_000, 120_000_000) == Classification::BelowThreshold {
        cost: 119_000_000,
    });
    assert(threshold_classification(121_000_000, 120_000_000) == Classification::Priced {
        monthly_savings: 121_000_000,
    });
}

fn witness_protection_blocks_guidance() {
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::Protected),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    ) == Classification::Priced { monthly_savings: 233_600_000 });
    let assessment = assess_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::Protected),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    );
    assert(assessment.classification == Classification::Priced { monthly_savings: 233_600_000 });
    assert(assessment.guidance == Guidance::BlockedByProtection);
}

fn witness_retention_blocks_guidance() {
    let assessment = assess_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::Retention),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    );
    assert(assessment.classification == Classification::Priced { monthly_savings: 233_600_000 });
    assert(assessment.guidance == Guidance::BlockedByProtection);
}

fn witness_invalid_quantity_not_assessed() {
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(6, 5, ControlScope::None),
        opensearch_scope(),
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

fn witness_unit_and_currency_mismatch_not_assessed() {
    let wrong_unit = ScopedRate { unit: RateUnit::MbpsMonth, ..node_rate() };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        wrong_unit,
        threshold(100_000_000),
    ) == Classification::NoEconomicClaim(NoEconomicClaimReason::UnitMismatch));
    let wrong_currency = MoneyThreshold { amount_micros: 100, currency: Currency::Other };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        node_rate(),
        wrong_currency,
    ) == Classification::NotAssessed(NotAssessedReason::CurrencyMismatch));
}

fn witness_missing_subject_and_price_scope_not_assessed() {
    let missing_subject = EvidenceScope {
        dependency: Some(dependency()),
        subject: None,
        deployment_source: AwsSource::OpenSearchDescribeDomains,
        signal_source: AwsSource::CloudWatchGetMetricData,
        signal: SignalKind::OpenSearchSearchTraffic,
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        missing_subject,
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::MissingDeploymentSource));
    let missing_price_scope = ScopedRate { dependency: None, ..node_rate() };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        missing_price_scope,
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::MissingPriceScope));
}

fn witness_source_region_and_threshold_fail_closed() {
    let wrong_source = EvidenceScope { signal_source: AwsSource::Other, ..opensearch_scope() };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        wrong_source,
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::SourceMismatch));
    let cross_region = ScopedRate {
        dependency: Some(DependencyScope { account_id: 123456789012, region: Region::UsWest2 }),
        ..node_rate()
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        cross_region,
        threshold(100_000_000),
    ) == Classification::NoEconomicClaim(NoEconomicClaimReason::ScopeMismatch));
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        node_rate(),
        threshold(-1i128),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidThreshold));
}

fn witness_wrong_or_missing_signal_not_assessed() {
    let wrong_signal = EvidenceScope {
        signal: SignalKind::EfsThroughputUtilization,
        ..opensearch_scope()
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        wrong_signal,
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::SourceMismatch));
    let missing_signal = EvidenceScope { signal: SignalKind::Unspecified, ..opensearch_scope() };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        missing_signal,
        node_rate(),
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::MissingSignalSource));
}

fn witness_policy_table_matches_production_policy_contracts() {
    let opensearch = policy_specification(CheckId::IdleOpenSearchDomain);
    assert(opensearch.check == CheckId::IdleOpenSearchDomain);
    assert(opensearch.eligible_kind == ResourceKind::OpenSearchDomain);
    assert(opensearch.deployment_source == AwsSource::OpenSearchDescribeDomains);
    assert(opensearch.signal_source == AwsSource::CloudWatchGetMetricData);
    assert(opensearch.signal == SignalKind::OpenSearchSearchTraffic);
    assert(opensearch.rate_unit == RateUnit::NodeMonth);
    assert(opensearch.price_service == PriceService::AmazonEs);
    assert(opensearch.quote_usage_unit == QuoteUsageUnit::Hours);
    assert(opensearch.quote_quantity_units == 730);
    assert(opensearch.minimum_lookback_days == 30);
    assert(opensearch.threshold_rule == ThresholdRule::CallerSuppliedNonnegativeUsdMicrosInclusive);
    assert(opensearch.exclusions == ExclusionRule::RejectAnyExcludedWindow);
    assert(opensearch.remediation == RemediationRule::CleanupOnlyWhenUnprotected);

    let efs = policy_specification(CheckId::UnusedEfsThroughput);
    assert(efs.check == CheckId::UnusedEfsThroughput);
    assert(efs.eligible_kind == ResourceKind::EfsFileSystem);
    assert(efs.deployment_source == AwsSource::EfsDescribeFileSystems);
    assert(efs.signal_source == AwsSource::CloudWatchGetMetricData);
    assert(efs.signal == SignalKind::EfsThroughputUtilization);
    assert(efs.rate_unit == RateUnit::MbpsMonth);
    assert(efs.price_service == PriceService::AmazonEfs);
    assert(efs.quote_usage_unit == QuoteUsageUnit::MonthlyThroughput);
    assert(efs.quote_quantity_units == 1);
    assert(efs.minimum_lookback_days == 30);
    assert(efs.threshold_rule == ThresholdRule::CallerSuppliedNonnegativeUsdMicrosInclusive);
    assert(efs.exclusions == ExclusionRule::RejectAnyExcludedWindow);
    assert(efs.remediation == RemediationRule::CleanupOnlyWhenUnprotected);
}

fn witness_negative_price_and_overflow_not_assessed() {
    let negative = ScopedRate { amount_micros: -60, ..node_rate() };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(4, 5, ControlScope::None),
        opensearch_scope(),
        negative,
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidPrice));
    let huge = ScopedRate { amount_micros: i128::MAX, ..node_rate() };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain,
        opensearch_ev(i128::MAX, i128::MAX, ControlScope::None),
        opensearch_scope(),
        huge,
        threshold(100_000_000),
    ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

fn witness_efs_exact_lookback_and_measurement_boundary() {
    let exact = ResourceEvidence {
        signal: PolicySignalEvidence::Efs {
            p95_utilization_percent: Some(20), active_mount_consumers: Some(false),
            minimum_throughput_mbps: Some(24), coverage: Some(SignalCoverage::Complete),
        },
        kind: ResourceKind::EfsFileSystem,
        deployed: DeployedQuantity { nodes: None, provisioned_throughput_mbps: Some(64) },
        measurement: Measurement {
            unused_quantity: Some(40),
            lookback_days: Some(30),
            exclusions_applied: false,
        },
        control: ControlScope::None,
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        exact,
        efs_scope(),
        mbps_rate(),
        threshold(100_000_000),
    ) == Classification::Priced { monthly_savings: 120_000_000 });

    let too_short = ResourceEvidence {
        measurement: Measurement { lookback_days: Some(29), ..exact.measurement },
        ..exact
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        too_short,
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::LookbackTooShort));

    let missing_measurement = ResourceEvidence {
        measurement: Measurement { unused_quantity: None, ..exact.measurement },
        ..exact
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        missing_measurement,
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::MissingMeasurement));

    let excluded = ResourceEvidence {
        measurement: Measurement { exclusions_applied: true, ..exact.measurement },
        ..exact
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        excluded,
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::ExcludedInterval));

    let missing_deployed = ResourceEvidence {
        deployed: DeployedQuantity { nodes: None, provisioned_throughput_mbps: None },
        ..exact
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        missing_deployed,
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::MissingDeployedQuantity));

    let missing_lookback = ResourceEvidence {
        measurement: Measurement { lookback_days: None, ..exact.measurement },
        ..exact
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        missing_lookback,
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::MissingLookback));

    let negative_measurement = ResourceEvidence {
        measurement: Measurement { unused_quantity: Some(-1), ..exact.measurement },
        ..exact
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        negative_measurement,
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));

    let negative_without_deployed = ResourceEvidence {
        deployed: DeployedQuantity { nodes: None, provisioned_throughput_mbps: None },
        measurement: Measurement { unused_quantity: Some(-1), ..exact.measurement },
        ..exact
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        negative_without_deployed,
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::MissingDeployedQuantity));

    let over_bound_measurement = ResourceEvidence {
        measurement: Measurement { unused_quantity: Some(65), ..exact.measurement },
        ..exact
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        over_bound_measurement,
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));

    assert(classify_scoped(
        CheckId::UnusedEfsThroughput,
        efs_ev(0, 64, ControlScope::None),
        efs_scope(),
        mbps_rate(),
        threshold(0),
    ) == Classification::BelowThreshold { cost: 0 });
}

fn witness_policy_signal_thresholds_and_exclusions() {
    let opensearch = opensearch_ev(4, 5, ControlScope::None);
    let standby = ResourceEvidence {
        signal: PolicySignalEvidence::OpenSearch {
            request_count: Some(0), standby: Some(true), search_index_retention: Some(false),
            coverage: Some(SignalCoverage::Complete),
        },
        ..opensearch
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain, standby, opensearch_scope(), node_rate(), threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::PolicyExclusion));

    let traffic = ResourceEvidence {
        signal: PolicySignalEvidence::OpenSearch {
            request_count: Some(1), standby: Some(false), search_index_retention: Some(false),
            coverage: Some(SignalCoverage::Complete),
        },
        ..opensearch
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain, traffic, opensearch_scope(), node_rate(), threshold(0),
    ) == Classification::NoFinding(NoFindingReason::PredicateFalse { observed: 1, threshold: 0 }));

    let incomplete_opensearch = ResourceEvidence {
        signal: PolicySignalEvidence::OpenSearch {
            request_count: None, standby: None, search_index_retention: None,
            coverage: Some(SignalCoverage::Incomplete),
        },
        ..opensearch
    };
    assert(classify_scoped(
        CheckId::IdleOpenSearchDomain, incomplete_opensearch, opensearch_scope(), node_rate(), threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::IncompleteSignalCoverage));

    let busy_efs = ResourceEvidence {
        signal: PolicySignalEvidence::Efs {
            p95_utilization_percent: Some(21), active_mount_consumers: Some(false),
            minimum_throughput_mbps: Some(24), coverage: Some(SignalCoverage::Complete),
        },
        ..efs_ev(40, 64, ControlScope::None)
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput, busy_efs, efs_scope(), mbps_rate(), threshold(0),
    ) == Classification::NoFinding(NoFindingReason::PredicateFalse { observed: 21, threshold: 20 }));

    let floor_exceeds_unused = ResourceEvidence {
        signal: PolicySignalEvidence::Efs {
            p95_utilization_percent: Some(20), active_mount_consumers: Some(false),
            minimum_throughput_mbps: Some(40), coverage: Some(SignalCoverage::Complete),
        },
        ..efs_ev(40, 64, ControlScope::None)
    };
    assert(classify_scoped(
        CheckId::UnusedEfsThroughput, floor_exceeds_unused, efs_scope(), mbps_rate(), threshold(0),
    ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
}

fn main() {
}

} // verus!
