//! Sustained-zero-traffic network hygiene with evidence-bound pricing.
//!
//! Every required CloudWatch series must carry its actual namespace, metric,
//! source, unit, statistic and full-lookback interval. Prices are derived from
//! an hourly rate and scaled usage; callers cannot supply a savings amount.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::{DecimalScaled, Unit as PriceUnit};
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p02::PriceIndex;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p06::{
    ComponentCharge, NetworkingComponent, NetworkingFixedQuery, NetworkingPriceError,
    NetworkingResource, price_networking_fixed,
};
#[cfg(not(any(inventory_verus, flux)))]
use thiserror::Error;

#[cfg(not(any(inventory_verus, flux)))]
mod report;
#[cfg(inventory_verus)]
mod spec;
#[cfg(not(any(inventory_verus, flux)))]
pub use report::{ReportError, project_fixed_savings};

pub const MONEY_SCALE: i128 = 10_000_000_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckId {
    NatSustainedZeroTraffic,
    EndpointSustainedZeroTraffic,
}

impl CheckId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NatSustainedZeroTraffic => "network.nat_zero_traffic",
            Self::EndpointSustainedZeroTraffic => "network.endpoint_zero_traffic",
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkKind {
    NatGateway,
    VpcEndpoint,
    Other,
}

impl NetworkKind {
    #[must_use]
    pub const fn aws_kind(self) -> &'static str {
        match self {
            Self::NatGateway => "AWS::EC2::NatGateway",
            Self::VpcEndpoint => "AWS::EC2::VPCEndpoint",
            Self::Other => "other",
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    CloudWatch,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Bytes,
    Hours,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Usd,
    Eur,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricNamespace {
    NatGateway,
    PrivateLinkEndpoints,
    Other,
}

impl MetricNamespace {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NatGateway => "AWS/NATGateway",
            Self::PrivateLinkEndpoints => "AWS/PrivateLinkEndpoints",
            Self::Other => "other",
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricName {
    BytesInFromSource,
    BytesInFromDestination,
    BytesOutToSource,
    BytesOutToDestination,
    BytesProcessed,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Statistic {
    Sum,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    Complete,
    Partial,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    None,
    Protected,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retention {
    None,
    Retained,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceSource {
    AwsPriceList,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceProvenance {
    IndexedAwsRate,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceComponentId {
    NatGatewayHours,
    VpcEndpointHours,
    GatewayLoadBalancerHours,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start_hour: i64,
    pub end_hour: i64,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricSample {
    pub namespace: Option<MetricNamespace>,
    pub name: Option<MetricName>,
    pub source: Option<AwsSource>,
    pub unit: Option<Unit>,
    pub statistic: Option<Statistic>,
    pub interval: Option<Interval>,
    pub observed_bytes: Option<i128>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricEvidence {
    Nat {
        bytes_in_from_source: Option<MetricSample>,
        bytes_in_from_destination: Option<MetricSample>,
        bytes_out_to_source: Option<MetricSample>,
        bytes_out_to_destination: Option<MetricSample>,
    },
    Endpoint {
        bytes_processed: Option<MetricSample>,
    },
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: CheckId,
    pub kind: NetworkKind,
    pub source: AwsSource,
    pub unit: Unit,
    pub namespace: MetricNamespace,
    pub threshold_bytes: i128,
    pub lookback_hours: i64,
    pub currency: Currency,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(id)))]
#[must_use]
pub fn policy(id: CheckId) -> Policy {
    match id {
        CheckId::NatSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::NatGateway,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::NatGateway,
            threshold_bytes: 0,
            lookback_hours: 14 * 24,
            currency: Currency::Usd,
        },
        CheckId::EndpointSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::VpcEndpoint,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::PrivateLinkEndpoints,
            threshold_bytes: 0,
            lookback_hours: 7 * 24,
            currency: Currency::Usd,
        },
    }
}

#[must_use]
pub fn policies() -> [Policy; 2] {
    [
        policy(CheckId::NatSustainedZeroTraffic),
        policy(CheckId::EndpointSustainedZeroTraffic),
    ]
}

impl Policy {
    #[must_use]
    pub const fn exclusions(self) -> &'static str {
        match self.id {
            CheckId::NatSustainedZeroTraffic => {
                "protected or retained NAT gateways; incomplete dependency scope; non-CloudWatch or non-byte evidence"
            }
            CheckId::EndpointSustainedZeroTraffic => {
                "protected or retained VPC endpoints; incomplete dependency scope; non-CloudWatch or non-byte evidence"
            }
        }
    }

    #[must_use]
    pub const fn remediation(self) -> &'static str {
        match self.id {
            CheckId::NatSustainedZeroTraffic => {
                "review idle NAT removal only after dependency, protection and retention checks; never infer savings from this flag"
            }
            CheckId::EndpointSustainedZeroTraffic => {
                "review idle endpoint removal only after dependency, protection and retention checks; never infer savings from this flag"
            }
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointKind {
    Interface,
    Gateway,
    GatewayLoadBalancer,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointZoneEvidence {
    pub distinct_azs: u32,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation {
    pub kind: Option<NetworkKind>,
    pub deployed: Option<bool>,
    pub interval: Option<Interval>,
    pub metrics: Option<MetricEvidence>,
    pub dependency_scope: Option<DependencyScope>,
    pub protection: Protection,
    pub retention: Retention,
    pub endpoint_kind: Option<EndpointKind>,
    pub endpoint_zones: Option<EndpointZoneEvidence>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceComponent {
    pub component: PriceComponentId,
    /// Usage and rate use the pricing crate's scale of 10^10.
    pub quantity: i128,
    pub rate_minor_per_hour: i128,
    pub currency: Currency,
    pub unit: Unit,
    pub interval: Interval,
    pub source: PriceSource,
    pub provenance: Option<PriceProvenance>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub kind: NetworkKind,
    pub deployed: bool,
    pub source: AwsSource,
    pub unit: Unit,
    pub interval: Interval,
    pub metrics: MetricEvidence,
    /// Maximum series total: zero exactly when every required series is zero.
    pub observed_bytes: i128,
    pub dependency_scope: DependencyScope,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingKind,
    MissingDeployment,
    MissingSource,
    MissingUnit,
    MissingInterval,
    MissingObservation,
    MissingMetrics,
    MissingMetricIdentity,
    MissingStatistic,
    MetricIdentityMismatch,
    MetricScopeMismatch,
    MissingDependencyScope,
    InvalidObservation,
    ObservationIntervalMismatch,
    IncompleteDependencyScope,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    IneligibleKind,
    NotDeployed,
    WrongSource,
    WrongUnit,
    ActiveTraffic,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    MissingPriceEvidence,
    ComponentMismatch,
    UnprovenQuantity,
    WrongPriceUnit,
    PriceIntervalMismatch,
    WrongPriceSource,
    WrongPriceCurrency,
    MissingProvenance,
    InvalidAmount,
    MissingZoneEvidence,
    MissingSubnetRow,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupBlock {
    Protected,
    Retained,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceDecision {
    Priced(PriceComponent),
    Unpriced(UnpricedReason),
    CleanupBlocked(CleanupBlock),
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub id: CheckId,
    pub evidence: Evidence,
    pub decision: PriceDecision,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[allow(clippy::large_enum_variant, clippy::result_large_err)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evaluation {
    Match(Match),
    NoMatch(NoMatchReason),
    Unknown(UnknownReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == amount_spec(rate, quantity)))]
fn derived_amount(rate: i128, quantity: i128) -> Option<i128> {
    if rate < 0 || quantity < 0 {
        return None;
    }
    let product = rate.checked_mul(quantity)?;
    if product % MONEY_SCALE != 0 {
        return None;
    }
    product.checked_div(MONEY_SCALE)
}

impl PriceComponent {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == amount_spec(self.rate_minor_per_hour, self.quantity)))]
    #[must_use]
    pub fn amount_minor(self) -> Option<i128> {
        derived_amount(self.rate_minor_per_hour, self.quantity)
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_quantity_spec(interval)))]
fn interval_quantity(interval: Interval) -> Option<i128> {
    let hours = i128::from(interval.end_hour).checked_sub(i128::from(interval.start_hour))?;
    hours.checked_mul(MONEY_SCALE)
}

impl Evaluation {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == savings_spec(self)))]
    #[must_use]
    pub fn savings_minor(self) -> Option<i128> {
        match self {
            Self::Match(Match {
                decision: PriceDecision::Priced(price),
                ..
            }) => price.amount_minor(),
            Self::Match(_) | Self::NoMatch(_) | Self::Unknown(_) => None,
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == expected_component_spec(id)))]
fn expected_component(id: CheckId) -> PriceComponentId {
    match id {
        CheckId::NatSustainedZeroTraffic => PriceComponentId::NatGatewayHours,
        CheckId::EndpointSustainedZeroTraffic => PriceComponentId::VpcEndpointHours,
    }
}

fn expected_component_for(observation: &Observation, id: CheckId) -> PriceComponentId {
    if id == CheckId::EndpointSustainedZeroTraffic
        && observation.endpoint_kind == Some(EndpointKind::GatewayLoadBalancer)
    {
        PriceComponentId::GatewayLoadBalancerHours
    } else {
        expected_component(id)
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_decision_spec(id, *evidence, *observation, *price)))]
fn price_decision(
    id: CheckId,
    evidence: &Evidence,
    observation: &Observation,
    price: &Option<PriceComponent>,
) -> PriceDecision {
    match observation.protection {
        Protection::Protected => return PriceDecision::CleanupBlocked(CleanupBlock::Protected),
        Protection::None => {}
    }
    match observation.retention {
        Retention::Retained => return PriceDecision::CleanupBlocked(CleanupBlock::Retained),
        Retention::None => {}
    }
    let Some(present_price) = *price else {
        return PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence);
    };
    if present_price.component != expected_component_for(observation, id) {
        return PriceDecision::Unpriced(UnpricedReason::ComponentMismatch);
    }
    if id == CheckId::EndpointSustainedZeroTraffic {
        let Some(zones) = observation.endpoint_zones else {
            return PriceDecision::Unpriced(UnpricedReason::MissingZoneEvidence);
        };
        let zone_quantity = interval_quantity(evidence.interval)
            .and_then(|hours| i128::from(zones.distinct_azs).checked_mul(hours));
        if present_price.quantity <= 0 || Some(present_price.quantity) != zone_quantity {
            return PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity);
        }
    } else if present_price.quantity <= 0
        || Some(present_price.quantity) != interval_quantity(evidence.interval)
    {
        return PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity);
    }
    if present_price.unit != Unit::Hours {
        return PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit);
    }
    if present_price.interval != evidence.interval {
        return PriceDecision::Unpriced(UnpricedReason::PriceIntervalMismatch);
    }
    if present_price.source != PriceSource::AwsPriceList {
        return PriceDecision::Unpriced(UnpricedReason::WrongPriceSource);
    }
    if present_price.currency != policy(id).currency {
        return PriceDecision::Unpriced(UnpricedReason::WrongPriceCurrency);
    }
    if present_price.provenance != Some(PriceProvenance::IndexedAwsRate) {
        return PriceDecision::Unpriced(UnpricedReason::MissingProvenance);
    }
    if present_price.amount_minor().is_none() {
        return PriceDecision::Unpriced(UnpricedReason::InvalidAmount);
    }
    PriceDecision::Priced(present_price)
}

#[cfg_attr(flux, flux::sig(fn(observed: i128, threshold: i128) -> bool[observed > threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed > threshold)))]
pub(crate) fn active_traffic(observed: i128, threshold: i128) -> bool {
    observed > threshold
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == sample_bytes_spec(*sample, *policy, interval, namespace, name)))]
#[allow(clippy::result_large_err)]
fn sample_bytes(
    sample: &MetricSample,
    policy: &Policy,
    interval: Interval,
    namespace: MetricNamespace,
    name: MetricName,
) -> Result<i128, Evaluation> {
    let Some(actual_namespace) = sample.namespace else {
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity));
    };
    if actual_namespace != namespace {
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(actual_name) = sample.name else {
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity));
    };
    if actual_name != name {
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(source) = sample.source else {
        return Err(Evaluation::Unknown(UnknownReason::MissingSource));
    };
    if source != policy.source {
        return Err(Evaluation::NoMatch(NoMatchReason::WrongSource));
    }
    let Some(unit) = sample.unit else {
        return Err(Evaluation::Unknown(UnknownReason::MissingUnit));
    };
    if unit != policy.unit {
        return Err(Evaluation::NoMatch(NoMatchReason::WrongUnit));
    }
    let Some(statistic) = sample.statistic else {
        return Err(Evaluation::Unknown(UnknownReason::MissingStatistic));
    };
    if statistic != Statistic::Sum {
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(actual_interval) = sample.interval else {
        return Err(Evaluation::Unknown(UnknownReason::MissingInterval));
    };
    if actual_interval != interval {
        return Err(Evaluation::Unknown(
            UnknownReason::ObservationIntervalMismatch,
        ));
    }
    let Some(bytes) = sample.observed_bytes else {
        return Err(Evaluation::Unknown(UnknownReason::MissingObservation));
    };
    if bytes < 0 {
        return Err(Evaluation::Unknown(UnknownReason::InvalidObservation));
    }
    if active_traffic(bytes, policy.threshold_bytes) {
        return Err(Evaluation::NoMatch(NoMatchReason::ActiveTraffic));
    }
    Ok(bytes)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == combine_bytes_spec(*left, *right)))]
