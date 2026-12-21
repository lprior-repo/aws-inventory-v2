#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(flux)]
extern crate flux_core;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum CheckId {
    UnassociatedElasticIp,
    NatWithoutRouteReferences,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NetworkKind {
    ElasticIp,
    NatGateway,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Association {
    Associated,
    Unassociated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum DependencyScope {
    Complete,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Source {
    Ec2Addresses,
    Ec2NatGateways,
    AwsPriceIndex,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Provenance {
    Observed,
    Derived,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Unit {
    Hours,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum CurrencyCode {
    Usd,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Protection {
    Unprotected,
    Protected,
    RetentionBlocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Signal {
    UnassociatedElasticIp,
    NatWithoutRouteReferences,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Interval {
    pub start_ms: i64,
    pub end_ms: i64,
}

/// Optional fields are deliberate: absence is unknown evidence, not a negative
/// observation. Quantities are scaled hours (the p01 DecimalScaled scale).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Evidence {
    pub subject: Option<u64>,
    pub resource_identity: Option<[u8; 32]>,
    pub kind: Option<NetworkKind>,
    pub association: Option<Association>,
    pub route_references: Option<u64>,
    pub interval: Option<Interval>,
    pub observed_at_ms: Option<i64>,
    pub dependency_scope: Option<DependencyScope>,
    pub source: Option<Source>,
    pub provenance: Option<Provenance>,
    pub unit: Option<Unit>,
    pub quantity: Option<i128>,
    pub protection: Option<Protection>,
    /// None means the counterexample observation itself is unavailable.
    pub active_counterexample: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Policy {
    pub check: CheckId,
    pub kind: NetworkKind,
    pub source: Source,
    pub unit: Unit,
    pub threshold: i128,
    pub lookback_ms: i64,
}

macro_rules! network_policy_thresholds {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

network_policy_thresholds! {
    pub const EIP_THRESHOLD: i128 = 50_000_000;
    pub const NAT_THRESHOLD: i128 = 450_000_000;
}

#[cfg(not(inventory_verus))]
pub const EIP_POLICY: Policy = Policy {
    check: CheckId::UnassociatedElasticIp,
    kind: NetworkKind::ElasticIp,
    source: Source::Ec2Addresses,
    unit: Unit::Hours,
    threshold: EIP_THRESHOLD,
    lookback_ms: 86_400_000,
};

#[cfg(not(inventory_verus))]
pub const NAT_POLICY: Policy = Policy {
    check: CheckId::NatWithoutRouteReferences,
    kind: NetworkKind::NatGateway,
    source: Source::Ec2NatGateways,
    unit: Unit::Hours,
    threshold: NAT_THRESHOLD,
    lookback_ms: 86_400_000,
};

#[cfg(not(inventory_verus))]
pub const POLICY_TABLE: [Policy; 2] = [EIP_POLICY, NAT_POLICY];

#[cfg(inventory_verus)]
verus! {
    pub const EIP_POLICY: Policy = Policy {
        check: CheckId::UnassociatedElasticIp,
        kind: NetworkKind::ElasticIp,
        source: Source::Ec2Addresses,
        unit: Unit::Hours,
        threshold: EIP_THRESHOLD,
        lookback_ms: 86_400_000,
    };

    pub const NAT_POLICY: Policy = Policy {
        check: CheckId::NatWithoutRouteReferences,
        kind: NetworkKind::NatGateway,
        source: Source::Ec2NatGateways,
        unit: Unit::Hours,
        threshold: NAT_THRESHOLD,
        lookback_ms: 86_400_000,
    };

    pub const POLICY_TABLE: [Policy; 2] = [EIP_POLICY, NAT_POLICY];
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(check)))]
pub const fn policy_for(check: CheckId) -> Policy {
    match check {
        CheckId::UnassociatedElasticIp => EIP_POLICY,
        CheckId::NatWithoutRouteReferences => NAT_POLICY,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct EvidenceBinding {
    pub check: CheckId,
    pub subject: u64,
    pub kind: NetworkKind,
    pub signal: Signal,
    pub interval: Interval,
    pub unit: Unit,
    pub source: Source,
    pub provenance: Provenance,
    pub quantity: i128,
    pub protection: Protection,
}

/// The pricing observation is kept separate from the hygiene evidence. The
/// consumer fills it from p06; the core only accepts an exact binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PriceObservation {
    pub check: CheckId,
    pub subject: Option<u64>,
    pub interval: Option<Interval>,
    pub quantity: Option<i128>,
    pub unit: Option<Unit>,
    pub source: Option<Source>,
    pub provenance: Option<Provenance>,
    pub currency: CurrencyCode,
    pub amount: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum UnpricedReason {
    EvidenceUnavailable,
    SkuAbsent,
    UnknownDimension,
    TermAbsent,
    CurrencyAbsent,
    EffectiveDateAbsent,
    TierAbsent,
    NoMatchingRate,
    AmbiguousSku,
    AmbiguousDimension,
    AmbiguousRate,
    UnmatchedDimensions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceEvidence {
    Priced(PriceObservation),
    Unpriced(UnpricedReason),
    /// No price observation was supplied; this is not a zero price.
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PricedComponent {
    pub check: CheckId,
    pub subject: u64,
    pub interval: Interval,
    pub quantity: i128,
    pub unit: Unit,
    pub source: Source,
    pub provenance: Provenance,
    pub price_source: Source,
    pub price_provenance: Provenance,
    pub currency: CurrencyCode,
    pub amount: i128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum UnknownReason {
    MissingSubject,
    SubjectMismatch,
    MissingKind,
    MissingSignal,
    MissingActiveCounterexample,
    MissingInterval,
    InvalidInterval,
    MissingObservationTime,
    MissingDependencyScope,
    IncompleteDependencyScope,
    MissingSource,
    WrongSource,
    MissingProvenance,
    UnverifiedProvenance,
    MissingUnit,
    WrongUnit,
    MissingQuantity,
    InvalidQuantity,
    MissingProtection,
    PriceEvidenceMismatch,
    PriceInstantMismatch,
    InvalidPriceAmount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Decision {
    NoMatch,
    Unknown {
        check: CheckId,
        reason: UnknownReason,
    },
    Protected {
        evidence: EvidenceBinding,
    },
    NotAssessed {
        evidence: EvidenceBinding,
        reason: UnpricedReason,
    },
    BelowThreshold {
        evidence: EvidenceBinding,
        component: PricedComponent,
    },
    Priced {
        evidence: EvidenceBinding,
        component: PricedComponent,
    },
}

impl Decision {
    pub const fn check(&self) -> Option<CheckId> {
        match self {
            Self::NoMatch => None,
            Self::Unknown { check, .. } => Some(*check),
            Self::Protected { evidence }
            | Self::NotAssessed { evidence, .. }
            | Self::BelowThreshold { evidence, .. }
            | Self::Priced { evidence, .. } => Some(evidence.check),
        }
    }

    /// Only a proven priced match publishes a positive amount. BelowThreshold
    /// is an explicit, evidenced zero; every unknown/unpriced case is None.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.savings_model(),))]
    pub const fn savings(&self) -> Option<i128> {
        match self {
            Self::Priced { component, .. } => Some(component.amount),
            Self::BelowThreshold { .. } => Some(0),
            _ => None,
        }
    }

    pub const fn cleanup_guidance_allowed(&self) -> bool {
        matches!(self, Self::Priced { .. })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_met_spec(amount, threshold)))]
#[cfg_attr(flux, flux::sig(fn(amount: i128, threshold: i128) -> bool[amount > 0 && amount >= threshold]))]
pub fn threshold_met(amount: i128, threshold: i128) -> bool {
    amount > 0 && amount >= threshold
}

#[cfg(inventory_verus)]
verus! {
    impl Decision {
        pub open spec fn savings_model(&self) -> Option<i128> {
            match *self {
                Decision::Priced { component, .. } => Some(component.amount),
                Decision::BelowThreshold { .. } => Some(0),
                _ => None,
            }
        }
    }

    pub open spec fn policy_spec(check: CheckId) -> Policy {
        match check {
            CheckId::UnassociatedElasticIp => EIP_POLICY,
            CheckId::NatWithoutRouteReferences => NAT_POLICY,
        }
    }

    pub open spec fn threshold_met_spec(amount: i128, threshold: i128) -> bool {
        amount > 0 && amount >= threshold
    }

    pub open spec fn price_instant_error_spec(
        check: CheckId,
        interval: Option<Interval>,
        observed_at_ms: Option<i64>,
        price_at_ms: Option<i64>,
    ) -> Option<Decision> {
        let matches = match (interval, observed_at_ms, price_at_ms) {
            (Some(interval), Some(observed_at_ms), Some(price_at_ms)) => {
                observed_at_ms == interval.end_ms && price_at_ms == observed_at_ms
            }
            _ => false,
        };
        if matches {
            None
        } else {
            Some(Decision::Unknown {
                check,
                reason: UnknownReason::PriceInstantMismatch,
            })
        }
    }

    pub open spec fn interval_within_lookback_spec(
        start_ms: i64,
        end_ms: i64,
        observed_at_ms: i64,
        lookback_ms: i64,
    ) -> bool {
        observed_at_ms == end_ms
            && start_ms < end_ms
            && lookback_ms > 0
            && i64::MIN as int <= end_ms as int - start_ms as int <= i64::MAX as int
            && end_ms as int - start_ms as int <= lookback_ms as int
    }
}

/// Return the unknown decision unless the price instant is exactly the
/// observed interval end. The production consumer runs this before rate lookup.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_instant_error_spec(check, interval, observed_at_ms, price_at_ms),
))]
pub fn price_instant_error(
    check: CheckId,
    interval: Option<Interval>,
    observed_at_ms: Option<i64>,
    price_at_ms: Option<i64>,
) -> Option<Decision> {
    let matches = match (interval, observed_at_ms, price_at_ms) {
        (Some(interval), Some(observed_at_ms), Some(price_at_ms)) => {
            observed_at_ms == interval.end_ms && price_at_ms == observed_at_ms
        }
        _ => false,
    };
    if matches {
        None
    } else {
        Some(Decision::Unknown {
            check,
            reason: UnknownReason::PriceInstantMismatch,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == interval_within_lookback_spec(start_ms, end_ms, observed_at_ms, lookback_ms),
))]
#[cfg_attr(flux, flux::sig(fn(start_ms: i64, end_ms: i64, observed_at_ms: i64, lookback_ms: i64) -> bool))]
pub fn interval_within_lookback(
    start_ms: i64,
    end_ms: i64,
    observed_at_ms: i64,
    lookback_ms: i64,
) -> bool {
    if observed_at_ms != end_ms || start_ms >= end_ms || lookback_ms <= 0 {
        return false;
    }
    match end_ms.checked_sub(start_ms) {
        Some(span) => span <= lookback_ms,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (Decision::Unknown { check, reason })))]
fn unknown(check: CheckId, reason: UnknownReason) -> Decision {
    Decision::Unknown { check, reason }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (EvidenceBinding {
    check, subject, kind, signal, interval, unit, source, provenance, quantity, protection,
})))]
fn binding(
    check: CheckId,
    subject: u64,
    kind: NetworkKind,
    signal: Signal,
    interval: Interval,
    unit: Unit,
    source: Source,
    provenance: Provenance,
    quantity: i128,
    protection: Protection,
) -> EvidenceBinding {
    EvidenceBinding {
        check,
        subject,
        kind,
        signal,
        interval,
        unit,
        source,
        provenance,
        quantity,
        protection,
    }
}

/// Validate the deployed signal and bind every field needed by the pricing
/// join. The function is pure and has no registry or I/O dependency.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, evidence, price)))]
pub fn classify(check: CheckId, evidence: Evidence, price: PriceEvidence) -> Decision {
    let policy = policy_for(check);
    let Some(subject) = evidence.subject else {
        return unknown(check, UnknownReason::MissingSubject);
    };
    let Some(kind) = evidence.kind else {
        return unknown(check, UnknownReason::MissingKind);
    };
    if kind != policy.kind {
        return Decision::NoMatch;
    }
    let Some(interval) = evidence.interval else {
        return unknown(check, UnknownReason::MissingInterval);
    };
    let Some(observed_at_ms) = evidence.observed_at_ms else {
        return unknown(check, UnknownReason::MissingObservationTime);
    };
    if !interval_within_lookback(
        interval.start_ms,
        interval.end_ms,
        observed_at_ms,
        policy.lookback_ms,
    ) {
        return unknown(check, UnknownReason::InvalidInterval);
    }
    let Some(scope) = evidence.dependency_scope else {
        return unknown(check, UnknownReason::MissingDependencyScope);
    };
    if scope != DependencyScope::Complete {
        return unknown(check, UnknownReason::IncompleteDependencyScope);
    }
    let Some(source) = evidence.source else {
        return unknown(check, UnknownReason::MissingSource);
    };
    if source != policy.source {
        return unknown(check, UnknownReason::WrongSource);
    }
    let Some(provenance) = evidence.provenance else {
        return unknown(check, UnknownReason::MissingProvenance);
    };
    if provenance != Provenance::Observed {
        return unknown(check, UnknownReason::UnverifiedProvenance);
    }
    let Some(unit) = evidence.unit else {
        return unknown(check, UnknownReason::MissingUnit);
    };
    if unit != policy.unit {
        return unknown(check, UnknownReason::WrongUnit);
    }
    let Some(quantity) = evidence.quantity else {
        return unknown(check, UnknownReason::MissingQuantity);
    };
    if quantity < 0 {
        return unknown(check, UnknownReason::InvalidQuantity);
    }
    let Some(protection) = evidence.protection else {
        return unknown(check, UnknownReason::MissingProtection);
    };
    let signal = match check {
        CheckId::UnassociatedElasticIp => match evidence.association {
            None => return unknown(check, UnknownReason::MissingSignal),
            Some(Association::Associated) => return Decision::NoMatch,
            Some(Association::Unassociated) => Signal::UnassociatedElasticIp,
        },
        CheckId::NatWithoutRouteReferences => match evidence.route_references {
            None => return unknown(check, UnknownReason::MissingSignal),
            Some(0) => Signal::NatWithoutRouteReferences,
            Some(_) => return Decision::NoMatch,
        },
    };
    match evidence.active_counterexample {
        None => return unknown(check, UnknownReason::MissingActiveCounterexample),
        Some(true) => return Decision::NoMatch,
        Some(false) => {}
    }
    let bound = binding(
        check, subject, kind, signal, interval, unit, source, provenance, quantity, protection,
    );
    if protection != Protection::Unprotected {
        return Decision::Protected { evidence: bound };
    }
    match price {
        PriceEvidence::Unpriced(reason) => Decision::NotAssessed {
            evidence: bound,
            reason,
        },
        PriceEvidence::Missing => Decision::NotAssessed {
            evidence: bound,
            reason: UnpricedReason::EvidenceUnavailable,
        },
        PriceEvidence::Priced(observation) => {
            if observation.check != check
                || observation.subject != Some(subject)
                || observation.interval != Some(interval)
                || observation.quantity != Some(quantity)
                || observation.unit != Some(unit)
                || observation.source != Some(Source::AwsPriceIndex)
                || observation.provenance != Some(Provenance::Observed)
                || observation.currency != CurrencyCode::Usd
            {
                return unknown(check, UnknownReason::PriceEvidenceMismatch);
            }
            if observation.amount < 0 {
                return unknown(check, UnknownReason::InvalidPriceAmount);
            }
            let component = PricedComponent {
                check,
                subject,
                interval,
                quantity,
                unit,
                source,
                provenance,
                price_source: Source::AwsPriceIndex,
                price_provenance: Provenance::Observed,
                currency: observation.currency,
                amount: observation.amount,
            };
            if threshold_met(observation.amount, policy.threshold) {
                Decision::Priced {
                    evidence: bound,
                    component,
                }
            } else {
                Decision::BelowThreshold {
                    evidence: bound,
                    component,
                }
            }
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    /// Specification of the same pure transition used by the exec core. The
    /// exec function's postcondition identifies its result with this function.
    pub open spec fn classify_spec(
        check: CheckId,
        evidence: Evidence,
        price: PriceEvidence,
    ) -> Decision {
        let policy = policy_spec(check);
        match evidence.subject {
            None => Decision::Unknown { check, reason: UnknownReason::MissingSubject },
            Some(subject) => match evidence.kind {
                None => Decision::Unknown { check, reason: UnknownReason::MissingKind },
                Some(kind) if kind != policy.kind => Decision::NoMatch,
                Some(kind) => match evidence.interval {
                    None => Decision::Unknown { check, reason: UnknownReason::MissingInterval },
                    Some(interval) => match evidence.observed_at_ms {
                        None => Decision::Unknown { check, reason: UnknownReason::MissingObservationTime },
                        Some(observed_at_ms) if !interval_within_lookback_spec(
                            interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
                        ) => Decision::Unknown { check, reason: UnknownReason::InvalidInterval },
                        Some(_) => match evidence.dependency_scope {
                            None => Decision::Unknown { check, reason: UnknownReason::MissingDependencyScope },
                            Some(scope) if scope != DependencyScope::Complete => Decision::Unknown {
                                check, reason: UnknownReason::IncompleteDependencyScope
                            },
                            Some(_) => match evidence.source {
                                None => Decision::Unknown { check, reason: UnknownReason::MissingSource },
                                Some(source) if source != policy.source => Decision::Unknown {
                                    check, reason: UnknownReason::WrongSource
                                },
                                Some(source) => match evidence.provenance {
                                    None => Decision::Unknown { check, reason: UnknownReason::MissingProvenance },
                                    Some(provenance) if provenance != Provenance::Observed => Decision::Unknown {
                                        check, reason: UnknownReason::UnverifiedProvenance
                                    },
                                    Some(provenance) => match evidence.unit {
                                        None => Decision::Unknown { check, reason: UnknownReason::MissingUnit },
                                        Some(unit) if unit != policy.unit => Decision::Unknown {
                                            check, reason: UnknownReason::WrongUnit
                                        },
                                        Some(unit) => match evidence.quantity {
                                            None => Decision::Unknown { check, reason: UnknownReason::MissingQuantity },
                                            Some(quantity) if quantity < 0 => Decision::Unknown {
                                                check, reason: UnknownReason::InvalidQuantity
                                            },
                                            Some(quantity) => match evidence.protection {
                                                None => Decision::Unknown { check, reason: UnknownReason::MissingProtection },
                                                Some(protection) => match signal_spec(check, evidence) {
                                                    Err(decision) => decision,
                                                    Ok(signal) => classify_spec_bound(
                                                        check, evidence, price, policy, subject, kind, signal,
                                                        interval, unit, source, provenance, quantity, protection,
                                                    ),
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn signal_spec(check: CheckId, evidence: Evidence) -> Result<Signal, Decision> {
        match check {
            CheckId::UnassociatedElasticIp => match evidence.association {
                None => Err(Decision::Unknown { check, reason: UnknownReason::MissingSignal }),
                Some(Association::Associated) => Err(Decision::NoMatch),
                Some(Association::Unassociated) => Ok(Signal::UnassociatedElasticIp),
            },
            CheckId::NatWithoutRouteReferences => match evidence.route_references {
                None => Err(Decision::Unknown { check, reason: UnknownReason::MissingSignal }),
                Some(0) => Ok(Signal::NatWithoutRouteReferences),
                Some(_) => Err(Decision::NoMatch),
            },
        }
    }

    pub open spec fn classify_spec_bound(
        check: CheckId,
        evidence: Evidence,
        price: PriceEvidence,
        policy: Policy,
        subject: u64,
        kind: NetworkKind,
        signal: Signal,
        interval: Interval,
        unit: Unit,
        source: Source,
        provenance: Provenance,
        quantity: i128,
        protection: Protection,
    ) -> Decision {
        let bound = EvidenceBinding {
            check, subject, kind, signal, interval, unit, source, provenance, quantity, protection,
        };
        match evidence.active_counterexample {
            None => Decision::Unknown {
                check,
                reason: UnknownReason::MissingActiveCounterexample,
            },
            Some(true) => Decision::NoMatch,
            Some(false) if protection != Protection::Unprotected => {
                Decision::Protected { evidence: bound }
            }
            Some(false) => {
                match price {
                    PriceEvidence::Unpriced(reason) => Decision::NotAssessed { evidence: bound, reason },
                    PriceEvidence::Missing => Decision::NotAssessed {
                        evidence: bound,
                        reason: UnpricedReason::EvidenceUnavailable,
                    },
                    PriceEvidence::Priced(observation) => {
                        if observation.check != check
                            || observation.subject != Some(subject)
                            || observation.interval != Some(interval)
                            || observation.quantity != Some(quantity)
                            || observation.unit != Some(unit)
                            || observation.source != Some(Source::AwsPriceIndex)
                            || observation.provenance != Some(Provenance::Observed)
                            || observation.currency != CurrencyCode::Usd
                        {
                            Decision::Unknown { check, reason: UnknownReason::PriceEvidenceMismatch }
                        } else if observation.amount < 0 {
                            Decision::Unknown { check, reason: UnknownReason::InvalidPriceAmount }
                        } else {
                            let component = PricedComponent {
                                check, subject, interval, quantity, unit, source, provenance,
                                price_source: Source::AwsPriceIndex,
                                price_provenance: Provenance::Observed,
                                currency: observation.currency,
                                amount: observation.amount,
                            };
                            if threshold_met_spec(observation.amount, policy.threshold) {
                                Decision::Priced { evidence: bound, component }
                            } else {
                                Decision::BelowThreshold { evidence: bound, component }
                            }
                        }
                    }
                }
            }
        }
    }
}
