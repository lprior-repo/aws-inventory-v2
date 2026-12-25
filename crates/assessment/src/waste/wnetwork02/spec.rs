#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::Unit as PriceUnit;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p06::{ComponentCharge, NetworkingComponent};

use super::*;

#[cfg(inventory_verus)]
verus! {

pub open spec fn resource_id_eq_spec(left: &str, right: &str) -> bool {
    left@ == right@
}

pub open spec fn subnet_ids_match_spec(
    declared_first: &str,
    declared_second: &str,
    actual_first: &str,
    actual_second: &str,
) -> bool {
    (resource_id_eq_spec(declared_first, actual_first)
        && resource_id_eq_spec(declared_second, actual_second))
        || (resource_id_eq_spec(declared_first, actual_second)
            && resource_id_eq_spec(declared_second, actual_first))
}

pub open spec fn subject_eq_spec(left: Subject<'_>, right: Subject<'_>) -> bool {
    left.account@ == right.account@
        && left.region@ == right.region@
        && left.resource_id@ == right.resource_id@
}
pub open spec fn metric_namespace_eq_spec(left: MetricNamespace, right: MetricNamespace) -> bool {
    matches!((left, right),
        (MetricNamespace::NatGateway, MetricNamespace::NatGateway)
        | (MetricNamespace::PrivateLinkEndpoints, MetricNamespace::PrivateLinkEndpoints)
        | (MetricNamespace::Other, MetricNamespace::Other))
}

pub open spec fn metric_name_eq_spec(left: MetricName, right: MetricName) -> bool {
    matches!((left, right),
        (MetricName::BytesInFromSource, MetricName::BytesInFromSource)
        | (MetricName::BytesInFromDestination, MetricName::BytesInFromDestination)
        | (MetricName::BytesOutToSource, MetricName::BytesOutToSource)
        | (MetricName::BytesOutToDestination, MetricName::BytesOutToDestination)
        | (MetricName::ActiveConnectionCount, MetricName::ActiveConnectionCount)
        | (MetricName::BytesProcessed, MetricName::BytesProcessed)
        | (MetricName::RequestCount, MetricName::RequestCount)
        | (MetricName::Other, MetricName::Other))
}

pub open spec fn unit_eq_spec(left: Unit, right: Unit) -> bool {
    matches!((left, right),
        (Unit::Bytes, Unit::Bytes) | (Unit::Count, Unit::Count)
        | (Unit::Hours, Unit::Hours) | (Unit::Other, Unit::Other))
}

pub open spec fn statistic_eq_spec(left: Statistic, right: Statistic) -> bool {
    matches!((left, right),
        (Statistic::Sum, Statistic::Sum) | (Statistic::Average, Statistic::Average)
        | (Statistic::Other, Statistic::Other))
}

pub open spec fn aws_source_eq_spec(left: AwsSource, right: AwsSource) -> bool {
    matches!((left, right),
        (AwsSource::CloudWatch, AwsSource::CloudWatch) | (AwsSource::Other, AwsSource::Other))
}

pub open spec fn interval_eq_spec(left: Interval, right: Interval) -> bool {
    left.start_hour == right.start_hour && left.end_hour == right.end_hour
}

pub open spec fn price_component_id_eq_spec(left: PriceComponentId, right: PriceComponentId) -> bool {
    matches!((left, right),
        (PriceComponentId::NatGatewayHours, PriceComponentId::NatGatewayHours)
        | (PriceComponentId::VpcEndpointHours, PriceComponentId::VpcEndpointHours)
        | (PriceComponentId::Other, PriceComponentId::Other))
}

pub open spec fn price_source_eq_spec(left: PriceSource, right: PriceSource) -> bool {
    matches!((left, right),
        (PriceSource::AwsPriceList, PriceSource::AwsPriceList)
        | (PriceSource::Other, PriceSource::Other))
}

pub open spec fn currency_eq_spec(left: Currency, right: Currency) -> bool {
    matches!((left, right),
        (Currency::Usd, Currency::Usd) | (Currency::Eur, Currency::Eur)
        | (Currency::Other, Currency::Other))
}

pub open spec fn network_kind_eq_spec(left: NetworkKind, right: NetworkKind) -> bool {
    matches!((left, right),
        (NetworkKind::NatGateway, NetworkKind::NatGateway)
        | (NetworkKind::VpcEndpoint, NetworkKind::VpcEndpoint)
        | (NetworkKind::Other, NetworkKind::Other))
}

pub open spec fn dependency_scope_eq_spec(left: DependencyScope, right: DependencyScope) -> bool {
    matches!((left, right),
        (DependencyScope::Complete, DependencyScope::Complete)
        | (DependencyScope::Partial, DependencyScope::Partial))
}

pub open spec fn quantity_eq_spec(left: Option<i128>, right: Option<i128>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        (None, None) => true,
        _ => false,
    }
}