#[allow(clippy::result_large_err)]
fn combine_bytes(
    left: &Result<i128, Evaluation>,
    right: &Result<i128, Evaluation>,
) -> Result<i128, Evaluation> {
    match left {
        Err(error) => Err(*error),
        Ok(resolved_left) => match right {
            Err(error) => Err(*error),
            Ok(resolved_right) => Ok(if resolved_left > resolved_right {
                *resolved_left
            } else {
                *resolved_right
            }),
        },
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == bind_metrics_spec(*policy, interval, *metrics)))]
#[allow(clippy::result_large_err)]
fn bind_metrics(
    policy: &Policy,
    interval: Interval,
    metrics: &MetricEvidence,
) -> Result<i128, Evaluation> {
    match (policy.kind, metrics) {
        (
            NetworkKind::NatGateway,
            MetricEvidence::Nat {
                bytes_in_from_source,
                bytes_in_from_destination,
                bytes_out_to_source,
                bytes_out_to_destination,
            },
        ) => {
            let first = match bytes_in_from_source {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesInFromSource,
                ),
            };
            let second = match bytes_in_from_destination {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesInFromDestination,
                ),
            };
            let third = match bytes_out_to_source {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesOutToSource,
                ),
            };
            let fourth = match bytes_out_to_destination {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesOutToDestination,
                ),
            };
            combine_bytes(
                &combine_bytes(&combine_bytes(&first, &second), &third),
                &fourth,
            )
        }
        (NetworkKind::VpcEndpoint, MetricEvidence::Endpoint { bytes_processed }) => {
            match bytes_processed {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    policy,
                    interval,
                    MetricNamespace::PrivateLinkEndpoints,
                    MetricName::BytesProcessed,
                ),
            }
        }
        _ => Err(Evaluation::Unknown(UnknownReason::MetricScopeMismatch)),
    }
}

