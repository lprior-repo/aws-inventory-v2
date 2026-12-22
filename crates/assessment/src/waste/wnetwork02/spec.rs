#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::Unit as PriceUnit;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p06::{ComponentCharge, NetworkingComponent};

use super::*;

#[cfg(inventory_verus)]
verus! {

pub open spec fn policy_spec(id: CheckId) -> Policy {
    match id {
        CheckId::NatSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::NatGateway,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::NatGateway,
            threshold_bytes: 0,
            lookback_hours: (14 * 24) as i64,
            currency: Currency::Usd,
        },
        CheckId::EndpointSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::VpcEndpoint,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::PrivateLinkEndpoints,
            threshold_bytes: 0,
            lookback_hours: (7 * 24) as i64,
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
            Some(evidence) => if evidence.subject != subject || evidence.availability_zone_count == 0 {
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
    if observation.protection == Some(Protection::Protected) {
        PriceDecision::CleanupBlocked(CleanupBlock::Protected)
    } else if observation.retention == Some(Retention::Retained) {
        PriceDecision::CleanupBlocked(CleanupBlock::Retained)
    } else if evidence.subject != subject {
        PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
    } else {
        match price {
            None => PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence),
            Some(price) => {
                if price.component != expected_component_spec(id) {
                    PriceDecision::Unpriced(UnpricedReason::ComponentMismatch)
                } else if price.quantity <= 0 || Some(price.quantity) != expected_billable_quantity_spec(
                    id,
                    observation,
                    evidence.interval,
                    subject,
                ) {
                    PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
                } else if price.unit != Unit::Hours {
                    PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit)
                } else if price.interval != evidence.interval {
                    PriceDecision::Unpriced(UnpricedReason::PriceIntervalMismatch)
                } else if price.source != PriceSource::AwsPriceList {
                    PriceDecision::Unpriced(UnpricedReason::WrongPriceSource)
                } else if price.currency != policy_spec(id).currency {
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

pub open spec fn sample_bytes_spec<'a>(
    sample: MetricSample<'a>,
    subject: Subject<'a>,
    policy: Policy,
    interval: Interval,
    namespace: MetricNamespace,
    name: MetricName,
) -> Result<i128, Evaluation<'a>> {
    if sample.namespace is None {
        Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity))
    } else if sample.namespace != Some(namespace) {
        Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch))
    } else if sample.name is None {
        Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity))
    } else if sample.name != Some(name) {
        Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch))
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
    } else if sample.source != Some(policy.source) {
        Err(Evaluation::NoMatch(NoMatchReason::WrongSource))
    } else if sample.unit is None {
        Err(Evaluation::Unknown(UnknownReason::MissingUnit))
    } else if sample.unit != Some(policy.unit) {
        Err(Evaluation::NoMatch(NoMatchReason::WrongUnit))
    } else if sample.statistic is None {
        Err(Evaluation::Unknown(UnknownReason::MissingStatistic))
    } else if sample.statistic != Some(Statistic::Sum) {
        Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch))
    } else if sample.interval is None {
        Err(Evaluation::Unknown(UnknownReason::MissingInterval))
    } else if sample.interval != Some(interval) {
        Err(Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch))
    } else {
        match sample.observed_bytes {
            None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
            Some(bytes) => if bytes < 0 {
                Err(Evaluation::Unknown(UnknownReason::InvalidObservation))
            } else if bytes > policy.threshold_bytes {
                Err(Evaluation::NoMatch(NoMatchReason::ActiveTraffic))
            } else {
                Ok(bytes)
            },
        }
    }
}

pub open spec fn combine_bytes_spec<'a>(
    left: Result<i128, Evaluation<'a>>,
    right: Result<i128, Evaluation<'a>>,
) -> Result<i128, Evaluation<'a>> {
    match left {
        Err(error) => Err(error),
        Ok(left) => match right {
            Err(error) => Err(error),
            Ok(right) => Ok(
                if left > right {
                    left
                } else {
                    right
                },
            ),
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
            combine_bytes_spec(combine_bytes_spec(combine_bytes_spec(first, second), third), fourth)
        },
        (NetworkKind::VpcEndpoint, MetricEvidence::Endpoint { bytes_processed }) => {
            match bytes_processed {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes_spec(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::PrivateLinkEndpoints,
                    MetricName::BytesProcessed,
                ),
            }
        },
        _ => Err(Evaluation::Unknown(UnknownReason::MetricScopeMismatch)),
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
        Some(kind) => if kind != policy.kind {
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
                        } else if interval_quantity_spec(interval) != interval_quantity_spec(
                            Interval { start_hour: 0, end_hour: policy.lookback_hours },
                        ) {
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
                                    Ok(observed_bytes) => match observation.dependency_scope {
                                        None => Evaluation::Unknown(
                                            UnknownReason::MissingDependencyScope,
                                        ),
                                        Some(scope) => if scope != DependencyScope::Complete {
                                            Evaluation::Unknown(
                                                UnknownReason::IncompleteDependencyScope,
                                            )
                                        } else if observation.protection is None {
                                            Evaluation::Unknown(UnknownReason::MissingProtection)
                                        } else if observation.retention is None {
                                            Evaluation::Unknown(UnknownReason::MissingRetention)
                                        } else {
                                            let evidence = Evidence {
                                                kind,
                                                deployed: true,
                                                source: policy.source,
                                                unit: policy.unit,
                                                interval,
                                                subject,
                                                resource_id: subject.resource_id,
                                                metrics,
                                                observed_bytes,
                                                dependency_scope: scope,
                                            };
                                            Evaluation::Match(
                                                Match {
                                                    id,
                                                    evidence,
                                                    decision: price_decision_spec(
                                                        id,
                                                        evidence,
                                                        observation,
                                                        subject,
                                                        price,
                                                    ),
                                                },
                                            )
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