pub open spec fn check_id_eq_spec(left: CheckId, right: CheckId) -> bool {
    matches!((left, right),
        (CheckId::NatSustainedZeroTraffic, CheckId::NatSustainedZeroTraffic)
        | (CheckId::EndpointSustainedZeroTraffic, CheckId::EndpointSustainedZeroTraffic))
}

pub open spec fn option_metric_namespace_eq_spec(left: Option<MetricNamespace>, right: Option<MetricNamespace>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => metric_namespace_eq_spec(left, right),
        (None, None) => true,
        _ => false,
    }
}

pub open spec fn option_metric_name_eq_spec(left: Option<MetricName>, right: Option<MetricName>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => metric_name_eq_spec(left, right),
        (None, None) => true,
        _ => false,
    }
}

pub open spec fn option_aws_source_eq_spec(left: Option<AwsSource>, right: Option<AwsSource>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => aws_source_eq_spec(left, right),
        (None, None) => true,
        _ => false,
    }
}

pub open spec fn option_unit_eq_spec(left: Option<Unit>, right: Option<Unit>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => unit_eq_spec(left, right),
        (None, None) => true,
        _ => false,
    }
}

pub open spec fn option_statistic_eq_spec(left: Option<Statistic>, right: Option<Statistic>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => statistic_eq_spec(left, right),
        (None, None) => true,
        _ => false,
    }
}

pub open spec fn option_interval_eq_spec(left: Option<Interval>, right: Option<Interval>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => interval_eq_spec(left, right),
        (None, None) => true,
        _ => false,
    }
}

pub open spec fn endpoint_zone_evidence_eq_spec(
    left: EndpointZoneEvidence<'_>,
    right: EndpointZoneEvidence<'_>,
) -> bool {
    subject_eq_spec(left.subject, right.subject)
        && left.availability_zone_count == right.availability_zone_count
}

pub open spec fn policy_spec(id: CheckId) -> Policy {
    match id {
        CheckId::NatSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::NatGateway,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::NatGateway,
            threshold_bytes: 0,
            lookback_hours: (30 * 24) as i64,
            currency: Currency::Usd,
        },
        CheckId::EndpointSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::VpcEndpoint,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::PrivateLinkEndpoints,
            threshold_bytes: 0,
            lookback_hours: (30 * 24) as i64,
            currency: Currency::Usd,
        },
    }
}

pub open spec fn amount_spec(rate: i128, quantity: i128) -> Option<i128> {
    if rate < 0 || quantity < 0 {
        None
    } else {
        let product = rate as int * quantity as int;
        let scale = super::money_scale() as int;
        if product > i128::MAX as int || product < 0 || product % scale != 0 {
            None
        } else {
            Some((product / scale) as i128)
        }
    }
}

pub open spec fn interval_quantity_spec(interval: Interval) -> Option<i128> {
    let hours = interval.end_hour as int - interval.start_hour as int;
    let quantity = hours * super::money_scale() as int;
    if hours < i128::MIN as int || hours > i128::MAX as int || quantity < i128::MIN as int
        || quantity > i128::MAX as int {
        None
    } else {
        Some(quantity as i128)
    }
}