/// The production pure core. Adverse results never carry savings.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evaluate_spec(id, observation, price)))]
#[must_use]
pub fn evaluate(
    id: CheckId,
    observation: Observation,
    price: Option<PriceComponent>,
) -> Evaluation {
    let policy = policy(id);
    let Some(kind) = observation.kind else {
        return Evaluation::Unknown(UnknownReason::MissingKind);
    };
    if kind != policy.kind {
        return Evaluation::NoMatch(NoMatchReason::IneligibleKind);
    }
    if id == CheckId::EndpointSustainedZeroTraffic
        && observation.endpoint_kind == Some(EndpointKind::Gateway)
    {
        return Evaluation::NoMatch(NoMatchReason::IneligibleKind);
    }
    let Some(deployed) = observation.deployed else {
        return Evaluation::Unknown(UnknownReason::MissingDeployment);
    };
    if !deployed {
        return Evaluation::NoMatch(NoMatchReason::NotDeployed);
    }
    let Some(interval) = observation.interval else {
        return Evaluation::Unknown(UnknownReason::MissingInterval);
    };
    if interval.end_hour <= interval.start_hour {
        return Evaluation::Unknown(UnknownReason::InvalidObservation);
    }
    if interval_quantity(interval)
        != interval_quantity(Interval {
            start_hour: 0,
            end_hour: policy.lookback_hours,
        })
    {
        return Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch);
    }
    let Some(metrics) = observation.metrics else {
        return Evaluation::Unknown(UnknownReason::MissingMetrics);
    };
    let observed_bytes = match bind_metrics(&policy, interval, &metrics) {
        Ok(bytes) => bytes,
        Err(result) => return result,
    };
    let Some(dependency_scope) = observation.dependency_scope else {
        return Evaluation::Unknown(UnknownReason::MissingDependencyScope);
    };
    if dependency_scope != DependencyScope::Complete {
        return Evaluation::Unknown(UnknownReason::IncompleteDependencyScope);
    }
    let evidence = Evidence {
        kind,
        deployed,
        source: policy.source,
        unit: policy.unit,
        interval,
        metrics,
        observed_bytes,
        dependency_scope,
    };
    Evaluation::Match(Match {
        id,
        evidence,
        decision: price_decision(id, &evidence, &observation, &price),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Subject<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub resource_id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentInput<'a> {
    pub id: CheckId,
    pub subject: Subject<'a>,
    pub observation: Observation,
    pub price: Option<PriceComponent>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assessment<'a> {
    Match {
        subject: Subject<'a>,
        matched: Match,
    },
    Unknown {
        subject: Subject<'a>,
        id: CheckId,
        reason: UnknownReason,
    },
    NoMatch {
        subject: Subject<'a>,
        id: CheckId,
        reason: NoMatchReason,
    },
}

impl<'a> Assessment<'a> {
    #[must_use]
    pub fn savings_minor(self) -> Option<i128> {
        match self {
            Self::Match { matched, .. } => matched.decision_savings(),
            Self::Unknown { .. } | Self::NoMatch { .. } => None,
        }
    }
}

impl Match {
    #[must_use]
    pub fn decision_savings(self) -> Option<i128> {
        match self.decision {
            PriceDecision::Priced(price) => price.amount_minor(),
            PriceDecision::Unpriced(_) | PriceDecision::CleanupBlocked(_) => None,
        }
    }
}

#[must_use]
pub fn assess<'a>(input: AssessmentInput<'a>) -> Assessment<'a> {
    match evaluate(input.id, input.observation, input.price) {
        Evaluation::Match(matched) => Assessment::Match {
            subject: input.subject,
            matched,
        },
        Evaluation::Unknown(reason) => Assessment::Unknown {
            subject: input.subject,
            id: input.id,
            reason,
        },
        Evaluation::NoMatch(reason) => Assessment::NoMatch {
            subject: input.subject,
            id: input.id,
            reason,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError {
    ConflictingEvidence,
}

pub fn assess_batch<'a>(inputs: &[AssessmentInput<'a>]) -> Result<Vec<Assessment<'a>>, BatchError> {
    let mut unique: Vec<AssessmentInput<'a>> = Vec::new();
    for input in inputs {
        if let Some(existing) = unique
            .iter_mut()
            .find(|existing| existing.id == input.id && existing.subject == input.subject)
        {
            if existing.observation != input.observation || existing.price != input.price {
                return Err(BatchError::ConflictingEvidence);
            }
        } else {
            unique.push(*input);
        }
    }
    unique.sort_by_key(|input| (input.id, input.subject));
    Ok(unique.into_iter().map(assess).collect())
}

