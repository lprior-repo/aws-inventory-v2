#[cfg(inventory_verus)]
use super::*;

verus! {

use super::*;

pub open spec fn utc_date_spec(milliseconds: i128) -> Option<RateDate> {
    if milliseconds < 0 || milliseconds >= 2_005_949_145_600_000 {
        None
    } else {
        let days = (milliseconds as int) / millis_per_day_spec();
        utc_date_days_spec(days as i128)
    }
}

pub open spec fn interval_dates_spec(interval: Interval) -> Option<(RateDate, RateDate)> {
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        None
    } else {
        match (
            utc_date_spec(interval.start_ms),
            utc_date_spec((interval.end_ms - 1) as i128),
        ) {
            (Some(start), Some(end)) => Some((start, end)),
            _ => None,
        }
    }
}

pub open spec fn date_gt(left: RateDate, right: RateDate) -> bool {
    let left_year = left.year;
    let right_year = right.year;
    let left_month = left.month;
    let right_month = right.month;
    let left_day = left.day;
    let right_day = right.day;
    left_year > right_year
        || (left_year == right_year
            && (left_month > right_month || (left_month == right_month && left_day > right_day)))
}

pub open spec fn date_le(left: RateDate, right: RateDate) -> bool {
    let left_year = left.year;
    let right_year = right.year;
    let left_month = left.month;
    let right_month = right.month;
    let left_day = left.day;
    let right_day = right.day;
    left_year < right_year
        || (left_year == right_year
            && (left_month < right_month || (left_month == right_month && left_day <= right_day)))
}

pub open spec fn policy_core_spec(id: CheckId) -> PolicyCore {
    match id {
        CheckId::UnreferencedSharedListener => PolicyCore {
            kind: Kind::Elbv2Listener,
            source: AwsSource::DescribeListeners,
            dependency_source: AwsSource::DescribeRules,
            unit: SignalUnit::ListenerReferences,
            state: SignalState::Shared,
            threshold: 0,
            at_least: false,
            lookback_ms: lookback_ms_spec() as i128,
            price_unit: PriceUnit::ListenerHours,
        },
        CheckId::DuplicateOverlappingLoadBalancer => PolicyCore {
            kind: Kind::Elbv2LoadBalancer,
            source: AwsSource::DescribeLoadBalancers,
            dependency_source: AwsSource::DescribeListeners,
            unit: SignalUnit::OverlappingLoadBalancers,
            state: SignalState::Overlapping,
            threshold: 1,
            at_least: true,
            lookback_ms: lookback_ms_spec() as i128,
            price_unit: PriceUnit::LoadBalancerHours,
        },
    }
}

pub open spec fn quantity_within_interval_spec(interval: Interval, quantity_scaled: i128) -> bool {
    let duration_ms = interval.end_ms as int - interval.start_ms as int;
    let whole_hours = duration_ms / 3_600_000;
    let remainder_ms = duration_ms % 3_600_000;
    let quantity_hours = (quantity_scaled as int) / money_scale_spec();
    let quantity_remainder = (quantity_scaled as int) % money_scale_spec();
    let max_remainder = remainder_ms * money_scale_spec() / 3_600_000;
    quantity_scaled >= 0 && interval.start_ms >= 0 && interval.end_ms > interval.start_ms
        && (quantity_hours < whole_hours
            || (quantity_hours == whole_hours && quantity_remainder <= max_remainder))
}

pub open spec fn observation_fault_spec<S: PartialEq>(observation: Observation<S>) -> Option<
    NotAssessedReason,