pub open spec fn assessment_spec<'a>(input: AssessmentInput<'a>) -> Assessment<'a> {
    match evaluate_spec(input.id, input.subject, input.observation, input.price) {
        Evaluation::Match(matched) => Assessment::Match { subject: input.subject, matched },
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

pub open spec fn savings_spec<'a>(result: Evaluation<'a>) -> Option<i128> {
    match result {
        Evaluation::Match(Match { decision: PriceDecision::Priced(price), .. }) => amount_spec(
            price.rate_minor_per_hour,
            price.quantity,
        ),
        _ => None,
    }
}

pub open spec fn savings_assessment_spec(result: Assessment<'_>) -> Option<i128> {
    match result {
        Assessment::Match { matched, .. } => match matched.decision {
            PriceDecision::Priced(price) => amount_spec(
                price.rate_minor_per_hour,
                price.quantity,
            ),
            _ => None,
        },
        _ => None,
    }
}


pub open spec fn expected_component_spec(id: CheckId) -> PriceComponentId {
    match id {
        CheckId::NatSustainedZeroTraffic => PriceComponentId::NatGatewayHours,
        CheckId::EndpointSustainedZeroTraffic => PriceComponentId::VpcEndpointHours,
    }
}

pub open spec fn expected_billable_quantity_spec(
    id: CheckId,
    observation: Observation<'_>,
    interval: Interval,
    subject: Subject<'_>,
) -> Option<i128> {
    match id {
        CheckId::NatSustainedZeroTraffic => interval_quantity_spec(interval),
        CheckId::EndpointSustainedZeroTraffic => match observation.endpoint_zones {
            None => None,
            Some(evidence) => if !subject_eq_spec(evidence.subject, subject) || evidence.availability_zone_count == 0 {
                None
            } else {
                match interval_quantity_spec(interval) {
                    None => None,
                    Some(hours) => {
                        let product = (hours as int)
                            * (evidence.availability_zone_count as int);
                        if product < i128::MIN as int || product > i128::MAX as int {
                            None
                        } else {
                            Some(product as i128)
                        }
                    },
                }
            }
        },
    }
}

pub open spec fn price_decision_spec<'a>(
    id: CheckId,
    evidence: Evidence<'a>,
    observation: Observation<'a>,
    subject: Subject<'a>,
    price: Option<PriceComponent>,
) -> PriceDecision {
    if matches!(observation.protection, Some(Protection::Protected)) {
        PriceDecision::CleanupBlocked(CleanupBlock::Protected)
    } else if matches!(observation.retention, Some(Retention::Retained)) {
        PriceDecision::CleanupBlocked(CleanupBlock::Retained)
    } else if !subject_eq_spec(evidence.subject, subject) {
        PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
    } else {
        match price {
            None => PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence),
            Some(price) => {
                if !price_component_id_eq_spec(price.component, expected_component_spec(id)) {
                    PriceDecision::Unpriced(UnpricedReason::ComponentMismatch)
                } else if price.quantity <= 0 || !quantity_eq_spec(Some(price.quantity), expected_billable_quantity_spec(
                    id,
                    observation,
                    evidence.interval,
                    subject,
                )) {
                    PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
                } else if !unit_eq_spec(price.unit, Unit::Hours) {
                    PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit)
                } else if !interval_eq_spec(price.interval, evidence.interval) {
                    PriceDecision::Unpriced(UnpricedReason::PriceIntervalMismatch)
                } else if !price_source_eq_spec(price.source, PriceSource::AwsPriceList) {
                    PriceDecision::Unpriced(UnpricedReason::WrongPriceSource)
                } else if !currency_eq_spec(price.currency, policy_spec(id).currency) {
                    PriceDecision::Unpriced(UnpricedReason::WrongPriceCurrency)
                } else if !matches!(
                    price.provenance,
                    Some(PriceProvenance::IndexedAwsRate)
                        | Some(PriceProvenance::IndexedAwsRateIdentity(_))
                ) {
                    PriceDecision::Unpriced(UnpricedReason::MissingProvenance)
                } else if amount_spec(price.rate_minor_per_hour, price.quantity) is None {
                    PriceDecision::Unpriced(UnpricedReason::InvalidAmount)
                } else {
                    PriceDecision::Priced(price)
                }
            },
        }
    }
}