#[cfg(not(any(inventory_verus, flux)))]
fn production_component(id: CheckId) -> NetworkingComponent {
    match id {
        CheckId::NatSustainedZeroTraffic => NetworkingComponent::NatGateway,
        CheckId::EndpointSustainedZeroTraffic => NetworkingComponent::VpcEndpoint,
    }
}

#[cfg(not(any(inventory_verus, flux)))]
fn production_currency(currency: crate::prices::p01::Currency) -> Currency {
    match currency.code() {
        [b'U', b'S', b'D'] => Currency::Usd,
        [b'E', b'U', b'R'] => Currency::Eur,
        _ => Currency::Other,
    }
}

/// Converts the real p06 charge, checking its indexed hourly rate and amount.
/// The pure core subsequently requires quantity for the complete lookback.
#[cfg(not(any(inventory_verus, flux)))]
pub fn price_from_fixed(
    id: CheckId,
    interval: Interval,
    charge: ComponentCharge<'_>,
) -> Result<PriceComponent, UnpricedReason> {
    let ComponentCharge::Priced(priced_charge) = charge else {
        return Err(UnpricedReason::MissingPriceEvidence);
    };
    if priced_charge.component() != production_component(id) {
        return Err(UnpricedReason::ComponentMismatch);
    }
    if priced_charge.rate().identity().is_empty() {
        return Err(UnpricedReason::MissingProvenance);
    }
    let rate = priced_charge
        .rate()
        .as_rate()
        .ok_or(UnpricedReason::InvalidAmount)?;
    if rate.unit() != PriceUnit::Hours {
        return Err(UnpricedReason::WrongPriceUnit);
    }
    let currency = production_currency(rate.amount().currency());
    if currency != production_currency(priced_charge.amount().currency()) {
        return Err(UnpricedReason::WrongPriceCurrency);
    }
    let quantity = priced_charge.billed_hours().scaled_units();
    let rate_minor_per_hour = rate.amount().scaled_units();
    if derived_amount(rate_minor_per_hour, quantity) != Some(priced_charge.amount().scaled_units())
    {
        return Err(UnpricedReason::InvalidAmount);
    }
    Ok(PriceComponent {
        component: expected_component(id),
        quantity,
        rate_minor_per_hour,
        currency,
        unit: Unit::Hours,
        interval,
        source: PriceSource::AwsPriceList,
        provenance: Some(PriceProvenance::IndexedAwsRate),
    })
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum FixedAssessmentError {
    #[error("fixed networking pricing failed: {0}")]
    Pricing(#[from] NetworkingPriceError),
    #[error("fixed networking price is not usable: {0:?}")]
    Unpriced(UnpricedReason),
    #[error("subject region does not match the price query region")]
    RegionMismatch,
    #[error("price query service does not match the checked resource")]
    ServiceMismatch,
    #[error("fixed networking pricing omitted the checked component")]
    MissingComponentCharge,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug)]
pub struct FixedAssessmentInput<'a, 'index, 'query> {
    pub id: CheckId,
    pub subject: Subject<'a>,
    pub observation: Observation,
    pub index: &'index PriceIndex,
    pub query: NetworkingFixedQuery<'query>,
}