> {
    let policy = policy_core_spec(observation.id);
    if observation.source.is_none() {
        Some(NotAssessedReason::MissingSource)
    } else if observation.dependency_source.is_none() {
        Some(NotAssessedReason::MissingDependencySource)
    } else if observation.provenance.is_none() {
        Some(NotAssessedReason::MissingProvenance)
    } else {
        match observation.interval {
            None => Some(NotAssessedReason::MissingInterval),
            Some(interval) if !interval.complete => Some(NotAssessedReason::IncompleteInterval),
            Some(interval) if interval.start_ms < 0 || interval.end_ms <= interval.start_ms => {
                Some(NotAssessedReason::InvalidInterval)
            }
            Some(interval) if interval.end_ms - interval.start_ms < policy.lookback_ms => {
                Some(NotAssessedReason::InsufficientLookback)
            }
            Some(_) if observation.scope != EvidenceScope::Complete => {
                Some(NotAssessedReason::IncompleteScope)
            }
            Some(interval) => match observation.signal {
                None => Some(NotAssessedReason::MissingSignal),
                Some(signal) if signal.count < 0 => Some(NotAssessedReason::InvalidSignal),
                Some(signal) => match signal.billable_quantity_scaled {
                    None => Some(NotAssessedReason::MissingQuantity),
                    Some(quantity_scaled) if quantity_scaled < 0 => {
                        Some(NotAssessedReason::InvalidSignal)
                    }
                    Some(quantity_scaled)
                        if !quantity_within_interval_spec(interval, quantity_scaled) =>
                    {
                        Some(NotAssessedReason::InvalidSignal)
                    }
                    Some(_) => match observation.id {
                        CheckId::UnreferencedSharedListener => match signal.listener_references {
                            None => Some(NotAssessedReason::IncompleteReferenceClosure),
                            Some(references)
                                if references.rule_count.is_none()
                                    || references.target_count.is_none()
                                    || references.service_count.is_none() =>
                            {
                                Some(NotAssessedReason::IncompleteReferenceClosure)
                            }
                            Some(references) if references.owner_verified.is_none() => {
                                Some(NotAssessedReason::MissingOwnerVerification)
                            }
                            Some(_) => None,
                        },
                        CheckId::DuplicateOverlappingLoadBalancer => match signal.duplicate_pair {
                            None => Some(NotAssessedReason::MissingPairConfiguration),
                            Some(pair)
                                if pair.first_load_balancer == pair.second_load_balancer
                                    || (pair.first_load_balancer != observation.subject
                                        && pair.second_load_balancer != observation.subject)
                                    || pair.first_configuration.is_none()
                                    || pair.second_configuration.is_none()
                                    || pair.configuration_window != observation.interval =>
                            {
                                Some(NotAssessedReason::MissingPairConfiguration)
                            }
                            Some(pair) if pair.ownership == PairOwnership::Unverified => {
                                Some(NotAssessedReason::MissingPairOwnership)
                            }
                            Some(_) => None,
                        },
                    },
                },
            },
        }
    }
}

pub open spec fn eligible_signal_spec<S: PartialEq>(
    signal: Option<Signal<S>>,
    policy: PolicyCore,
    interval: Option<Interval>,
    subject: S,
) -> bool {
    match signal {
        None => false,
        Some(signal) => {
            let unit_matches = match (signal.unit, policy.unit) {
                (SignalUnit::ListenerReferences, SignalUnit::ListenerReferences) => true,
                (SignalUnit::OverlappingLoadBalancers, SignalUnit::OverlappingLoadBalancers) => true,
                _ => false,
            };
            let state_matches = match (signal.state, policy.state) {
                (SignalState::Shared, SignalState::Shared) => true,
                (SignalState::Unshared, SignalState::Unshared) => true,
                (SignalState::Overlapping, SignalState::Overlapping) => true,
                (SignalState::Disjoint, SignalState::Disjoint) => true,
                _ => false,
            };
            let evidence_matches = match (policy.unit, signal.listener_references, signal.duplicate_pair) {
                (SignalUnit::ListenerReferences, Some(references), None) => {
                    references.rule_count == Some(0)
                        && references.target_count == Some(0)
                        && references.service_count == Some(0)
                        && references.owner_verified == Some(true)
                        && !references.shared
                        && !references.health_check
                }
                (SignalUnit::OverlappingLoadBalancers, None, Some(pair)) => {
                    match (pair.first_configuration, pair.second_configuration) {
                        (Some(first), Some(second)) => {
                            pair.first_load_balancer != pair.second_load_balancer
                                && (subject == pair.first_load_balancer
                                    || subject == pair.second_load_balancer)
                                && first == second
                                && pair.configuration_window == interval
                                && pair.ownership == PairOwnership::Redundant
                        }
                        _ => false,
                    }
                }
                _ => false,
            };
            unit_matches && state_matches && evidence_matches
                && !signal.active_counterexample
                && decision::threshold_met_spec(
                    signal.count as int,
                    policy.threshold as int,
                    policy.at_least,
                )
        }
    }
}