pub open spec fn continuous_coverage_spec(
    datapoint_count: u64,
    period_seconds: u64,
    observed_timestamps: &[i64],
    policy: Policy,
    interval: Interval,
) -> bool {
    if period_seconds == 0 || period_seconds > 3600 || (3600 as int) % (period_seconds as int) != 0
        || policy.lookback_hours <= 0 {
        false
    } else if (interval.end_hour as int) - (interval.start_hour as int)
        != policy.lookback_hours as int {
        false
    } else {
        let periods_per_hour = (3600 as int) / (period_seconds as int);
        let expected_count = (policy.lookback_hours as int) * periods_per_hour;
        let start = (interval.start_hour as int) * 3600;
        let expected_last = (interval.end_hour as int) * 3600 - period_seconds as int;
        if expected_count <= 0 || expected_count > u64::MAX as int || expected_count
            > usize::MAX as int || start < i64::MIN as int || start > i64::MAX as int
            || expected_last < i64::MIN as int || expected_last > i64::MAX as int {
            false
        } else {
    let timestamps = observed_timestamps@;
    datapoint_count as int == expected_count && timestamps.len() == expected_count
        && (forall|i: int| 0 <= i && i < timestamps.len() ==> timestamps[i] as int
            >= i64::MIN as int && timestamps[i] as int <= i64::MAX as int)
                && timestamps.len() > 0 && timestamps[0] as int == (interval.start_hour as int)
                * 3600 && timestamps[timestamps.len() - 1] as int == (interval.end_hour as int)
                * 3600 - period_seconds as int && forall|i: int|
                0 <= i && i + 1 < timestamps.len() ==> (#[trigger] timestamps[i + 1] as int) - (
                timestamps[i] as int) == period_seconds as int
        }
    }
}

pub open spec fn sample_value_spec<'a>(
    sample: MetricSample<'a>,
    subject: Subject<'a>,
    policy: Policy,
    interval: Interval,
    namespace: MetricNamespace,
    name: MetricName,
    unit: Unit,
    statistic: Statistic,
) -> Result<i128, Evaluation<'a>> {
    if sample.namespace is None {
        Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity))
    } else if !option_metric_namespace_eq_spec(sample.namespace, Some(namespace)) {
        Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch))
    } else if sample.name is None {
        Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity))
    } else if !option_metric_name_eq_spec(sample.name, Some(name)) {
        Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch))
    } else if sample.account is None {
        Err(Evaluation::Unknown(UnknownReason::MissingMetricAccount))
    } else if sample.account is Some && sample.account.unwrap()@ != subject.account@ {
        Err(Evaluation::Unknown(UnknownReason::MetricAccountMismatch))
    } else if sample.region is None {
        Err(Evaluation::Unknown(UnknownReason::MissingMetricRegion))
    } else if sample.region is Some && sample.region.unwrap()@ != subject.region@ {
        Err(Evaluation::Unknown(UnknownReason::MetricRegionMismatch))
    } else if sample.resource_id is None {
        Err(Evaluation::Unknown(UnknownReason::MissingMetricResource))
    } else if sample.resource_id is Some && sample.resource_id.unwrap()@ != subject.resource_id@ {
        Err(Evaluation::Unknown(UnknownReason::MetricResourceMismatch))
    } else if sample.datapoint_count is None || sample.period_seconds is None
        || sample.observed_timestamps is None {
        Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage))
    } else if !continuous_coverage_spec(
        sample.datapoint_count.unwrap(),
        sample.period_seconds.unwrap(),
        sample.observed_timestamps.unwrap(),
        policy,
        interval,
    ) {
        Err(Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage))
    } else if sample.source is None {
        Err(Evaluation::Unknown(UnknownReason::MissingSource))
    } else if !option_aws_source_eq_spec(sample.source, Some(policy.source)) {
        Err(Evaluation::NoMatch(NoMatchReason::WrongSource))
    } else if sample.unit is None {
        Err(Evaluation::Unknown(UnknownReason::MissingUnit))
    } else if !option_unit_eq_spec(sample.unit, Some(unit)) {
        Err(Evaluation::NoMatch(NoMatchReason::WrongUnit))
    } else if sample.statistic is None {
        Err(Evaluation::Unknown(UnknownReason::MissingStatistic))
    } else if !option_statistic_eq_spec(sample.statistic, Some(statistic)) {
        Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch))
    } else if sample.interval is None {
        Err(Evaluation::Unknown(UnknownReason::MissingInterval))
    } else if !option_interval_eq_spec(sample.interval, Some(interval)) {
        Err(Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch))
    } else {
        match sample.observed_value {
            None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
            Some(value) => if value < 0 {
                Err(Evaluation::Unknown(UnknownReason::InvalidObservation))
            } else if value > policy.threshold_bytes {
                Err(Evaluation::NoMatch(NoMatchReason::ActiveTraffic))
            } else {
                Ok(value)
            },
        }
    }
}

