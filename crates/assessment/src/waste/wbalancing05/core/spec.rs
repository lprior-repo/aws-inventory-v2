// Included inside core.rs's cfg-gated `mod spec`, which does not inherit the
// parent's verus macro imports; the gated glob re-exports them here while the
// production (non-inventory_verus) build never compiles this file.
#[cfg(inventory_verus)]
use super::*;

verus! {

use super::*;

pub(super) open spec fn utc_date_spec(milliseconds: i128) -> Option<RateDate> {
    if milliseconds < 0 {
        None
    } else {
        let days = milliseconds / millis_per_day_spec();
        let z = days + 719_468;
        let era = z / 146_097;
        let day_of_era = z % 146_097;
        let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era
            / 146_096) / 365;
        let year_before_adjustment = year_of_era + era * 400;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month_prime = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
        let month = if month_prime < 10 {
            month_prime + 3
        } else {
            month_prime - 9
        };
        let year = year_before_adjustment + if month <= 2 {
            1int
        } else {
            0int
        };
        if year < 0 || year > 65_535 || month < 0 || month > 255 || day < 0 || day > 255 {
            None
        } else {
            Some(RateDate::new(year as u16, month as u8, day as u8))
        }
    }
}

pub(super) open spec fn interval_dates_spec(interval: Interval) -> Option<(RateDate, RateDate)> {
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

/// Fieldwise strict-after comparison; RateDate has no SpecOrd instance.
pub(super) open spec fn date_gt(left: RateDate, right: RateDate) -> bool {
    let left_year = left.year();
    let right_year = right.year();
    let left_month = left.month();
    let right_month = right.month();
    let left_day = left.day();
    let right_day = right.day();
    left_year > right_year
        || (left_year == right_year
            && (left_month > right_month || (left_month == right_month && left_day > right_day)))
}

/// Fieldwise at-or-before comparison; RateDate has no SpecOrd instance.
pub(super) open spec fn date_le(left: RateDate, right: RateDate) -> bool {
    let left_year = left.year();
    let right_year = right.year();
    let left_month = left.month();
    let right_month = right.month();
    let left_day = left.day();
    let right_day = right.day();
    left_year < right_year
        || (left_year == right_year
            && (left_month < right_month || (left_month == right_month && left_day <= right_day)))
}

pub(super) open spec fn policy_core_spec(id: CheckId) -> PolicyCore {
    match id {
        CheckId::UnreferencedSharedListener => PolicyCore {
            kind: Kind::Elbv2Listener,
            source: AwsSource::DescribeListeners,
            dependency_source: AwsSource::DescribeRules,
            unit: SignalUnit::ListenerReferences,
            state: SignalState::Shared,
            threshold: 0,
            at_least: false,
            lookback_ms: lookback_ms_spec(),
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
            lookback_ms: lookback_ms_spec(),
            price_unit: PriceUnit::LoadBalancerHours,
        },
    }
}

pub(super) open spec fn observation_fault_spec<S>(observation: Observation<S>) -> Option<
    NotAssessedReason,
> {
    let policy = policy_core_spec(observation.id);
    if observation.source.is_none() {
        Some(NotAssessedReason::MissingSource)
    } else if observation.dependency_source.is_none() {
        Some(NotAssessedReason::MissingDependencySource)
    } else if observation.provenance.is_none() {
        Some(NotAssessedReason::MissingProvenance)
    } else if observation.interval.is_none() {
        Some(NotAssessedReason::MissingInterval)
    } else if !observation.interval->Some_0.complete {
        Some(NotAssessedReason::IncompleteInterval)
    } else if observation.interval->Some_0.start_ms < 0 || observation.interval->Some_0.end_ms
        <= observation.interval->Some_0.start_ms {
        Some(NotAssessedReason::InvalidInterval)
    } else if observation.interval->Some_0.end_ms - observation.interval->Some_0.start_ms
        < policy.lookback_ms {
        Some(NotAssessedReason::InsufficientLookback)
    } else if observation.scope != EvidenceScope::Complete {
        Some(NotAssessedReason::IncompleteScope)
    } else if observation.signal.is_none() {
        Some(NotAssessedReason::MissingSignal)
    } else if observation.signal->Some_0.count < 0 {
        Some(NotAssessedReason::InvalidSignal)
    } else if observation.signal->Some_0.billable_quantity_scaled.is_none() {
        Some(NotAssessedReason::MissingQuantity)
    } else if observation.signal->Some_0.billable_quantity_scaled->Some_0 < 0 {
        Some(NotAssessedReason::InvalidSignal)
    } else {
        None
    }
}

pub(super) open spec fn eligible_spec<S>(observation: Observation<S>) -> bool {
    let policy = policy_core_spec(observation.id);
    observation.kind == policy.kind && observation.source == Some(policy.source)
        && observation.dependency_source == Some(policy.dependency_source)
        && observation.signal.is_some() && observation.signal->Some_0.unit == policy.unit
        && observation.signal->Some_0.state == policy.state
        && !observation.signal->Some_0.active_counterexample && decision::threshold_met_spec(
        observation.signal->Some_0.count as int,
        policy.threshold as int,
        policy.at_least,
    )
}

pub(super) open spec fn price_fault_spec<S>(observation: Observation<S>, price: Price<S>) -> Option<
    UnpricedReason,
> {
    if price.subject != observation.subject {
        Some(UnpricedReason::SubjectMismatch)
    } else if price.id != observation.id {
        Some(UnpricedReason::CheckMismatch)
    } else if observation.interval.is_none() || price.interval != observation.interval->Some_0 {
        Some(UnpricedReason::IntervalMismatch)
    } else if interval_dates_spec(price.interval).is_none() || interval_dates_spec(
        price.interval,
    )->Some_0.0 != price.interval.date {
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
        } else if provenance.interval != price.interval {
            Some(UnpricedReason::IntervalMismatch)
        } else if provenance.rate_date != interval_dates_spec(price.interval)->Some_0.0
            || date_gt(provenance.effective_start, interval_dates_spec(price.interval)->Some_0.0)
            || (match provenance.effective_end {
                Some(end) => date_le(end, interval_dates_spec(price.interval)->Some_0.1),
                None => false,
            }) {
            Some(UnpricedReason::StaleRate)
        } else if provenance.rate_minor_per_scaled_hour != price.rate_minor_per_scaled_hour {
            Some(UnpricedReason::RateMismatch)
        } else if provenance.quantity_scaled != price.quantity_scaled {
            Some(UnpricedReason::QuantityMismatch)
        } else if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int)
            > i128::MAX as int {
            Some(UnpricedReason::AmountOverflow)
        } else if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int)
            % money_scale_spec() != 0 {
            Some(UnpricedReason::InexactAmount)
        } else if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int)
            / money_scale_spec() != price.amount_minor as int {
            Some(UnpricedReason::AmountQuantityMismatch)
        } else if observation.signal.is_none()
            || observation.signal->Some_0.billable_quantity_scaled.is_none() {
            Some(UnpricedReason::QuantityMismatch)
        } else if observation.signal->Some_0.billable_quantity_scaled->Some_0
            != price.quantity_scaled {
            Some(UnpricedReason::QuantityMismatch)
        } else if observation.id == CheckId::UnreferencedSharedListener {
            Some(UnpricedReason::NoAvoidableCharge)
        } else {
            None
        }
    }
}

pub(super) open spec fn decision_spec<S>(observation: Observation<S>, amount_minor: i128) -> Decision {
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

pub(super) open spec fn matched_selection_spec<S>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
) -> Classification<S> {
    let pricing = match selection {
        PriceSelection::Missing
            if observation.id == CheckId::UnreferencedSharedListener =>
        {
            Pricing::Unpriced(UnpricedReason::NoAvoidableCharge)
        }
        PriceSelection::Missing => Pricing::Unpriced(UnpricedReason::MissingPrice),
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

pub(super) open spec fn matched_spec<S>(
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

pub(super) open spec fn classify_selection_spec<S>(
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

pub(super) open spec fn classify_spec<S>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Classification<S> {
    classify_selection_spec(
        observation,
        match price {
            None => PriceSelection::Missing,
            Some(price) => PriceSelection::One(price),
        },
    )
}

pub(super) open spec fn publication_spec<S>(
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

} // verus!