pub open spec fn eligible_spec<S: Copy + Ord + PartialEq>(observation: Observation<S>) -> bool {
    let policy = policy_core_spec(observation.id);
    observation.kind == policy.kind && observation.source == Some(policy.source)
        && observation.dependency_source == Some(policy.dependency_source)
        && eligible_signal_spec(
            observation.signal,
            policy,
            observation.interval,
            observation.subject,
        )
}

pub open spec fn legacy_eligible_spec<S: PartialEq>(observation: Observation<S>) -> bool {
    let policy = policy_core_spec(observation.id);
    observation.kind == policy.kind && observation.source == Some(policy.source)
        && observation.dependency_source == Some(policy.dependency_source)
    && match observation.signal {
        None => false,
        Some(signal) => signal.unit == policy.unit && signal.state == policy.state
            && match observation.id {
                CheckId::UnreferencedSharedListener => match signal.listener_references {
                    Some(references) => {
                        references.rule_count == Some(0)
                            && references.target_count == Some(0)
                            && references.service_count == Some(0)
                            && references.owner_verified == Some(true)
                            && !references.shared
                            && !references.health_check
                    }
                    None => false,
                },
                CheckId::DuplicateOverlappingLoadBalancer => match signal.duplicate_pair {
                    Some(pair) => match (pair.first_configuration, pair.second_configuration) {
                        (Some(first), Some(second)) => {
                            pair.first_load_balancer != pair.second_load_balancer
                                && first == second
                                && pair.ownership == PairOwnership::Redundant
                        }
                        _ => false,
                    },
                    None => false,
                },
            }
                && !signal.active_counterexample && decision::threshold_met_spec(
                signal.count as int,
                policy.threshold as int,
                policy.at_least,
            ),
        }
}

pub open spec fn date_agrees_spec(left: RateDate, right: RateDate) -> bool {
    left.year == right.year && left.month == right.month && left.day == right.day
}

pub open spec fn interval_head_agrees_spec(
    price_interval: Interval,
    observation_interval: Interval,
) -> bool {
    price_interval.start_ms == observation_interval.start_ms
        && price_interval.end_ms == observation_interval.end_ms
        && price_interval.complete == observation_interval.complete
}

pub open spec fn amount_fault_spec<S>(price: Price<S>) -> Option<UnpricedReason> {
    if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int)
        > i128::MAX as int
        || (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int)
            < i128::MIN as int
    {
        Some(UnpricedReason::AmountOverflow)
    } else if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int)
        % money_scale_spec() != 0 {
        Some(UnpricedReason::InexactAmount)
    } else if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int)
        / money_scale_spec() != price.amount_minor as int {
        Some(UnpricedReason::AmountQuantityMismatch)
    } else {
        None
    }
}

pub open spec fn quantity_matches_spec<S>(
    observation: Observation<S>,
    price: Price<S>,
) -> Option<bool> {
    match observation.signal {
        None => None,
        Some(signal) => match signal.billable_quantity_scaled {
            None => None,
            Some(quantity_scaled) => Some(quantity_scaled == price.quantity_scaled),
        },
    }
}

pub open spec fn post_amount_fault_spec<S>(
    observation: Observation<S>,
    price: Price<S>,
) -> Option<UnpricedReason> {
    match (
        amount_fault_spec(price),
        quantity_matches_spec(observation, price),
        observation.id,
    ) {
        (Some(reason), _, _) => Some(reason),
        (None, None, CheckId::DuplicateOverlappingLoadBalancer) => {
            Some(UnpricedReason::MissingQuantityEvidence)
        }
        (None, None, _) => Some(UnpricedReason::QuantityMismatch),
        (None, Some(false), _) => Some(UnpricedReason::QuantityMismatch),
        (None, Some(true), CheckId::DuplicateOverlappingLoadBalancer) => {
            Some(UnpricedReason::MissingQuantityEvidence)
        }
        (None, Some(true), _) => Some(UnpricedReason::NoAvoidableCharge),
    }
}