pub open spec fn sample_bytes_spec<'a>(
    sample: MetricSample<'a>,
    subject: Subject<'a>,
    policy: Policy,
    interval: Interval,
    namespace: MetricNamespace,
    name: MetricName,
) -> Result<i128, Evaluation<'a>> {
    sample_value_spec(sample, subject, policy, interval, namespace, name, Unit::Bytes, Statistic::Sum)
}

pub open spec fn combine_bytes_spec<'a>(
    left: Result<i128, Evaluation<'a>>,
    right: Result<i128, Evaluation<'a>>,
) -> Result<i128, Evaluation<'a>> {
    let unknown = match left {
        Err(Evaluation::Unknown(reason)) => Some(reason),
        _ => match right {
            Err(Evaluation::Unknown(reason)) => Some(reason),
            _ => None,
        },
    };
    match unknown {
        Some(reason) => Err(Evaluation::Unknown(reason)),
        None => match left {
            Err(error) => Err(error),
            Ok(left) => match right {
                Err(error) => Err(error),
                Ok(right) => Ok(if left > right { left } else { right }),
            },
        },
    }
}

pub open spec fn bind_metrics_spec<'a>(
    subject: Subject<'a>,
    policy: Policy,
    interval: Interval,
    metrics: MetricEvidence<'a>,
) -> Result<i128, Evaluation<'a>> {
    match (policy.kind, metrics) {
        (
            NetworkKind::NatGateway,
            MetricEvidence::Nat {
                bytes_in_from_source,
                bytes_in_from_destination,
                bytes_out_to_source,
                bytes_out_to_destination,
                active_connection_count,
            },
        ) => {
            let first = match bytes_in_from_source {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes_spec(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesInFromSource,
                ),
            };
            let second = match bytes_in_from_destination {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes_spec(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesInFromDestination,
                ),
            };
            let third = match bytes_out_to_source {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes_spec(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesOutToSource,
                ),
            };
            let fourth = match bytes_out_to_destination {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes_spec(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesOutToDestination,
                ),
            };
            let fifth = match active_connection_count {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_value_spec(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::ActiveConnectionCount,
                    Unit::Count,
                    Statistic::Average,
                ),
            };
            combine_bytes_spec(
                combine_bytes_spec(combine_bytes_spec(first, second), combine_bytes_spec(third, fourth)),
                fifth,
            )
        },
        (NetworkKind::VpcEndpoint, MetricEvidence::Endpoint { bytes_processed, request_count }) => {
            let bytes = match bytes_processed {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes_spec(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::PrivateLinkEndpoints,
                    MetricName::BytesProcessed,
                ),
            };
            let requests = match request_count {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_value_spec(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::PrivateLinkEndpoints,
                    MetricName::RequestCount,
                    Unit::Count,
                    Statistic::Sum,
                ),
            };
            combine_bytes_spec(bytes, requests)
        },
        _ => Err(Evaluation::Unknown(UnknownReason::MetricScopeMismatch)),
    }
}

