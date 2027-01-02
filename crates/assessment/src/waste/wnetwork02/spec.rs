//! Sustained-zero-traffic network hygiene with evidence-bound pricing.
//!
//! Every required CloudWatch series must carry its actual namespace, metric,
//! source, unit, statistic and full-lookback interval. Prices are derived from
//! an hourly rate and scaled usage; callers cannot supply a savings amount.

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
                id, kind: NetworkKind::NatGateway, source: AwsSource::CloudWatch,
                unit: Unit::Bytes, namespace: MetricNamespace::NatGateway,
                threshold_bytes: 0, lookback_hours: (14 * 24) as i64, currency: Currency::Usd,
            },
            CheckId::EndpointSustainedZeroTraffic => Policy {
                id, kind: NetworkKind::VpcEndpoint, source: AwsSource::CloudWatch,
                unit: Unit::Bytes, namespace: MetricNamespace::PrivateLinkEndpoints,
                threshold_bytes: 0, lookback_hours: (7 * 24) as i64, currency: Currency::Usd,
            },
        }
    }

    pub open spec fn amount_spec(rate: i128, quantity: i128) -> Option<i128> {
        if rate < 0 || quantity < 0 {
            None
        } else {
            let product = rate as int * quantity as int;
            if product > i128::MAX as int || product % MONEY_SCALE as int != 0 {
                None
            } else {
                Some((product / MONEY_SCALE as int) as i128)
            }
        }
    }

    pub open spec fn interval_quantity_spec(interval: Interval) -> Option<i128> {
        let hours = interval.end_hour as int - interval.start_hour as int;
        let quantity = hours * MONEY_SCALE as int;
        if hours < i128::MIN as int || hours > i128::MAX as int
            || quantity < i128::MIN as int || quantity > i128::MAX as int {
            None
        } else {
            Some(quantity as i128)
        }
    }

    pub open spec fn savings_spec(result: Evaluation) -> Option<i128> {
        match result {
            Evaluation::Match(Match { decision: PriceDecision::Priced(price), .. }) =>
                amount_spec(price.rate_minor_per_hour, price.quantity),
            _ => None,
        }
    }

    pub open spec fn expected_component_spec(id: CheckId) -> PriceComponentId {
        match id {
            CheckId::NatSustainedZeroTraffic => PriceComponentId::NatGatewayHours,
            CheckId::EndpointSustainedZeroTraffic => PriceComponentId::VpcEndpointHours,
        }
    }


    pub open spec fn expected_component_for_spec(id: CheckId, observation: Observation) -> PriceComponentId {
        if id == CheckId::EndpointSustainedZeroTraffic && observation.endpoint_kind == Some(EndpointKind::GatewayLoadBalancer) {
            PriceComponentId::GatewayLoadBalancerHours
        } else {
            expected_component_spec(id)
        }
    }

    pub open spec fn zone_quantity_spec(interval: Interval, zones: EndpointZoneEvidence) -> Option<i128> {
        match interval_quantity_spec(interval) {
            None => None,
            Some(hours) => {
                let quantity = hours as int * zones.distinct_azs as int;
                if quantity < i128::MIN as int || quantity > i128::MAX as int {
                    None
                } else {
                    Some(quantity as i128)
                }
            }
        }
    }

    pub open spec fn price_decision_spec(
        id: CheckId, evidence: Evidence, observation: Observation, price: Option<PriceComponent>,
    ) -> PriceDecision {
        if observation.protection == Protection::Protected {
            PriceDecision::CleanupBlocked(CleanupBlock::Protected)
        } else if observation.retention == Retention::Retained {
            PriceDecision::CleanupBlocked(CleanupBlock::Retained)
        } else {
            match price {
                None => PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence),
                Some(price) => {
                    if price.component != expected_component_for_spec(id, observation) {
                        PriceDecision::Unpriced(UnpricedReason::ComponentMismatch)
                    } else if id == CheckId::EndpointSustainedZeroTraffic {
                        match observation.endpoint_zones {
                            None => PriceDecision::Unpriced(UnpricedReason::MissingZoneEvidence),
                            Some(zones) => if price.quantity <= 0 || Some(price.quantity) != zone_quantity_spec(evidence.interval, zones) {
                                PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
                            } else if price.unit != Unit::Hours {
                                PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit)
                            } else if price.interval != evidence.interval {
                                PriceDecision::Unpriced(UnpricedReason::PriceIntervalMismatch)
                            } else if price.source != PriceSource::AwsPriceList {
                                PriceDecision::Unpriced(UnpricedReason::WrongPriceSource)
                            } else if price.currency != policy_spec(id).currency {
                                PriceDecision::Unpriced(UnpricedReason::WrongPriceCurrency)
                            } else if price.provenance != Some(PriceProvenance::IndexedAwsRate) {
                                PriceDecision::Unpriced(UnpricedReason::MissingProvenance)
                            } else if amount_spec(price.rate_minor_per_hour, price.quantity) is None {
                                PriceDecision::Unpriced(UnpricedReason::InvalidAmount)
                            } else {
                                PriceDecision::Priced(price)
                            }
                        }
                    } else if price.quantity <= 0
                        || Some(price.quantity) != interval_quantity_spec(evidence.interval) {
                        PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
                    } else if price.unit != Unit::Hours {
                        PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit)
                    } else if price.interval != evidence.interval {
                        PriceDecision::Unpriced(UnpricedReason::PriceIntervalMismatch)
                    } else if price.source != PriceSource::AwsPriceList {
                        PriceDecision::Unpriced(UnpricedReason::WrongPriceSource)
                    } else if price.currency != policy_spec(id).currency {
                        PriceDecision::Unpriced(UnpricedReason::WrongPriceCurrency)
                    } else if price.provenance != Some(PriceProvenance::IndexedAwsRate) {
                        PriceDecision::Unpriced(UnpricedReason::MissingProvenance)
                    } else if amount_spec(price.rate_minor_per_hour, price.quantity) is None {
                        PriceDecision::Unpriced(UnpricedReason::InvalidAmount)
                    } else {
                        PriceDecision::Priced(price)
                    }
                }
            }
        }
    }

    pub open spec fn sample_bytes_spec(
        sample: MetricSample, policy: Policy, interval: Interval,
        namespace: MetricNamespace, name: MetricName,
    ) -> Result<i128, Evaluation> {
        if sample.namespace is None {
            Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity))
        } else if sample.namespace != Some(namespace) {
            Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch))
        } else if sample.name is None {
            Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity))
        } else if sample.name != Some(name) {
            Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch))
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
                } else { Ok(bytes) },
            }
        }
    }

    pub open spec fn combine_bytes_spec(
        left: Result<i128, Evaluation>, right: Result<i128, Evaluation>,
    ) -> Result<i128, Evaluation> {
        match left {
            Err(error) => Err(error),
            Ok(left) => match right {
                Err(error) => Err(error),
                Ok(right) => Ok(if left > right { left } else { right }),
            },
        }
    }

    pub open spec fn bind_metrics_spec(
        policy: Policy, interval: Interval, metrics: MetricEvidence,
    ) -> Result<i128, Evaluation> {
        match (policy.kind, metrics) {
            (NetworkKind::NatGateway, MetricEvidence::Nat {
                bytes_in_from_source, bytes_in_from_destination,
                bytes_out_to_source, bytes_out_to_destination,
            }) => {
                let first = match bytes_in_from_source {
                    None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                    Some(sample) => sample_bytes_spec(sample, policy, interval,
                        MetricNamespace::NatGateway, MetricName::BytesInFromSource),
                };
                let second = match bytes_in_from_destination {
                    None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                    Some(sample) => sample_bytes_spec(sample, policy, interval,
                        MetricNamespace::NatGateway, MetricName::BytesInFromDestination),
                };
                let third = match bytes_out_to_source {
                    None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                    Some(sample) => sample_bytes_spec(sample, policy, interval,
                        MetricNamespace::NatGateway, MetricName::BytesOutToSource),
                };
                let fourth = match bytes_out_to_destination {
                    None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                    Some(sample) => sample_bytes_spec(sample, policy, interval,
                        MetricNamespace::NatGateway, MetricName::BytesOutToDestination),
                };
                combine_bytes_spec(combine_bytes_spec(combine_bytes_spec(first, second), third), fourth)
            },
            (NetworkKind::VpcEndpoint, MetricEvidence::Endpoint { bytes_processed }) => {
                match bytes_processed {
                    None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                    Some(sample) => sample_bytes_spec(sample, policy, interval,
                        MetricNamespace::PrivateLinkEndpoints, MetricName::BytesProcessed),
                }
            },
            _ => Err(Evaluation::Unknown(UnknownReason::MetricScopeMismatch)),
        }
    }

    pub open spec fn evaluate_spec(
        id: CheckId, observation: Observation, price: Option<PriceComponent>,
    ) -> Evaluation {
        let policy = policy_spec(id);
        match observation.kind {
            None => Evaluation::Unknown(UnknownReason::MissingKind),
            Some(kind) => if kind != policy.kind {
                Evaluation::NoMatch(NoMatchReason::IneligibleKind)
            } else if id == CheckId::EndpointSustainedZeroTraffic && observation.endpoint_kind == Some(EndpointKind::Gateway) {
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
                            } else if interval_quantity_spec(interval) != interval_quantity_spec(Interval {
                                start_hour: 0, end_hour: policy.lookback_hours,
                            }) {
                                Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch)
                            } else {
                                match observation.metrics {
                                    None => Evaluation::Unknown(UnknownReason::MissingMetrics),
                                    Some(metrics) => match bind_metrics_spec(policy, interval, metrics) {
                                        Err(result) => result,
                                        Ok(observed_bytes) => match observation.dependency_scope {
                                            None => Evaluation::Unknown(UnknownReason::MissingDependencyScope),
                                            Some(scope) => if scope != DependencyScope::Complete {
                                                Evaluation::Unknown(UnknownReason::IncompleteDependencyScope)
                                            } else {
                                                let evidence = Evidence {
                                                    kind, deployed: true, source: policy.source,
                                                    unit: policy.unit, interval, metrics,
                                                    observed_bytes, dependency_scope: scope,
                                                };
                                                Evaluation::Match(Match {
                                                    id, evidence,
                                                    decision: price_decision_spec(id, evidence, observation, price),
                                                })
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