/// Real consumer boundary: p06 supplies the verified service/region rate and
/// amount, while policy alone supplies billable hours for the full lookback.
/// Invalid observations return before pricing and cannot become price errors.
#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_fixed<'a>(
    input: FixedAssessmentInput<'a, '_, '_>,
) -> Result<Assessment<'a>, FixedAssessmentError> {
    let preliminary = evaluate(input.id, input.observation, None);
    let matched = match preliminary {
        Evaluation::Match(matched)
            if matched.decision
                == (PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence)) =>
        {
            matched
        }
        Evaluation::Match(_) | Evaluation::NoMatch(_) | Evaluation::Unknown(_) => {
            return Ok(assess(AssessmentInput {
                id: input.id,
                subject: input.subject,
                observation: input.observation,
                price: None,
            }));
        }
    };
    if input.subject.region != input.query.region.as_str() {
        return Err(FixedAssessmentError::RegionMismatch);
    }
    let component = production_component(input.id);
    let expected_service = match input.id {
        CheckId::NatSustainedZeroTraffic => "AmazonNAT",
        CheckId::EndpointSustainedZeroTraffic => "AmazonVPC",
    };
    if input
        .query
        .components
        .iter()
        .any(|spec| spec.component == component && spec.service_code != expected_service)
    {
        return Err(FixedAssessmentError::ServiceMismatch);
    }
    #[allow(clippy::arithmetic_side_effects)]
    let hours = DecimalScaled::from_scaled(
        i128::from(policy(input.id).lookback_hours)
            * i128::from(input.observation.endpoint_zones.map_or(1, |zones| zones.distinct_azs))
            * MONEY_SCALE,
    );
    let resource = NetworkingResource {
        component,
        hours,
        shared_address: None,
    };
    let priced = price_networking_fixed(
        input.index,
        input.query,
        std::slice::from_ref(&resource),
        None,
        None,
    )?;
    let charge = priced
        .charges()
        .iter()
        .copied()
        .find(|charge| charge.component() == component)
        .ok_or(FixedAssessmentError::MissingComponentCharge)?;
    let price = price_from_fixed(input.id, matched.evidence.interval, charge)
        .map_err(FixedAssessmentError::Unpriced)?;
    Ok(assess(AssessmentInput {
        id: input.id,
        subject: input.subject,
        observation: input.observation,
        price: Some(price),
    }))
}