pub open spec fn network_usage_spec<'a>(
    id: CheckId,
    usage: NetworkUsageEvidence<'a>,
) -> Result<(), Evaluation<'a>> {
    match id {
        CheckId::NatSustainedZeroTraffic => match usage.no_route_or_dr_need {
            None => Err(Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence)),
            Some(false) => Err(Evaluation::NoMatch(NoMatchReason::RouteOrDisasterRecoveryNeed)),
            Some(true) => Ok(()),
        },
        CheckId::EndpointSustainedZeroTraffic => match (
            usage.no_service_consumer_or_route,
            usage.not_shared,
            usage.no_private_dns,
            usage.not_standby,
        ) {
            (Some(true), Some(true), Some(true), Some(true)) => Ok(()),
            (Some(_), Some(_), Some(_), Some(_)) => {
                Err(Evaluation::NoMatch(NoMatchReason::EndpointInUseOrExcluded))
            }
            _ => Err(Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence)),
        },
    }
}
pub open spec fn evaluate_spec<'a>(
    id: CheckId,
    subject: Subject<'a>,
    observation: Observation<'a>,
    price: Option<PriceComponent>,
) -> Evaluation<'a> {
    let policy = policy_spec(id);
    match observation.kind {
        None => Evaluation::Unknown(UnknownReason::MissingKind),
        Some(kind) => if !network_kind_eq_spec(kind, policy.kind) {
            Evaluation::NoMatch(NoMatchReason::IneligibleKind)
        } else {
            match observation.deployed {
                None => Evaluation::Unknown(UnknownReason::MissingDeployment),
                Some(false) => Evaluation::NoMatch(NoMatchReason::NotDeployed),
                Some(true) => match observation.interval {
                    None => Evaluation::Unknown(UnknownReason::MissingInterval),
                    Some(interval) => {
                        if interval.end_hour <= interval.start_hour {
                            Evaluation::Unknown(UnknownReason::InvalidObservation)
                        } else if !quantity_eq_spec(interval_quantity_spec(interval), interval_quantity_spec(
                            Interval { start_hour: 0, end_hour: policy.lookback_hours },
                        )) {
                            Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch)
                        } else {
                            match observation.metrics {
                                None => Evaluation::Unknown(UnknownReason::MissingMetrics),
                                Some(metrics) => match bind_metrics_spec(
                                    subject,
                                    policy,
                                    interval,
                                    metrics,
                                ) {
                                    Err(result) => result,
                                    Ok(observed_value) => match observation.dependency_scope {
                                        None => Evaluation::Unknown(UnknownReason::MissingDependencyScope),
                                        Some(scope) => if !dependency_scope_eq_spec(scope, DependencyScope::Complete) {
                                            Evaluation::Unknown(UnknownReason::IncompleteDependencyScope)
                                        } else {
                                            match observation.network_usage {
                                                None => Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence),
                                                Some(usage) => if !subject_eq_spec(usage.subject, subject) {
                                                    Evaluation::Unknown(UnknownReason::NetworkUsageSubjectMismatch)
                                                } else {
                                                    match network_usage_spec(id, usage) {
                                                        Err(result) => result,
                                                        Ok(()) => match observation.protection {
                                                            None => Evaluation::Unknown(UnknownReason::MissingProtection),
                                                            Some(_) => match observation.retention {
                                                                None => Evaluation::Unknown(UnknownReason::MissingRetention),
                                                                Some(_) => {
                                                                    let evidence = Evidence {
                                                                        kind,
                                                                        deployed: true,
                                                                        source: policy.source,
                                                                        unit: policy.unit,
                                                                        interval,
                                                                        subject,
                                                                        resource_id: subject.resource_id,
                                                                        metrics,
                                                                        observed_value,
                                                                        dependency_scope: scope,
                                                                        network_usage: usage,
                                                                    };
                                                                    Evaluation::Match(Match {
                                                                        id,
                                                                        evidence,
                                                                        decision: price_decision_spec(id, evidence, observation, subject, price),
                                                                    })
                                                                },
                                                            },
                                                        },
                                                    }
                                                }
                                            }
                                        },
                                    },
                                },
                            }
                        }
                    },
                },
            }
        },
    }
}

}