pub open spec fn price_fault_spec<S>(observation: Observation<S>, price: Price<S>) -> Option<
    UnpricedReason,
> {
    let interval_dates = interval_dates_spec(price.interval);
    if price.subject != observation.subject {
        Some(UnpricedReason::SubjectMismatch)
    } else if match (price.id, observation.id) {
        (CheckId::UnreferencedSharedListener, CheckId::UnreferencedSharedListener) => false,
        (CheckId::DuplicateOverlappingLoadBalancer, CheckId::DuplicateOverlappingLoadBalancer) => false,
        _ => true,
    } {
        Some(UnpricedReason::CheckMismatch)
    } else if observation.interval.is_none()
        || !interval_head_agrees_spec(price.interval, observation.interval->Some_0) {
        Some(UnpricedReason::IntervalMismatch)
    } else if !date_agrees_spec(price.interval.date, observation.interval->Some_0.date) {
        Some(UnpricedReason::IntervalMismatch)
    } else if interval_dates.is_none() || !date_agrees_spec(
        interval_dates->Some_0.0,
        price.interval.date,
    ) {
        Some(UnpricedReason::IntervalMismatch)
    } else if price.unit != policy_core_spec(observation.id).price_unit {
        Some(UnpricedReason::UnitMismatch)
    } else if price.source != PriceSource::AwsPriceList {
        Some(UnpricedReason::UnknownSource)
    } else if price.quantity_scaled < 0 || price.rate_minor_per_scaled_hour < 0 {
        Some(UnpricedReason::InvalidQuantity)
    } else if price.amount_minor < 0 {
        Some(UnpricedReason::InvalidAmount)
    } else if price.rate_provenance.is_none() {
        Some(UnpricedReason::MissingProvenance)
    } else {
        let provenance = price.rate_provenance->Some_0;
        if provenance.verification != RateVerification::Verified {
            Some(UnpricedReason::UnverifiedRate)
        } else if provenance.source_sha256[0] == 0u8 && provenance.source_sha256[1] == 0u8
            && provenance.source_sha256[2] == 0u8 && provenance.source_sha256[3] == 0u8
            && provenance.source_sha256[4] == 0u8 && provenance.source_sha256[5] == 0u8
            && provenance.source_sha256[6] == 0u8 && provenance.source_sha256[7] == 0u8
            && provenance.source_sha256[8] == 0u8 && provenance.source_sha256[9] == 0u8
            && provenance.source_sha256[10] == 0u8 && provenance.source_sha256[11] == 0u8
            && provenance.source_sha256[12] == 0u8 && provenance.source_sha256[13] == 0u8
            && provenance.source_sha256[14] == 0u8 && provenance.source_sha256[15] == 0u8
            && provenance.source_sha256[16] == 0u8 && provenance.source_sha256[17] == 0u8
            && provenance.source_sha256[18] == 0u8 && provenance.source_sha256[19] == 0u8
            && provenance.source_sha256[20] == 0u8 && provenance.source_sha256[21] == 0u8
            && provenance.source_sha256[22] == 0u8 && provenance.source_sha256[23] == 0u8
            && provenance.source_sha256[24] == 0u8 && provenance.source_sha256[25] == 0u8
            && provenance.source_sha256[26] == 0u8 && provenance.source_sha256[27] == 0u8
            && provenance.source_sha256[28] == 0u8 && provenance.source_sha256[29] == 0u8
            && provenance.source_sha256[30] == 0u8 && provenance.source_sha256[31] == 0u8 {
            Some(UnpricedReason::MissingProvenance)
        } else if provenance.product != price.unit || provenance.product != policy_core_spec(
            observation.id,
        ).price_unit {
            Some(UnpricedReason::ProductMismatch)
        } else if provenance.region != observation.region {
            Some(UnpricedReason::RegionMismatch)
        } else if provenance.currency != *b"USD" {
            Some(UnpricedReason::CurrencyMismatch)
        } else if !interval_head_agrees_spec(provenance.interval, price.interval)
            || !date_agrees_spec(provenance.interval.date, price.interval.date) {
            Some(UnpricedReason::IntervalMismatch)
        } else if !date_agrees_spec(
            provenance.rate_date,
            interval_dates->Some_0.0,
        ) || date_gt(provenance.effective_start, interval_dates->Some_0.0)
            || (match provenance.effective_end {
                Some(end) => date_le(end, interval_dates->Some_0.1),
                None => false,
            }) {
            Some(UnpricedReason::StaleRate)
        } else if provenance.rate_minor_per_scaled_hour != price.rate_minor_per_scaled_hour {
            Some(UnpricedReason::RateMismatch)
        } else if provenance.quantity_scaled != price.quantity_scaled {
            Some(UnpricedReason::QuantityMismatch)
        } else {
            post_amount_fault_spec(observation, price)
        }
    }
}