#[cfg(not(any(inventory_verus, flux)))]
#[cfg(test)]
mod tests {
    use super::*;

    fn interval() -> Interval {
        Interval { start_hour: 0, end_hour: 168 }
    }

    fn sample() -> MetricSample {
        MetricSample {
            namespace: Some(MetricNamespace::PrivateLinkEndpoints),
            name: Some(MetricName::BytesProcessed),
            source: Some(AwsSource::CloudWatch),
            unit: Some(Unit::Bytes),
            statistic: Some(Statistic::Sum),
            interval: Some(interval()),
            observed_bytes: Some(0),
        }
    }

    fn observation(kind: EndpointKind, zones: Option<EndpointZoneEvidence>) -> Observation {
        Observation {
            kind: Some(NetworkKind::VpcEndpoint),
            deployed: Some(true),
            interval: Some(interval()),
            metrics: Some(MetricEvidence::Endpoint { bytes_processed: Some(sample()) }),
            dependency_scope: Some(DependencyScope::Complete),
            protection: Protection::None,
            retention: Retention::None,
            endpoint_kind: Some(kind),
            endpoint_zones: zones,
        }
    }

    fn price(zones: u32) -> PriceComponent {
        PriceComponent {
            component: PriceComponentId::VpcEndpointHours,
            quantity: i128::from(zones) * 168 * MONEY_SCALE,
            rate_minor_per_hour: MONEY_SCALE,
            currency: Currency::Usd,
            unit: Unit::Hours,
            interval: interval(),
            source: PriceSource::AwsPriceList,
            provenance: Some(PriceProvenance::IndexedAwsRate),
        }
    }

