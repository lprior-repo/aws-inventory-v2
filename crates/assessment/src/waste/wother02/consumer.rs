use super::{
    AwsSource, CheckId, Classification, Currency, DependencyScope, EvidenceScope, Guidance,
    MoneyThreshold, NotAssessedReason, QuoteUsageUnit, RateUnit, Region, ResourceEvidence,
    ScopedRate, SignalKind, assess_scoped_optional, policy_guidance_for,
    scoped_rate_from_quote_amount,
};
use crate::prices::{
    p01::{Currency as PriceCurrency, DecimalScaled, MONEY_SCALE, PriceDate, Unit, UsageQuantity},
    p02::{PriceIndex, PriceInstant},
    quote::{ItemPricingError, ItemRateQuery, RateCandidate, price_item_quantity},
};
use inventory_fleet_core::Partition;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyId {
    IdleOpenSearchDomain,
    UnusedEfsThroughput,
}

impl PolicyId {
    #[must_use]
    pub const fn check(self) -> CheckId {
        match self {
            Self::IdleOpenSearchDomain => CheckId::IdleOpenSearchDomain,
            Self::UnusedEfsThroughput => CheckId::UnusedEfsThroughput,
        }
    }

    #[must_use]
    pub const fn specification(self) -> super::PolicySpecification {
        super::policy_specification(self.check())
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.check().as_str()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopedEvidence {
    pub dependency: Option<DependencyScope>,
    pub subject: Option<u64>,
    pub deployment_source: AwsSource,
    pub signal_source: AwsSource,
    pub signal: SignalKind,
    pub evidence: ResourceEvidence,
    pub rate: Option<ScopedRate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsumerResult {
    pub policy_id: &'static str,
    pub account_id: Option<u64>,
    pub region: Option<Region>,
    pub subject: Option<u64>,
    pub classification: Classification,
    pub guidance: Guidance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyQuote {
    pub rate: ScopedRate,
    pub source_date: PriceDate,
    pub evaluated_at: PriceInstant,
    pub effective_date: PriceDate,
    pub source_sha256: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteFailure {
    UnsupportedCurrency,
    ScopeMismatch,
    InvalidDate,
    Pricing(ItemPricingError),
    InexactMicros,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuoteEvaluation {
    pub result: ConsumerResult,
    pub quote: Option<PolicyQuote>,
    pub quote_failure: Option<QuoteFailure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuoteRequest<'a> {
    pub observation: ScopedEvidence,
    pub query: ItemRateQuery<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyPriceSelection<'a> {
    pub candidates: &'a [RateCandidate<'a>],
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
    pub term_type: &'a str,
    pub at: PriceInstant,
    pub tier: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportEntry {
    pub result: ConsumerResult,
    pub quote: Option<PolicyQuote>,
    pub quote_failure: Option<QuoteFailure>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyReport {
    pub policy_id: &'static str,
    pub entries: Vec<ReportEntry>,
}

fn evidence_scope(observation: &ScopedEvidence) -> EvidenceScope {
    EvidenceScope {
        dependency: observation.dependency,
        subject: observation.subject,
        deployment_source: observation.deployment_source,
        signal_source: observation.signal_source,
        signal: observation.signal,
    }
}

#[must_use]
pub fn resolve_price(
    policy: PolicyId,
    observation: ScopedEvidence,
    threshold: MoneyThreshold,
) -> Classification {
    assess_scoped_optional(
        policy.check(),
        observation.evidence,
        evidence_scope(&observation),
        observation.rate,
        threshold,
    )
    .classification
}

pub fn resolve_policy_quote(
    policy: PolicyId,
    dependency: Option<DependencyScope>,
    subject: Option<u64>,
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
) -> Result<PolicyQuote, QuoteFailure> {
    let specification = policy.specification();
    let unit = match specification.quote_usage_unit {
        QuoteUsageUnit::Hours => Unit::Hours,
        QuoteUsageUnit::MonthlyThroughput => Unit::MonthlyThroughput,
    };
    let quantity_units = specification.quote_quantity_units;
    let quote_usage_unit = specification.quote_usage_unit;
    let rate_unit = specification.rate_unit;
    let service_code = specification.price_service.code();
    let Some(present_subject) = subject.filter(|present_subject_2| *present_subject_2 > 0) else {
        return Err(QuoteFailure::ScopeMismatch);
    };
    let Some(present_dependency) = dependency.filter(|scope| {
        scope.account_id > 0
            && query.partition == index.partition()
            && query.region == index.region()
            && query.service_code == service_code
            && query.region.as_str()
                == match scope.region {
                    Region::UsEast1 => "us-east-1",
                    Region::UsWest2 => "us-west-2",
                    Region::Unspecified => "",
                }
    }) else {
        return Err(QuoteFailure::ScopeMismatch);
    };
    if query.currency != PriceCurrency::USD {
        return Err(QuoteFailure::UnsupportedCurrency);
    }
    if index.source_date() > query.at.date() {
        return Err(QuoteFailure::InvalidDate);
    }
    let scaled_quantity = quantity_units
        .checked_mul(10i128.pow(MONEY_SCALE))
        .ok_or(QuoteFailure::InexactMicros)?;
    let quantity = UsageQuantity::new(unit, DecimalScaled::from_scaled(scaled_quantity))
        .map_err(|error| QuoteFailure::Pricing(ItemPricingError::Calculation(error)))?;
    let priced = price_item_quantity(index, query, quantity).map_err(QuoteFailure::Pricing)?;
    let money = priced.priced().amount();
    if money.currency() != PriceCurrency::USD {
        return Err(QuoteFailure::UnsupportedCurrency);
    }
    let scaled_amount = money.scaled_units();
    let effective_date = priced.priced().rate_date();
    if effective_date > query.at.date() {
        return Err(QuoteFailure::InvalidDate);
    }
    let rate = scoped_rate_from_quote_amount(
        present_dependency,
        present_subject,
        rate_unit,
        quote_usage_unit,
        scaled_quantity,
        Currency::Usd,
        scaled_amount,
    )
    .ok_or(QuoteFailure::InexactMicros)?;
    Ok(PolicyQuote {
        rate,
        source_date: index.source_date(),
        evaluated_at: query.at,
        effective_date,
        source_sha256: *index.source_sha256(),
    })
}

#[must_use]
pub fn evaluate_with_quote(
    policy: PolicyId,
    mut observation: ScopedEvidence,
    threshold: MoneyThreshold,
    index: &PriceIndex,
    query: ItemRateQuery<'_>,
) -> QuoteEvaluation {
    let (quote, quote_failure) = match resolve_policy_quote(
        policy,
        observation.dependency,
        observation.subject,
        index,
        query,
    ) {
        Ok(quote) => {
            observation.rate = Some(quote.rate);
            (Some(quote), None)
        }
        Err(error) => {
            observation.rate = None;
            (None, Some(error))
        }
    };
    QuoteEvaluation {
        result: evaluate(policy, observation, threshold),
        quote,
        quote_failure,
    }
}

#[must_use]
pub fn evaluate(
    policy: PolicyId,
    observation: ScopedEvidence,
    threshold: MoneyThreshold,
) -> ConsumerResult {
    let classification = resolve_price(policy, observation, threshold);
    ConsumerResult {
        policy_id: policy.as_str(),
        account_id: observation.dependency.map(|scope| scope.account_id),
        region: observation.dependency.map(|scope| scope.region),
        subject: observation.subject,
        classification,
        guidance: policy_guidance_for(policy.check(), observation.evidence.control, classification),
    }
}

#[must_use]
pub fn evaluate_batch(
    policy: PolicyId,
    observations: &[ScopedEvidence],
    threshold: MoneyThreshold,
) -> Vec<ConsumerResult> {
    let mut seen: Vec<&ScopedEvidence> = Vec::new();
    let mut positions: HashMap<IdentityKey, usize> = HashMap::new();
    let mut results: Vec<ConsumerResult> = Vec::new();
    for observation in observations {
        let identity = batch_identity(observation);
        let Some(&index) = positions.get(&identity) else {
            positions.insert(identity, seen.len());
            seen.push(observation);
            results.push(evaluate(policy, *observation, threshold));
            continue;
        };
        reconcile_batch_duplicate(observation, index, &mut seen, &mut results);
    }
    results
}

fn reconcile_batch_duplicate<'a>(
    observation: &'a ScopedEvidence,
    index: usize,
    seen: &mut Vec<&'a ScopedEvidence>,
    results: &mut [ConsumerResult],
) {
    let (Some(prior), Some(result)) = (seen.get_mut(index), results.get_mut(index)) else {
        return;
    };
    if *prior == observation {
        return;
    }
    result.classification = Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
    result.guidance = Guidance::NotRecommended;
    *prior = observation;
}

#[must_use]
pub fn evaluate_observations(
    policy: PolicyId,
    observations: &[ScopedEvidence],
    threshold: MoneyThreshold,
    index: &PriceIndex,
    selection: PolicyPriceSelection<'_>,
) -> PolicyReport {
    let mut report = ReportBuilder::new();
    let service_code = policy.specification().price_service.code();
    let dimensions = [
        ("regionCode", index.region().as_str()),
        ("servicecode", service_code),
    ];
    for observation in observations {
        let query = ItemRateQuery {
            partition: Partition::Aws,
            region: index.region(),
            service_code,
            dimensions: &dimensions,
            candidates: selection.candidates,
            term_attributes: selection.term_attributes,
            applicable_to: selection.applicable_to,
            term_type: selection.term_type,
            currency: PriceCurrency::USD,
            at: selection.at,
            tier: selection.tier,
        };
        report.append(observation, &query, || {
            evaluate_with_quote(policy, *observation, threshold, index, query)
        });
    }
    PolicyReport {
        policy_id: policy.as_str(),
        entries: report.entries,
    }
}

#[must_use]
pub fn evaluate_report(
    policy: PolicyId,
    requests: &[QuoteRequest<'_>],
    threshold: MoneyThreshold,
    index: &PriceIndex,
) -> PolicyReport {
    let mut report = ReportBuilder::new();
    for request in requests {
        report.append(&request.observation, &request.query, || {
            evaluate_with_quote(policy, request.observation, threshold, index, request.query)
        });
    }
    PolicyReport {
        policy_id: policy.as_str(),
        entries: report.entries,
    }
}

struct ReportBuilder<'obs, 'query> {
    entries: Vec<ReportEntry>,
    seen: Vec<(&'obs ScopedEvidence, ItemRateQuery<'query>, bool)>,
    positions: HashMap<IdentityKey, usize>,
}

impl<'obs, 'query> ReportBuilder<'obs, 'query> {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            seen: Vec::new(),
            positions: HashMap::new(),
        }
    }

    fn append(
        &mut self,
        observation: &'obs ScopedEvidence,
        query: &ItemRateQuery<'query>,
        evaluate: impl FnOnce() -> QuoteEvaluation,
    ) {
        let Self {
            entries,
            seen,
            positions,
        } = self;
        let identity = report_identity(observation);
        if let Some(&position) = identity.as_ref().and_then(|key| positions.get(key)) {
            if let (Some((prior, prior_query, conflicted)), Some(entry)) =
                (seen.get_mut(position), entries.get_mut(position))
                && (*conflicted || *prior != observation || *prior_query != *query)
            {
                *conflicted = true;
                entry.result.classification =
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
                entry.result.guidance = Guidance::NotRecommended;
                entry.quote = None;
                entry.quote_failure = None;
            }
            return;
        }
        let evaluated = evaluate();
        if let Some(present_identity) = identity {
            positions.insert(present_identity, seen.len());
        }
        seen.push((observation, *query, false));
        entries.push(ReportEntry {
            result: evaluated.result,
            quote: evaluated.quote,
            quote_failure: evaluated.quote_failure,
        });
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct IdentityKey {
    account_id: Option<u64>,
    region: Option<u8>,
    subject: Option<u64>,
}

fn region_key(region: Region) -> u8 {
    match region {
        Region::UsEast1 => 0,
        Region::UsWest2 => 1,
        Region::Unspecified => 2,
    }
}

fn batch_identity(observation: &ScopedEvidence) -> IdentityKey {
    IdentityKey {
        account_id: observation.dependency.map(|scope| scope.account_id),
        region: observation.dependency.map(|scope| region_key(scope.region)),
        subject: observation.subject,
    }
}

fn report_identity(observation: &ScopedEvidence) -> Option<IdentityKey> {
    let dependency = observation.dependency?;
    let subject = observation.subject?;
    Some(IdentityKey {
        account_id: Some(dependency.account_id),
        region: Some(region_key(dependency.region)),
        subject: Some(subject),
    })
}

#[must_use]
pub const fn usd_threshold(amount_micros: i128) -> MoneyThreshold {
    MoneyThreshold {
        amount_micros,
        currency: Currency::Usd,
    }
}

#[must_use]
pub const fn scoped_rate(
    dependency: DependencyScope,
    subject: u64,
    unit: RateUnit,
    amount_micros: i128,
) -> ScopedRate {
    ScopedRate {
        dependency: Some(dependency),
        subject: Some(subject),
        currency: Currency::Usd,
        unit,
        amount_micros,
    }
}

#[must_use]
pub const fn dependency(account_id: u64, region: Region) -> DependencyScope {
    DependencyScope { account_id, region }
}

pub const OPENSEARCH_SOURCE: AwsSource = AwsSource::OpenSearchDescribeDomains;
pub const EFS_SOURCE: AwsSource = AwsSource::EfsDescribeFileSystems;
pub const SIGNAL_SOURCE: AwsSource = AwsSource::CloudWatchGetMetricData;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::{
        p02::{PriceInstant, ingest_offer_file},
        quote::{ItemRateError, RateCandidate, UnpricedReason},
    };
    use crate::waste::wother02::{
        ControlScope, DeployedQuantity, Measurement, NoEconomicClaimReason, NoFindingReason,
        PolicySignalEvidence, ResourceKind, SignalCoverage,
    };
    use inventory_core::inventory::Region as PriceRegion;
    use inventory_fleet_core::Partition;
    use proptest::prelude::*;
    use proptest::test_runner::{Config as ProptestConfig, RngSeed, TestRunner};
    use serde_json::json;

    const ACCOUNT: u64 = 123456789012;
    const SUBJECT: u64 = 42;
    const SCOPE: DependencyScope = DependencyScope {
        account_id: ACCOUNT,
        region: Region::UsEast1,
    };

    type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

    fn report_entry(report: &PolicyReport) -> TestResult<&ReportEntry> {
        match report.entries.as_slice() {
            [entry] => Ok(entry),
            entries => Err(format!("expected one report entry, got {}", entries.len()).into()),
        }
    }

    fn test_result<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> TestResult<T> {
        result.map_err(|error| format!("{context}: {error:?}").into())
    }

    fn test_option<T>(value: Option<T>, context: &str) -> TestResult<T> {
        value.ok_or_else(|| context.to_owned().into())
    }

    fn measurement(unused: Option<i128>, days: i128) -> Measurement {
        Measurement {
            unused_quantity: unused,
            lookback_days: Some(days),
            exclusions_applied: false,
        }
    }

    fn opensearch() -> ScopedEvidence {
        let rate = scoped_rate(SCOPE, SUBJECT, RateUnit::NodeMonth, 58_400_000);
        ScopedEvidence {
            dependency: Some(SCOPE),
            subject: Some(SUBJECT),
            deployment_source: OPENSEARCH_SOURCE,
            signal_source: SIGNAL_SOURCE,
            signal: SignalKind::OpenSearchSearchTraffic,
            evidence: ResourceEvidence {
                kind: ResourceKind::OpenSearchDomain,
                signal: PolicySignalEvidence::OpenSearch {
                    request_count: Some(0),
                    standby: Some(false),
                    search_index_retention: Some(false),
                    coverage: Some(SignalCoverage::Complete),
                },
                deployed: DeployedQuantity {
                    nodes: Some(5),
                    provisioned_throughput_mbps: None,
                },
                measurement: measurement(Some(4), 45),
                control: ControlScope::None,
            },
            rate: Some(rate),
        }
    }

    fn efs() -> ScopedEvidence {
        let rate = scoped_rate(SCOPE, SUBJECT, RateUnit::MbpsMonth, 3_000_000);
        ScopedEvidence {
            dependency: Some(SCOPE),
            subject: Some(SUBJECT),
            deployment_source: EFS_SOURCE,
            signal_source: SIGNAL_SOURCE,
            signal: SignalKind::EfsThroughputUtilization,
            evidence: ResourceEvidence {
                kind: ResourceKind::EfsFileSystem,
                signal: PolicySignalEvidence::Efs {
                    p95_utilization_percent: Some(20),
                    active_mount_consumers: Some(false),
                    minimum_throughput_mbps: Some(0),
                    coverage: Some(SignalCoverage::Complete),
                },
                deployed: DeployedQuantity {
                    nodes: None,
                    provisioned_throughput_mbps: Some(64),
                },
                measurement: measurement(Some(40), 45),
                control: ControlScope::None,
            },
            rate: Some(rate),
        }
    }

    fn deployed_cases() -> [(PolicyId, ScopedEvidence, i128); 2] {
        [
            (PolicyId::IdleOpenSearchDomain, opensearch(), 233_600_000),
            (PolicyId::UnusedEfsThroughput, efs(), 120_000_000),
        ]
    }

    fn price_index() -> TestResult<PriceIndex> {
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
                        "description": "fixture rate",
                        "unit": unit,
                        "beginRange": "0",
                        "endRange": "Inf",
                        "appliesTo": [],
                        "pricePerUnit": {"USD": amount}
                    }
                }
            })
        };
        let bytes = test_result(
            serde_json::to_vec(&json!({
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
            })),
            "fixture JSON serializes",
        )?;
        let region = test_result(PriceRegion::parse("us-east-1"), "region")?;
        test_result(
            ingest_offer_file(Partition::Aws, region, &bytes),
            "fixture price index ingests",
        )
    }

    fn report_for_deployed_case(
        policy: PolicyId,
        observation: ScopedEvidence,
        threshold: MoneyThreshold,
        index: &PriceIndex,
    ) -> TestResult<PolicyReport> {
        let (sku, dimension) = match policy {
            PolicyId::IdleOpenSearchDomain => ("OS-SKU", "OS-SKU.ondemand.OS-hourly"),
            PolicyId::UnusedEfsThroughput => ("EFS-SKU", "EFS-SKU.ondemand.EFS-throughput"),
        };
        let candidates = [RateCandidate {
            sku,
            dimension_code: dimension,
        }];
        let term_attributes = [("operation", "")];
        Ok(evaluate_observations(
            policy,
            &[observation],
            threshold,
            index,
            PolicyPriceSelection {
                candidates: &candidates,
                term_attributes: &term_attributes,
                applicable_to: &[],
                term_type: "OnDemand",
                at: test_result(PriceInstant::parse("2026-12-20"), "date")?,
                tier: 0,
            },
        ))
    }

    fn quote_evaluation(
        policy: PolicyId,
        observation: ScopedEvidence,
        threshold: MoneyThreshold,
        index: &PriceIndex,
        sku: &str,
        dimension: &str,
        currency: PriceCurrency,
    ) -> TestResult<QuoteEvaluation> {
        let service_code = match policy {
            PolicyId::IdleOpenSearchDomain => "AmazonES",
            PolicyId::UnusedEfsThroughput => "AmazonEFS",
        };
        let region = test_result(PriceRegion::parse("us-east-1"), "region")?;
        let dimensions = [
            ("regionCode", region.as_str()),
            ("servicecode", service_code),
        ];
        let candidates = [RateCandidate {
            sku,
            dimension_code: dimension,
        }];
        let term_attributes = [("operation", "")];
        let query = ItemRateQuery {
            partition: Partition::Aws,
            region: &region,
            service_code,
            dimensions: &dimensions,
            candidates: &candidates,
            term_attributes: &term_attributes,
            applicable_to: &[],
            term_type: "OnDemand",
            currency,
            at: test_result(PriceInstant::parse("2026-12-20"), "date")?,
            tier: 0,
        };
        Ok(evaluate_with_quote(
            policy,
            observation,
            threshold,
            index,
            query,
        ))
    }

    #[test]
    fn dated_typed_quotes_bridge_to_scoped_monthly_rates_and_recover_after_miss() -> TestResult<()>
    {
        let index = price_index()?;
        let threshold = usd_threshold(100_000_000);
        for (policy, observation, expected_cost) in deployed_cases() {
            let (sku, dimension, expected_rate, expected_effective) = match policy {
                PolicyId::IdleOpenSearchDomain => (
                    "OS-SKU",
                    "OS-SKU.ondemand.OS-hourly",
                    58_400_000,
                    test_result(PriceDate::parse("2026-12-01"), "date")?,
                ),
                PolicyId::UnusedEfsThroughput => (
                    "EFS-SKU",
                    "EFS-SKU.ondemand.EFS-throughput",
                    3_000_000,
                    test_result(PriceDate::parse("2026-12-01"), "date")?,
                ),
            };
            let missed = quote_evaluation(
                policy,
                observation,
                threshold,
                &index,
                "missing-sku",
                dimension,
                PriceCurrency::USD,
            )?;
            assert_eq!(missed.quote, None);
            assert!(missed.quote_failure.is_some());
            assert_eq!(
                missed.result.classification,
                Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
            );
            assert_eq!(missed.result.guidance, Guidance::NotRecommended);

            let recovered = quote_evaluation(
                policy,
                observation,
                threshold,
                &index,
                sku,
                dimension,
                PriceCurrency::USD,
            )?;
            let quote = test_option(recovered.quote, "dated quote resolves")?;
            assert_eq!(quote.rate.amount_micros, expected_rate);
            assert_eq!(quote.rate.currency, Currency::Usd);
            assert_eq!(
                quote.source_date,
                test_result(PriceDate::parse("2026-12-02"), "source date")?
            );
            assert_eq!(
                quote.evaluated_at,
                test_result(PriceInstant::parse("2026-12-20"), "date")?
            );
            assert_eq!(quote.effective_date, expected_effective);
            assert_ne!(quote.source_sha256, [0; 32]);
            assert_eq!(recovered.quote_failure, None);
            assert_eq!(
                recovered.result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert_eq!(recovered.result.guidance, Guidance::Cleanup);
        }
        Ok(())
    }

    #[test]
    fn typed_quote_rejects_scope_and_date_mismatches() -> TestResult<()> {
        let index = price_index()?;
        let region = test_result(PriceRegion::parse("us-east-1"), "region")?;
        let dimensions = [("regionCode", region.as_str()), ("servicecode", "AmazonES")];
        let candidates = [RateCandidate {
            sku: "OS-SKU",
            dimension_code: "OS-SKU.ondemand.OS-hourly",
        }];
        let term_attributes = [("operation", "")];
        let query = ItemRateQuery {
            partition: Partition::Aws,
            region: &region,
            service_code: "AmazonES",
            dimensions: &dimensions,
            candidates: &candidates,
            term_attributes: &term_attributes,
            applicable_to: &[],
            term_type: "OnDemand",
            currency: PriceCurrency::USD,
            at: test_result(PriceInstant::parse("2026-12-20"), "date")?,
            tier: 0,
        };

        let cross_region = DependencyScope {
            account_id: ACCOUNT,
            region: Region::UsWest2,
        };
        assert_eq!(
            resolve_policy_quote(
                PolicyId::IdleOpenSearchDomain,
                Some(cross_region),
                Some(SUBJECT),
                &index,
                query,
            ),
            Err(QuoteFailure::ScopeMismatch),
        );

        let wrong_service = ItemRateQuery {
            service_code: "AmazonEFS",
            ..query
        };
        assert_eq!(
            resolve_policy_quote(
                PolicyId::IdleOpenSearchDomain,
                Some(SCOPE),
                Some(SUBJECT),
                &index,
                wrong_service,
            ),
            Err(QuoteFailure::ScopeMismatch),
        );

        let future_source = ItemRateQuery {
            at: test_result(PriceInstant::parse("2026-12-01"), "date")?,
            ..query
        };
        assert_eq!(
            resolve_policy_quote(
                PolicyId::IdleOpenSearchDomain,
                Some(SCOPE),
                Some(SUBJECT),
                &index,
                future_source,
            ),
            Err(QuoteFailure::InvalidDate),
        );
        Ok(())
    }
    #[test]
    fn typed_quote_rejects_non_usd_and_non_exact_micros() -> TestResult<()> {
        let index = price_index()?;
        let eur = quote_evaluation(
            PolicyId::UnusedEfsThroughput,
            efs(),
            usd_threshold(0),
            &index,
            "EFS-SKU",
            "EFS-SKU.ondemand.EFS-throughput",
            PriceCurrency::EUR,
        )?;
        assert_eq!(eur.quote, None);
        assert_eq!(eur.quote_failure, Some(QuoteFailure::UnsupportedCurrency));
        assert_eq!(
            eur.result.classification,
            Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
        );

        let inexact_bytes = serde_json::to_vec(&json!({
            "formatVersion": "v1.0", "publicationDate": "2026-12-02T00:00:00Z",
            "products": {"EFS-SKU": {"sku": "EFS-SKU", "attributes": {
                "regionCode": "us-east-1", "servicecode": "AmazonEFS"
            }}},
            "terms": {"OnDemand": {"EFS-SKU": {"EFS-SKU.ondemand": {
                "sku": "EFS-SKU", "offerTermCode": "ondemand", "effectiveDate": "2026-12-01",
                "termAttributes": {"operation": ""}, "priceDimensions": {"EFS-SKU.ondemand.EFS-throughput": {
                    "rateCode": "EFS-SKU.ondemand.EFS-throughput", "description": "inexact", "unit": "MBps-Mo",
                    "beginRange": "0", "endRange": "Inf", "appliesTo": [],
                    "pricePerUnit": {"USD": "0.0000000001"}
                }}
            }}}}
        }));
        let resolved_inexact_bytes = test_result(inexact_bytes, "fixture JSON serializes")?;
        let region = test_result(PriceRegion::parse("us-east-1"), "region")?;
        let inexact_index = test_result(
            ingest_offer_file(Partition::Aws, region, &resolved_inexact_bytes),
            "inexact decimal remains valid at price scale",
        )?;
        let inexact = quote_evaluation(
            PolicyId::UnusedEfsThroughput,
            efs(),
            usd_threshold(0),
            &inexact_index,
            "EFS-SKU",
            "EFS-SKU.ondemand.EFS-throughput",
            PriceCurrency::USD,
        )?;
        assert_eq!(inexact.quote, None);
        assert_eq!(inexact.quote_failure, Some(QuoteFailure::InexactMicros));
        assert_eq!(
            inexact.result.classification,
            Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote),
        );
        Ok(())
    }

    #[test]
    fn public_policy_reports_match_independent_bounded_monthly_cost_oracle()
    -> Result<(), std::io::Error> {
        let mut runner = TestRunner::new(ProptestConfig {
            cases: 48,
            rng_seed: RngSeed::Fixed(0xA102_2026),
            ..ProptestConfig::default()
        });
        let cases = (0i128..65, 0i128..200_000_001);
        let index = price_index().map_err(|error| std::io::Error::other(error.to_string()))?;

        let result = runner.run(&cases, |(unused, threshold_micros)| {
            for (policy, mut observation, _) in deployed_cases() {
                let (unit_rate, deployed) = match policy {
                    PolicyId::IdleOpenSearchDomain => (58_400_000i128, 5i128),
                    PolicyId::UnusedEfsThroughput => (3_000_000i128, 64i128),
                };
                let inner_unused = unused.min(deployed);
                observation.evidence.measurement.unused_quantity = Some(inner_unused);
                let threshold = usd_threshold(threshold_micros);
                let report = report_for_deployed_case(policy, observation, threshold, &index)
                    .map_err(|error| {
                        proptest::test_runner::TestCaseError::fail(error.to_string())
                    })?;
                let actual_cost = inner_unused.checked_mul(unit_rate).ok_or_else(|| {
                    proptest::test_runner::TestCaseError::fail(
                        "bounded monthly-cost oracle overflowed",
                    )
                })?;
                let expected = if actual_cost > 0 && actual_cost >= threshold_micros {
                    Classification::Priced {
                        monthly_savings: actual_cost,
                    }
                } else {
                    Classification::BelowThreshold { cost: actual_cost }
                };
                prop_assert_eq!(report.policy_id, policy.as_str());
                let [entry] = report.entries.as_slice() else {
                    return Err(proptest::test_runner::TestCaseError::fail(format!(
                        "expected one policy entry, got {}",
                        report.entries.len()
                    )));
                };
                prop_assert_eq!(entry.result.classification, expected);
                prop_assert_eq!(
                    entry.result.guidance,
                    if matches!(expected, Classification::Priced { .. }) {
                        Guidance::Cleanup
                    } else {
                        Guidance::NotRecommended
                    }
                );
                prop_assert!(entry.quote.is_some());
                prop_assert_eq!(entry.quote_failure, None);
            }
            Ok(())
        });
        result.map_err(|error| {
            std::io::Error::other(format!("bounded consumer property failed: {error}"))
        })?;
        Ok(())
    }

    #[test]
    fn public_report_prices_each_deployed_policy_and_rejects_after_success() -> TestResult<()> {
        let index = price_index()?;
        let threshold = usd_threshold(100_000_000);
        for (policy, observation, cost) in deployed_cases() {
            let valid = report_for_deployed_case(policy, observation, threshold, &index)?;
            assert_eq!(valid.policy_id, policy.as_str());
            assert_eq!(valid.entries.len(), 1);
            assert_eq!(report_entry(&valid)?.result.policy_id, policy.as_str());
            assert_eq!(
                report_entry(&valid)?.result.classification,
                Classification::Priced {
                    monthly_savings: cost
                },
            );
            let quote = test_option(
                report_entry(&valid)?.quote,
                "report carries typed quote provenance",
            )?;
            assert_eq!(quote.rate.dependency, observation.dependency);
            assert_eq!(quote.rate.subject, observation.subject);
            assert_eq!(
                quote.rate.unit,
                match policy {
                    PolicyId::IdleOpenSearchDomain => RateUnit::NodeMonth,
                    PolicyId::UnusedEfsThroughput => RateUnit::MbpsMonth,
                }
            );
            assert_eq!(quote.rate.currency, Currency::Usd);
            assert_eq!(report_entry(&valid)?.quote_failure, None);

            let region = test_result(PriceRegion::parse("us-east-1"), "region")?;
            let specification = policy.specification();
            let dimensions = [
                ("regionCode", region.as_str()),
                ("servicecode", specification.price_service.code()),
            ];
            let dimension_code = match policy {
                PolicyId::IdleOpenSearchDomain => "OS-SKU.ondemand.OS-hourly",
                PolicyId::UnusedEfsThroughput => "EFS-SKU.ondemand.EFS-throughput",
            };
            let candidates = [RateCandidate {
                sku: "missing-sku",
                dimension_code,
            }];
            let term_attributes = [("operation", "")];
            let failed_request = QuoteRequest {
                observation,
                query: ItemRateQuery {
                    partition: Partition::Aws,
                    region: &region,
                    service_code: specification.price_service.code(),
                    dimensions: &dimensions,
                    candidates: &candidates,
                    term_attributes: &term_attributes,
                    applicable_to: &[],
                    term_type: "OnDemand",
                    currency: PriceCurrency::USD,
                    at: test_result(PriceInstant::parse("2026-12-20"), "date")?,
                    tier: 0,
                },
            };
            let failed = evaluate_report(policy, &[failed_request], threshold, &index);
            assert_eq!(failed.entries.len(), 1);
            assert_eq!(report_entry(&failed)?.quote, None);
            assert!(report_entry(&failed)?.quote_failure.is_some());
            assert_eq!(
                report_entry(&failed)?.quote_failure,
                Some(QuoteFailure::Pricing(ItemPricingError::Selection(
                    ItemRateError::Unpriced(UnpricedReason::SkuAbsent)
                ))),
                "the policy-specific missing SKU must reach price selection"
            );
            assert_eq!(
                report_entry(&failed)?.result.classification,
                Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote),
            );
            assert_eq!(
                report_entry(&failed)?.result.guidance,
                Guidance::NotRecommended
            );

            let recovered_candidates = [RateCandidate {
                sku: match policy {
                    PolicyId::IdleOpenSearchDomain => "OS-SKU",
                    PolicyId::UnusedEfsThroughput => "EFS-SKU",
                },
                dimension_code,
            }];
            let recovered_request = QuoteRequest {
                query: ItemRateQuery {
                    candidates: &recovered_candidates,
                    ..failed_request.query
                },
                ..failed_request
            };
            let recovered = evaluate_report(policy, &[recovered_request], threshold, &index);
            assert_eq!(recovered.entries.len(), 1);
            assert_eq!(
                report_entry(&recovered)?.result.classification,
                Classification::Priced {
                    monthly_savings: cost
                }
            );
            assert!(report_entry(&recovered)?.quote.is_some());
            assert_eq!(report_entry(&recovered)?.quote_failure, None);

            assert_eq!(
                report_entry(&valid)?.result.classification,
                Classification::Priced {
                    monthly_savings: cost
                }
            );
        }
        Ok(())
    }