pub open spec fn decision_spec<S>(observation: Observation<S>, amount_minor: i128) -> Decision {
    if amount_minor == 0 {
        Decision::NoSavings
    } else {
        match observation.protection {
            Protection::None => Decision::RemediationRecommended,
            Protection::Protected => Decision::Protected,
            Protection::RetentionLocked => Decision::RetentionBlocked,
        }
    }
}

pub open spec fn matched_selection_spec<S>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
) -> Classification<S> {
    let pricing = match selection {
        PriceSelection::Missing => Pricing::Unpriced(match observation.id {
            CheckId::UnreferencedSharedListener => UnpricedReason::NoAvoidableCharge,
            CheckId::DuplicateOverlappingLoadBalancer => UnpricedReason::MissingQuantityEvidence,
        }),
        PriceSelection::Conflict => Pricing::Unpriced(UnpricedReason::ConflictingPrice),
        PriceSelection::One(price) => match price_fault_spec(observation, price) {
            Some(reason) => Pricing::Unpriced(reason),
            None => Pricing::Priced(price),
        },
    };
    let decision = match pricing {
        Pricing::Priced(price) => decision_spec(observation, price.amount_minor),
        Pricing::Unpriced(_) => Decision::NotAssessed,
    };
    Classification::Match(
        Assessment {
            id: observation.id,
            subject: observation.subject,
            evidence: observation,
            pricing,
            decision,
        },
    )
}

pub open spec fn matched_spec<S>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Classification<S> {
    matched_selection_spec(
        observation,
        match price {
            None => PriceSelection::Missing,
            Some(price) => PriceSelection::One(price),
        },
    )
}

pub open spec fn classify_selection_spec<S: Copy + Ord + PartialEq>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
) -> Classification<S> {
    match observation_fault_spec(observation) {
        Some(reason) => Classification::Unknown(reason),
        None => if !eligible_spec(observation) {
            Classification::NoMatch
        } else {
            matched_selection_spec(observation, selection)
        },
    }
}

pub open spec fn classify_spec<S: Copy + Ord + PartialEq>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Classification<S> {
    match observation_fault_spec(observation) {
        Some(reason) => Classification::Unknown(reason),
        None => if !eligible_spec(observation) {
            Classification::NoMatch
        } else {
            matched_selection_spec(
                observation,
                match price {
                    None => PriceSelection::Missing,
                    Some(price) => PriceSelection::One(price),
                },
            )
        },
    }
}

pub open spec fn publication_spec<S: Copy + Ord + PartialEq>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Option<Publication<S>> {
    match classify_spec(observation, price) {
        Classification::Match(
            Assessment {
                id,
                subject,
                pricing: Pricing::Priced(price),
                decision: Decision::RemediationRecommended,
                ..
            },
        ) => match price.rate_provenance {
            Some(provenance) => Some(
                Publication {
                    id,
                    subject,
                    amount_minor: price.amount_minor,
                    rate_provenance: provenance,
                },
            ),
            None => None,
        },
        _ => None,
    }
}

}