    #[test]
    fn endpoint_one_zone_quantity_is_hours_times_zones() {
        let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation(EndpointKind::Interface, Some(EndpointZoneEvidence { distinct_azs: 1 })), Some(price(1)));
        assert!(matches!(result, Evaluation::Match(_)));
    }

    #[test]
    fn endpoint_three_zone_quantity_is_hours_times_zones() {
        let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation(EndpointKind::Interface, Some(EndpointZoneEvidence { distinct_azs: 3 })), Some(price(3)));
        assert!(matches!(result, Evaluation::Match(_)));
    }

    #[test]
    fn endpoint_without_zones_is_unpriced_not_defaulted() {
        let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation(EndpointKind::Interface, None), Some(price(1)));
        assert!(matches!(result, Evaluation::Match(Match { decision: PriceDecision::Unpriced(UnpricedReason::MissingZoneEvidence), .. })));
    }

    #[test]
    fn gateway_endpoint_is_no_match() {
        let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation(EndpointKind::Gateway, Some(EndpointZoneEvidence { distinct_azs: 1 })), Some(price(1)));
        assert!(matches!(result, Evaluation::NoMatch(NoMatchReason::IneligibleKind)));
    }

    #[test]
    fn gwlb_endpoint_uses_gateway_load_balancer_component() {
        let mut p = price(1);
        p.component = PriceComponentId::GatewayLoadBalancerHours;
        let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation(EndpointKind::GatewayLoadBalancer, Some(EndpointZoneEvidence { distinct_azs: 1 })), Some(p));
        assert!(matches!(result, Evaluation::Match(_)));
    }

    #[test]
    fn endpoint_without_price_is_unpriced() {
        let result = evaluate(CheckId::EndpointSustainedZeroTraffic, observation(EndpointKind::Interface, Some(EndpointZoneEvidence { distinct_azs: 1 })), None);
        assert!(matches!(result, Evaluation::Match(Match { decision: PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence), .. })));
    }
}