    #[test]
    fn production_observation_adapter_rejects_after_success_and_recovers() -> TestResult<()> {
        let index = price_index()?;
        let threshold = usd_threshold(100_000_000);
        for (policy, observation, expected_cost) in deployed_cases() {
            let (sku, dimension) = match policy {
                PolicyId::IdleOpenSearchDomain => ("OS-SKU", "OS-SKU.ondemand.OS-hourly"),
                PolicyId::UnusedEfsThroughput => ("EFS-SKU", "EFS-SKU.ondemand.EFS-throughput"),
            };
            let candidates = [RateCandidate {
                sku,
                dimension_code: dimension,
            }];
            let term_attributes = [("operation", "")];
            let selection = PolicyPriceSelection {
                candidates: &candidates,
                term_attributes: &term_attributes,
                applicable_to: &[],
                term_type: "OnDemand",
                at: test_result(PriceInstant::parse("2026-12-20"), "date")?,
                tier: 0,
            };

            let successful =
                evaluate_observations(policy, &[observation], threshold, &index, selection);
            assert_eq!(
                report_entry(&successful)?.result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert!(report_entry(&successful)?.quote.is_some());

            let missing_candidates = [RateCandidate {
                sku: "missing-sku",
                dimension_code: dimension,
            }];
            let failed_selection = PolicyPriceSelection {
                candidates: &missing_candidates,
                ..selection
            };
            let rejected =
                evaluate_observations(policy, &[observation], threshold, &index, failed_selection);
            assert_eq!(report_entry(&rejected)?.quote, None);
            assert!(report_entry(&rejected)?.quote_failure.is_some());
            assert_eq!(
                report_entry(&rejected)?.result.classification,
                Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
            );
            assert_eq!(
                report_entry(&rejected)?.result.guidance,
                Guidance::NotRecommended
            );

            let recovered =
                evaluate_observations(policy, &[observation], threshold, &index, selection);
            assert_eq!(
                report_entry(&recovered)?.result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert!(report_entry(&recovered)?.quote.is_some());
        }
        Ok(())
    }

    #[test]
    fn public_report_deduplicates_identical_identity_and_suppresses_conflict() -> TestResult<()> {
        let index = price_index()?;
        let threshold = usd_threshold(100_000_000);
        for (policy, observation, expected_cost) in deployed_cases() {
            let (sku, dimension) = match policy {
                PolicyId::IdleOpenSearchDomain => ("OS-SKU", "OS-SKU.ondemand.OS-hourly"),
                PolicyId::UnusedEfsThroughput => ("EFS-SKU", "EFS-SKU.ondemand.EFS-throughput"),
            };
            let candidates = [RateCandidate {
                sku,
                dimension_code: dimension,
            }];
            let term_attributes = [("operation", "")];
            let observations = [observation, observation];
            let selection = PolicyPriceSelection {
                candidates: &candidates,
                term_attributes: &term_attributes,
                applicable_to: &[],
                term_type: "OnDemand",
                at: test_result(PriceInstant::parse("2026-12-20"), "date")?,
                tier: 0,
            };
            let duplicate =
                evaluate_observations(policy, &observations, threshold, &index, selection);
            assert_eq!(duplicate.entries.len(), 1);
            assert_eq!(
                report_entry(&duplicate)?.result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert!(report_entry(&duplicate)?.quote.is_some());

            let mut conflicting_observation = observation;
            conflicting_observation.evidence.measurement.unused_quantity = Some(3);
            let conflicting_observations = [observation, conflicting_observation];
            let conflict = evaluate_observations(
                policy,
                &conflicting_observations,
                threshold,
                &index,
                selection,
            );
            assert_eq!(conflict.entries.len(), 1);
            assert_eq!(report_entry(&conflict)?.quote, None);
            assert_eq!(report_entry(&conflict)?.quote_failure, None);
            assert_eq!(
                report_entry(&conflict)?.result.classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            );
            assert_eq!(
                report_entry(&conflict)?.result.guidance,
                Guidance::NotRecommended
            );

            let recovered =
                evaluate_observations(policy, &[observation], threshold, &index, selection);
            assert_eq!(recovered.entries.len(), 1);
            assert_eq!(
                report_entry(&recovered)?.result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert!(report_entry(&recovered)?.quote.is_some());

            let service_code = match policy {
                PolicyId::IdleOpenSearchDomain => "AmazonES",
                PolicyId::UnusedEfsThroughput => "AmazonEFS",
            };
            let region = test_result(PriceRegion::parse("us-east-1"), "region")?;
            let dimensions = [
                ("regionCode", region.as_str()),
                ("servicecode", service_code),
            ];
            let request = QuoteRequest {
                observation,
                query: ItemRateQuery {
                    partition: Partition::Aws,
                    region: &region,
                    service_code,
                    dimensions: &dimensions,
                    candidates: &candidates,
                    term_attributes: &term_attributes,
                    applicable_to: &[],
                    term_type: "OnDemand",
                    currency: PriceCurrency::USD,
                    at: selection.at,
                    tier: selection.tier,
                },
            };
            let duplicate_report = evaluate_report(policy, &[request, request], threshold, &index);
            assert_eq!(duplicate_report.entries.len(), 1);
            assert_eq!(
                report_entry(&duplicate_report)?.result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert!(report_entry(&duplicate_report)?.quote.is_some());

            let missing_candidates = [RateCandidate {
                sku: "missing-sku",
                dimension_code: dimension,
            }];
            let failed_request = QuoteRequest {
                query: ItemRateQuery {
                    candidates: &missing_candidates,
                    ..request.query
                },
                ..request
            };
            for mixed_requests in [[failed_request, request], [request, failed_request]] {
                let mixed = evaluate_report(policy, &mixed_requests, threshold, &index);
                assert_eq!(mixed.entries.len(), 1);
                assert_eq!(report_entry(&mixed)?.quote, None);
                assert_eq!(report_entry(&mixed)?.quote_failure, None);
                assert_eq!(
                    report_entry(&mixed)?.result.classification,
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
                );
                assert_eq!(
                    report_entry(&mixed)?.result.guidance,
                    Guidance::NotRecommended
                );
            }

            let next_conflicting_observation = ScopedEvidence {
                evidence: ResourceEvidence {
                    measurement: Measurement {
                        unused_quantity: Some(3),
                        ..observation.evidence.measurement
                    },
                    ..observation.evidence
                },
                ..observation
            };
            let conflict_request = QuoteRequest {
                observation: next_conflicting_observation,
                ..request
            };
            let conflict_report =
                evaluate_report(policy, &[request, conflict_request], threshold, &index);
            assert_eq!(conflict_report.entries.len(), 1);
            assert_eq!(report_entry(&conflict_report)?.quote, None);
            assert_eq!(report_entry(&conflict_report)?.quote_failure, None);
            assert_eq!(
                report_entry(&conflict_report)?.result.classification,
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            );
            assert_eq!(
                report_entry(&conflict_report)?.result.guidance,
                Guidance::NotRecommended
            );
            let recovered_report = evaluate_report(policy, &[request], threshold, &index);
            assert_eq!(recovered_report.entries.len(), 1);
            assert_eq!(
                report_entry(&recovered_report)?.result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert!(report_entry(&recovered_report)?.quote.is_some());
        }
        Ok(())
    }

    #[test]
    fn each_id_isolates_its_deployed_example() {
        for (policy, observation, expected_cost) in deployed_cases() {
            let result = evaluate(policy, observation, usd_threshold(100_000_000));
            assert_eq!(result.policy_id, policy.as_str());
            assert_eq!(result.account_id, Some(ACCOUNT));
            assert_eq!(result.region, Some(Region::UsEast1));
            assert_eq!(result.subject, Some(SUBJECT));
            assert_eq!(
                result.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
            assert_eq!(result.guidance, Guidance::Cleanup);

            let mut unpriced = observation;
            unpriced.rate = None;
            let unpriced_result = evaluate(policy, unpriced, usd_threshold(0));
            assert_eq!(unpriced_result.policy_id, policy.as_str());
            assert_eq!(
                unpriced_result.classification,
                Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
            );
            assert_eq!(unpriced_result.guidance, Guidance::NotRecommended);

            let other_policy = match policy {
                PolicyId::IdleOpenSearchDomain => PolicyId::UnusedEfsThroughput,
                PolicyId::UnusedEfsThroughput => PolicyId::IdleOpenSearchDomain,
            };
            let wrong_id = evaluate(other_policy, observation, usd_threshold(0));
            assert_eq!(wrong_id.policy_id, other_policy.as_str());
            assert_eq!(wrong_id.classification, Classification::NotEligible);
            assert_eq!(wrong_id.guidance, Guidance::NotRecommended);
        }
    }

    #[test]
    fn rejected_case_after_valid_case_has_no_stale_success() {
        for (policy, observation, expected_cost) in deployed_cases() {
            let threshold = usd_threshold(100_000_000);
            let valid = evaluate(policy, observation, threshold);
            assert_eq!(
                valid.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );

            let mut missing_field = observation;
            missing_field.evidence.measurement.unused_quantity = None;
            let mut missing_interval = observation;
            missing_interval.evidence.measurement.lookback_days = None;
            let mut missing_scope = observation;
            missing_scope.dependency = None;
            let rejections = [
                (missing_field, NotAssessedReason::MissingMeasurement),
                (missing_interval, NotAssessedReason::MissingLookback),
                (missing_scope, NotAssessedReason::MissingDeploymentSource),
            ];

            for (rejected_observation, reason) in rejections {
                let rejected = evaluate(policy, rejected_observation, threshold);
                assert_eq!(rejected.policy_id, policy.as_str());
                assert_eq!(rejected.classification, Classification::NotAssessed(reason));
                assert_eq!(rejected.guidance, Guidance::NotRecommended);
                assert_eq!(evaluate(policy, observation, threshold), valid);
            }
        }
    }

    #[test]
    fn active_counterexample_does_not_match() {
        for (policy, observation, expected_cost) in deployed_cases() {
            let threshold = usd_threshold(100_000_000);
            let valid = evaluate(policy, observation, threshold);
            let mut active = observation;
            active.evidence.measurement.unused_quantity = Some(0);
            let result = evaluate(policy, active, threshold);
            assert_eq!(result.policy_id, policy.as_str());
            assert_eq!(
                result.classification,
                Classification::BelowThreshold { cost: 0 }
            );
            assert_eq!(result.guidance, Guidance::NotRecommended);
            assert_eq!(evaluate(policy, observation, threshold), valid);

            let wrong_kind = match policy {
                PolicyId::IdleOpenSearchDomain => efs(),
                PolicyId::UnusedEfsThroughput => opensearch(),
            };
            let rejected = evaluate(policy, wrong_kind, threshold);
            assert_eq!(rejected.classification, Classification::NotEligible);
            assert_eq!(rejected.guidance, Guidance::NotRecommended);
            let recovered = evaluate(policy, observation, threshold);
            assert_eq!(recovered, valid);
            assert_eq!(
                recovered.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );
        }
    }

    #[test]
    fn exact_threshold_and_duplicate_evidence_are_deterministic() -> TestResult<()> {
        for (policy, observation, cost) in deployed_cases() {
            let (lower_threshold, higher_threshold) =
                match (cost.checked_sub(1), cost.checked_add(1)) {
                    (Some(lower), Some(higher)) => (lower, higher),
                    _ => return Err("fixture cost must have neighboring thresholds".into()),
                };
            let at = evaluate(policy, observation, usd_threshold(cost));
            let repeated = evaluate(policy, observation, usd_threshold(cost));
            assert_eq!(at, repeated);
            assert_eq!(
                at.classification,
                Classification::Priced {
                    monthly_savings: cost
                }
            );

            let just_below = evaluate(policy, observation, usd_threshold(higher_threshold));
            assert_eq!(
                just_below.classification,
                Classification::BelowThreshold { cost }
            );
            assert_eq!(just_below.guidance, Guidance::NotRecommended);
            let just_above = evaluate(policy, observation, usd_threshold(lower_threshold));
            assert_eq!(
                just_above.classification,
                Classification::Priced {
                    monthly_savings: cost
                }
            );

            let duplicates =
                evaluate_batch(policy, &[observation, observation], usd_threshold(cost));
            assert_eq!(duplicates.as_slice(), &[at]);
        }
        Ok(())
    }

    #[test]
    fn protection_and_retention_block_cleanup_guidance() {
        for (policy, observation, expected_cost) in deployed_cases() {
            for control in [ControlScope::Protected, ControlScope::Retention] {
                let mut controlled = observation;
                controlled.evidence.control = control;
                let result = evaluate(policy, controlled, usd_threshold(100_000_000));
                assert_eq!(
                    result.classification,
                    Classification::Priced {
                        monthly_savings: expected_cost
                    }
                );
                assert_eq!(result.guidance, Guidance::BlockedByProtection);
            }
        }
    }

    #[test]
    fn cross_account_rate_has_no_economic_claim() {
        let mut observation = opensearch();
        observation.rate = Some(scoped_rate(
            dependency(210987654321, Region::UsEast1),
            SUBJECT,
            RateUnit::NodeMonth,
            58_400_000,
        ));
        let result = evaluate(
            PolicyId::IdleOpenSearchDomain,
            observation,
            usd_threshold(100_000_000),
        );
        assert_eq!(
            result.classification,
            Classification::NoEconomicClaim(NoEconomicClaimReason::ScopeMismatch)
        );
        assert_eq!(result.guidance, Guidance::NotRecommended);
    }

    #[test]
    fn zero_provisioned_efs_is_predicate_false() {
        let mut observation = efs();
        observation.evidence.deployed.provisioned_throughput_mbps = Some(0);
        observation.evidence.measurement = measurement(Some(0), 45);
        let result = evaluate(
            PolicyId::UnusedEfsThroughput,
            observation,
            usd_threshold(100_000_000),
        );
        assert_eq!(
            result.classification,
            Classification::NoFinding(NoFindingReason::PredicateFalse {
                observed: 0,
                threshold: 0
            })
        );
        assert_eq!(result.guidance, Guidance::NotRecommended);
    }

    #[test]
    fn missing_dependency_scope_is_not_zero() {
        let mut observation = opensearch();
        observation.dependency = None;
        let result = evaluate(
            PolicyId::IdleOpenSearchDomain,
            observation,
            usd_threshold(100_000_000),
        );
        assert_eq!(
            result.classification,
            Classification::NotAssessed(NotAssessedReason::MissingDeploymentSource)
        );
        assert_eq!(result.account_id, None);
        assert_eq!(result.region, None);
        assert_eq!(result.guidance, Guidance::NotRecommended);
    }

    #[test]
    fn missing_subject_and_cross_subject_rate_fail_closed() {
        let mut missing_subject = opensearch();
        missing_subject.subject = None;
        assert_eq!(
            evaluate(
                PolicyId::IdleOpenSearchDomain,
                missing_subject,
                usd_threshold(100_000_000)
            )
            .classification,
            Classification::NotAssessed(NotAssessedReason::MissingDeploymentSource)
        );

        let mut cross_subject = opensearch();
        cross_subject.rate = Some(scoped_rate(
            SCOPE,
            SUBJECT + 1,
            RateUnit::NodeMonth,
            60_000_000,
        ));
        assert_eq!(
            evaluate(
                PolicyId::IdleOpenSearchDomain,
                cross_subject,
                usd_threshold(100_000_000)
            )
            .classification,
            Classification::NoEconomicClaim(NoEconomicClaimReason::ScopeMismatch)
        );
    }

    #[test]
    fn wrong_unit_currency_and_negative_threshold_are_not_priced() {
        let mut wrong_unit = opensearch();
        wrong_unit.rate = Some(scoped_rate(SCOPE, SUBJECT, RateUnit::MbpsMonth, 58_400_000));
        let unit_result = evaluate(
            PolicyId::IdleOpenSearchDomain,
            wrong_unit,
            usd_threshold(100_000_000),
        );
        assert_eq!(
            unit_result.classification,
            Classification::NoEconomicClaim(NoEconomicClaimReason::UnitMismatch)
        );
        assert_eq!(unit_result.guidance, Guidance::NotRecommended);

        let wrong_currency = evaluate(
            PolicyId::IdleOpenSearchDomain,
            opensearch(),
            MoneyThreshold {
                amount_micros: 100_000_000,
                currency: Currency::Other,
            },
        );
        assert_eq!(
            wrong_currency.classification,
            Classification::NotAssessed(NotAssessedReason::CurrencyMismatch)
        );

        let negative = evaluate(
            PolicyId::IdleOpenSearchDomain,
            opensearch(),
            usd_threshold(-1),
        );
        assert_eq!(
            negative.classification,
            Classification::NotAssessed(NotAssessedReason::InvalidThreshold)
        );
        assert_eq!(negative.guidance, Guidance::NotRecommended);
    }

    #[test]
    fn missing_price_identity_is_not_assessed() {
        let mut observation = opensearch();
        observation.rate = Some(ScopedRate {
            dependency: None,
            ..scoped_rate(SCOPE, SUBJECT, RateUnit::NodeMonth, 58_400_000)
        });
        assert_eq!(
            evaluate(
                PolicyId::IdleOpenSearchDomain,
                observation,
                usd_threshold(100_000_000)
            )
            .classification,
            Classification::NotAssessed(NotAssessedReason::MissingPriceScope)
        );
    }

    #[test]
    fn missing_aws_signal_source_is_not_assessed() {
        let mut observation = efs();
        observation.signal_source = AwsSource::Unspecified;
        assert_eq!(
            evaluate(
                PolicyId::UnusedEfsThroughput,
                observation,
                usd_threshold(100_000_000)
            )
            .classification,
            Classification::NotAssessed(NotAssessedReason::MissingSignalSource)
        );
    }

    #[test]
    fn wrong_or_missing_metric_signal_is_not_assessed() {
        let mut wrong_os = opensearch();
        wrong_os.signal = SignalKind::EfsThroughputUtilization;
        assert_eq!(
            evaluate(
                PolicyId::IdleOpenSearchDomain,
                wrong_os,
                usd_threshold(100_000_000)
            )
            .classification,
            Classification::NotAssessed(NotAssessedReason::SourceMismatch)
        );

        let mut missing_os = opensearch();
        missing_os.signal = SignalKind::Unspecified;
        assert_eq!(
            evaluate(
                PolicyId::IdleOpenSearchDomain,
                missing_os,
                usd_threshold(100_000_000)
            )
            .classification,
            Classification::NotAssessed(NotAssessedReason::MissingSignalSource)
        );

        let mut wrong_efs = efs();
        wrong_efs.signal = SignalKind::OpenSearchSearchTraffic;
        assert_eq!(
            evaluate(
                PolicyId::UnusedEfsThroughput,
                wrong_efs,
                usd_threshold(100_000_000)
            )
            .classification,
            Classification::NotAssessed(NotAssessedReason::SourceMismatch)
        );

        let mut missing_efs = efs();
        missing_efs.signal = SignalKind::Unspecified;
        assert_eq!(
            evaluate(
                PolicyId::UnusedEfsThroughput,
                missing_efs,
                usd_threshold(100_000_000)
            )
            .classification,
            Classification::NotAssessed(NotAssessedReason::MissingSignalSource)
        );
    }

    #[test]
    fn missing_rate_is_explicitly_unpriced() {
        for (policy, mut observation, _) in deployed_cases() {
            observation.rate = None;
            let result = evaluate(policy, observation, usd_threshold(0));
            assert_eq!(
                result.classification,
                Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
            );
            assert_eq!(result.guidance, Guidance::NotRecommended);
        }
    }

    #[test]
    fn duplicate_evidence_emits_one_item_per_subject_and_id() {
        for (policy, observation, expected_cost) in deployed_cases() {
            let threshold = usd_threshold(100_000_000);
            let results = evaluate_batch(policy, &[observation, observation], threshold);
            let expected = evaluate(policy, observation, threshold);
            assert_eq!(results.as_slice(), &[expected]);
            assert_eq!(expected.policy_id, policy.as_str());
            assert_eq!(expected.subject, Some(SUBJECT));
            assert_eq!(
                expected.classification,
                Classification::Priced {
                    monthly_savings: expected_cost
                }
            );

            let mut conflicting = observation;
            conflicting.evidence.measurement.unused_quantity = Some(3);
            let next_results = evaluate_batch(policy, &[observation, conflicting], threshold);
            assert_eq!(next_results.len(), 1);
            assert_eq!(
                next_results.first().map(|result| result.policy_id),
                Some(policy.as_str())
            );
            assert_eq!(
                next_results.first().map(|result| result.classification),
                Some(Classification::NotAssessed(
                    NotAssessedReason::ConflictingEvidence
                ))
            );
            assert_eq!(
                next_results.first().map(|result| result.guidance),
                Some(Guidance::NotRecommended)
            );
            let recovered = evaluate_batch(policy, &[observation], threshold);
            assert_eq!(recovered.as_slice(), &[expected]);
        }
    }

    #[test]
    fn batch_index_preserves_first_seen_order_and_conflict_scope() {
        let policy = PolicyId::IdleOpenSearchDomain;
        let threshold = usd_threshold(100_000_000);
        let with_subject = |mut observation: ScopedEvidence, subject: u64| {
            observation.subject = Some(subject);
            if let Some(rate) = &mut observation.rate {
                rate.subject = Some(subject);
            }
            observation
        };
        let first = with_subject(opensearch(), 1);
        let second = with_subject(opensearch(), 2);
        let third = with_subject(opensearch(), 3);
        let mut conflicting_first = first;
        conflicting_first.evidence.measurement.unused_quantity = Some(3);
        let results = evaluate_batch(
            policy,
            &[first, second, conflicting_first, third, second],
            threshold,
        );
        assert_eq!(results.len(), 3);
        assert_eq!(
            results
                .iter()
                .map(|result| result.subject)
                .collect::<Vec<_>>(),
            vec![Some(1), Some(2), Some(3)]
        );
        assert_eq!(
            results.first().map(|result| result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::ConflictingEvidence
            ))
        );
        for result in results.iter().skip(1) {
            assert_eq!(
                result.classification,
                Classification::Priced {
                    monthly_savings: 233_600_000
                }
            );
        }

        let mut missing = opensearch();
        missing.dependency = None;
        missing.subject = None;
        assert_eq!(
            evaluate_batch(policy, &[missing, missing], threshold).len(),
            1
        );
        let mut no_dependency_seven = missing;
        no_dependency_seven.subject = Some(7);
        let mut no_dependency_eight = missing;
        no_dependency_eight.subject = Some(8);
        assert_eq!(
            evaluate_batch(
                policy,
                &[no_dependency_seven, no_dependency_eight],
                threshold
            )
            .len(),
            2
        );
        let mut no_subject = opensearch();
        no_subject.subject = None;
        assert_eq!(
            evaluate_batch(policy, &[no_subject, no_subject], threshold).len(),
            1
        );
    }

    #[test]
    fn report_index_preserves_order_and_keeps_incomplete_identities() -> TestResult<()> {
        let index = price_index()?;
        let threshold = usd_threshold(100_000_000);
        let policy = PolicyId::IdleOpenSearchDomain;
        let candidates = [RateCandidate {
            sku: "OS-SKU",
            dimension_code: "OS-SKU.ondemand.OS-hourly",
        }];
        let term_attributes = [("operation", "")];
        let region = test_result(PriceRegion::parse("us-east-1"), "region")?;
        let dimensions = [("regionCode", region.as_str()), ("servicecode", "AmazonES")];
        let at = test_result(PriceInstant::parse("2026-12-20"), "date")?;
        let request_for = |observation: ScopedEvidence| QuoteRequest {
            observation,
            query: ItemRateQuery {
                partition: Partition::Aws,
                region: &region,
                service_code: "AmazonES",
                dimensions: &dimensions,
                candidates: &candidates,
                term_attributes: &term_attributes,
                applicable_to: &[],
                term_type: "OnDemand",
                currency: PriceCurrency::USD,
                at,
                tier: 0,
            },
        };
        let first = request_for(opensearch());
        let second = request_for({
            let mut observation = opensearch();
            observation.subject = Some(43);
            observation
        });
        let third = request_for({
            let mut observation = opensearch();
            observation.subject = Some(44);
            observation
        });
        let conflicting_first = request_for({
            let mut observation = opensearch();
            observation.evidence.measurement.unused_quantity = Some(3);
            observation
        });
        let report = evaluate_report(
            policy,
            &[first, second, conflicting_first, third, second],
            threshold,
            &index,
        );
        assert_eq!(report.entries.len(), 3);
        assert_eq!(
            report
                .entries
                .iter()
                .map(|entry| entry.result.subject)
                .collect::<Vec<_>>(),
            vec![Some(SUBJECT), Some(43), Some(44)]
        );
        assert_eq!(report.entries.first().map(|entry| entry.quote), Some(None));
        assert_eq!(
            report
                .entries
                .first()
                .map(|entry| entry.result.classification),
            Some(Classification::NotAssessed(
                NotAssessedReason::ConflictingEvidence
            ))
        );
        assert!(
            report
                .entries
                .iter()
                .skip(1)
                .all(|entry| entry.quote.is_some())
        );

        let no_subject = request_for({
            let mut observation = opensearch();
            observation.subject = None;
            observation
        });
        assert_eq!(
            evaluate_report(policy, &[no_subject, no_subject], threshold, &index)
                .entries
                .len(),
            2
        );
        let no_dependency = request_for({
            let mut observation = opensearch();
            observation.dependency = None;
            observation
        });
        assert_eq!(
            evaluate_report(policy, &[no_dependency, no_dependency], threshold, &index)
                .entries
                .len(),
            2
        );
        Ok(())
    }
}
