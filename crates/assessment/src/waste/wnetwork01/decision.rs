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
#[must_use]
pub const fn policy_for(check: CheckId) -> Policy {
    #[cfg(inventory_verus)]
    proof! { reveal(policy_spec); }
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
    UnrecognizedPriceReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceEvidence {
    Priced(PriceObservation),
    Unpriced(UnpricedReason),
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
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.check_model(),))]
    #[must_use]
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

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.savings_model(),))]
    #[must_use]
    pub const fn savings(&self) -> Option<i128> {
        match self {
            Self::Priced { component, .. } => Some(component.amount),
            Self::BelowThreshold { .. } => Some(0),
            Self::NoMatch
            | Self::Unknown { .. }
            | Self::Protected { .. }
            | Self::NotAssessed { .. } => None,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.cleanup_guidance_model(),))]
    #[must_use]
    pub const fn cleanup_guidance_allowed(&self) -> bool {
        matches!(self, Self::Priced { .. })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_met_spec(amount, threshold)))]
#[cfg_attr(flux, flux::sig(fn(amount: i128, threshold: i128) -> bool[amount > 0 && amount >= threshold]))]
#[must_use]
pub fn threshold_met(amount: i128, threshold: i128) -> bool {
    super::micros::meets_threshold(amount, threshold)
}

#[cfg(inventory_verus)]
verus! {
    impl Decision {
        pub open spec fn check_model(&self) -> Option<CheckId> {
            match *self {
                Decision::NoMatch => None,
                Decision::Unknown { check, .. } => Some(check),
                Decision::Protected { evidence }
                | Decision::NotAssessed { evidence, .. }
                | Decision::BelowThreshold { evidence, .. }
                | Decision::Priced { evidence, .. } => Some(evidence.check),
            }
        }

        pub open spec fn savings_model(&self) -> Option<i128> {
            match *self {
                Decision::Priced { component, .. } => Some(component.amount),
                Decision::BelowThreshold { .. } => Some(0),
                _ => None,
            }
        }

        pub open spec fn cleanup_guidance_model(&self) -> bool {
            matches!(*self, Decision::Priced { .. })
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_instant_error_spec(check, interval, observed_at_ms, price_at_ms),
))]
#[must_use]
pub fn price_instant_error(
    check: CheckId,
    interval: Option<Interval>,
    observed_at_ms: Option<i64>,
    price_at_ms: Option<i64>,
) -> Option<Decision> {
    let matches = match (interval, observed_at_ms, price_at_ms) {
        (Some(present_interval), Some(present_observed_at_ms), Some(present_price_at_ms)) => {
            present_observed_at_ms == present_interval.end_ms
                && present_price_at_ms == present_observed_at_ms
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
#[must_use]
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == provenance_observed_spec(provenance)))]
fn provenance_observed(provenance: Provenance) -> bool {
    match provenance {
        Provenance::Observed => true,
        Provenance::Derived | Provenance::Unknown => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == unit_matches_policy_spec(_check, unit)))]
fn unit_matches_policy(_check: CheckId, unit: Unit) -> bool {
    match unit {
        Unit::Hours => true,
        Unit::Other => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == dependency_scope_complete_spec(scope)))]
fn dependency_scope_complete(scope: DependencyScope) -> bool {
    match scope {
        DependencyScope::Complete => true,
        DependencyScope::Partial => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == source_matches_policy_spec(check, source)))]
fn source_matches_policy(check: CheckId, source: Source) -> bool {
    matches!(
        (check, source),
        (CheckId::UnassociatedElasticIp, Source::Ec2Addresses)
            | (CheckId::NatWithoutRouteReferences, Source::Ec2NatGateways)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == kind_matches_policy_spec(check, kind)))]
fn kind_matches_policy(check: CheckId, kind: NetworkKind) -> bool {
    matches!(
        (check, kind),
        (CheckId::UnassociatedElasticIp, NetworkKind::ElasticIp)
            | (CheckId::NatWithoutRouteReferences, NetworkKind::NatGateway)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_observation_matches_spec(observation, check, subject, interval, quantity, unit)))]
fn price_observation_matches(
    observation: PriceObservation,
    check: CheckId,
    subject: u64,
    interval: Interval,
    quantity: i128,
    unit: Unit,
) -> bool {
    match (observation.check, check) {
        (CheckId::UnassociatedElasticIp, CheckId::UnassociatedElasticIp)
        | (CheckId::NatWithoutRouteReferences, CheckId::NatWithoutRouteReferences) => {}
        _ => return false,
    }
    let Some(observed_subject) = observation.subject else {
        return false;
    };
    if observed_subject != subject {
        return false;
    }
    let Some(observed_interval) = observation.interval else {
        return false;
    };
    if observed_interval.start_ms != interval.start_ms
        || observed_interval.end_ms != interval.end_ms
    {
        return false;
    }
    let Some(observed_quantity) = observation.quantity else {
        return false;
    };
    if observed_quantity != quantity {
        return false;
    }
    match (observation.unit, unit) {
        (Some(Unit::Hours), Unit::Hours) => {}
        _ => return false,
    }
    match observation.source {
        Some(Source::AwsPriceIndex) => {}
        _ => return false,
    }
    match observation.provenance {
        Some(Provenance::Observed) => {}
        _ => return false,
    }
    match observation.currency {
        CurrencyCode::Usd => {}
        CurrencyCode::Other => return false,
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(price_observation_matches_spec);
        assert(price_observation_matches_spec(
            observation, check, subject, interval, quantity, unit,
        ));
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, evidence, price)))]
#[must_use]
pub fn classify(check: CheckId, evidence: Evidence, price: PriceEvidence) -> Decision {
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_spec);
        reveal(policy_spec);
        reveal(interval_within_lookback_spec);
        reveal(signal_spec);
        reveal(dependency_scope_complete_spec);
        reveal(kind_matches_policy_spec);
        reveal(classify_spec_bound);
    }
    let policy = policy_for(check);
    #[cfg(inventory_verus)]
    proof! {
        reveal(policy_spec);
        assert(policy == policy_spec(check));
        assert(policy.kind == match check {
            CheckId::UnassociatedElasticIp => NetworkKind::ElasticIp,
            CheckId::NatWithoutRouteReferences => NetworkKind::NatGateway,
        });
        assert(policy.kind == NetworkKind::ElasticIp || policy.kind == NetworkKind::NatGateway);
        match check {
            CheckId::UnassociatedElasticIp => assert(policy.kind == NetworkKind::ElasticIp),
            CheckId::NatWithoutRouteReferences => assert(policy.kind == NetworkKind::NatGateway),
        }
    }
    let Some(subject) = evidence.subject else {
        return unknown(check, UnknownReason::MissingSubject);
    };
    let Some(kind) = evidence.kind else {
        return unknown(check, UnknownReason::MissingKind);
    };
    let kind_matches = kind_matches_policy(check, kind);
    if !kind_matches {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(!kind_matches_policy_spec(check, kind));
            assert(classify_spec(check, evidence, price) == Decision::NoMatch);
        }
        return Decision::NoMatch;
    }
    let Some(interval) = evidence.interval else {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(policy_spec);
            assert(policy == policy_spec(check));
            assert(evidence.subject == Some(subject));
            assert(evidence.interval == None);
            assert(evidence.kind == Some(kind));
            assert(kind == policy.kind);
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::MissingInterval });
        }
        return unknown(check, UnknownReason::MissingInterval);
    };
    let Some(observed_at_ms) = evidence.observed_at_ms else {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(policy_spec);
            assert(policy == policy_spec(check));
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(evidence.observed_at_ms == None);
            assert(evidence.interval == Some(interval));
            assert(kind == policy.kind);
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::MissingObservationTime });
        }
        return unknown(check, UnknownReason::MissingObservationTime);
    };
    let interval_valid = interval_within_lookback(
        interval.start_ms,
        interval.end_ms,
        observed_at_ms,
        policy.lookback_ms,
    );
    #[cfg(inventory_verus)]
    proof! {
        reveal(interval_within_lookback_spec);
        assert(interval_valid == interval_within_lookback_spec(
            interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
        ));
    }
    if !interval_valid {
        return unknown(check, UnknownReason::InvalidInterval);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(interval_within_lookback_spec);
        assert(interval_within_lookback_spec(
            interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
        ));
    }
    let Some(scope) = evidence.dependency_scope else {
        match check {
            CheckId::UnassociatedElasticIp => {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    reveal(policy_spec);
                    assert(policy == policy_spec(CheckId::UnassociatedElasticIp));
                    assert(evidence.subject == Some(subject));
                    assert(evidence.kind == Some(kind));
                    assert(kind_matches);
                    assert(kind_matches_policy_spec(CheckId::UnassociatedElasticIp, kind));
                    assert(kind == NetworkKind::ElasticIp) by {
                        reveal(kind_matches_policy_spec);
                    }
                    assert(evidence.interval == Some(interval));
                    assert(evidence.observed_at_ms == Some(observed_at_ms));
                    assert(interval_within_lookback_spec(
                        interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
                    ));
                    assert(evidence.dependency_scope == None);
                    assert(!(CheckId::UnassociatedElasticIp == CheckId::NatWithoutRouteReferences
                        && evidence.active_counterexample == Some(true)));
                    assert(classify_spec(CheckId::UnassociatedElasticIp, evidence, price)
                        == Decision::Unknown {
                            check: CheckId::UnassociatedElasticIp,
                            reason: UnknownReason::MissingDependencyScope,
                        });
                }
                return unknown(check, UnknownReason::MissingDependencyScope);
            }
            CheckId::NatWithoutRouteReferences => {
                if evidence.active_counterexample != Some(true) {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(classify_spec);
                        reveal(policy_spec);
                        assert(policy == policy_spec(CheckId::NatWithoutRouteReferences));
                        assert(evidence.subject == Some(subject));
                        assert(evidence.kind == Some(kind));
                        assert(kind_matches);
                        assert(kind_matches_policy_spec(CheckId::NatWithoutRouteReferences, kind));
                        assert(kind == NetworkKind::NatGateway) by {
                            reveal(kind_matches_policy_spec);
                        }
                        assert(evidence.interval == Some(interval));
                        assert(evidence.observed_at_ms == Some(observed_at_ms));
                        assert(interval_within_lookback_spec(
                            interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
                        ));
                        assert(evidence.dependency_scope == None);
                        assert(evidence.active_counterexample != Some(true));
                        assert(classify_spec(CheckId::NatWithoutRouteReferences, evidence, price)
                            == Decision::Unknown {
                                check: CheckId::NatWithoutRouteReferences,
                                reason: UnknownReason::MissingDependencyScope,
                            });
                    }
                    return unknown(check, UnknownReason::MissingDependencyScope);
                }
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    reveal(policy_spec);
                    assert(policy == policy_spec(CheckId::NatWithoutRouteReferences));
                    assert(evidence.subject == Some(subject));
                    assert(evidence.kind == Some(kind));
                    assert(kind_matches_policy_spec(CheckId::NatWithoutRouteReferences, kind));
                    assert(kind == NetworkKind::NatGateway) by {
                        reveal(kind_matches_policy_spec);
                    }
                    assert(evidence.interval == Some(interval));
                    assert(evidence.observed_at_ms == Some(observed_at_ms));
                    assert(interval_within_lookback_spec(
                        interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
                    ));
                    assert(evidence.dependency_scope == None);
                    assert(evidence.active_counterexample == Some(true));
                    assert(classify_spec(CheckId::NatWithoutRouteReferences, evidence, price)
                        == Decision::NoMatch);
                }
                return Decision::NoMatch;
            }
        }
    };
    if !dependency_scope_complete(scope) {
        match check {
            CheckId::UnassociatedElasticIp => {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    reveal(policy_spec);
                    reveal(dependency_scope_complete_spec);
                    assert(policy == policy_spec(CheckId::UnassociatedElasticIp));
                    assert(evidence.subject == Some(subject));
                    assert(evidence.kind == Some(kind));
                    assert(kind_matches);
                    assert(kind_matches_policy_spec(CheckId::UnassociatedElasticIp, kind));
                    assert(kind == NetworkKind::ElasticIp) by {
                        reveal(kind_matches_policy_spec);
                    }
                    assert(evidence.interval == Some(interval));
                    assert(evidence.observed_at_ms == Some(observed_at_ms));
                    assert(interval_within_lookback_spec(
                        interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
                    ));
                    assert(evidence.dependency_scope == Some(scope));
                    assert(!dependency_scope_complete_spec(scope));
                    assert(!(CheckId::UnassociatedElasticIp == CheckId::NatWithoutRouteReferences
                        && evidence.active_counterexample == Some(true)));
                    assert(classify_spec(CheckId::UnassociatedElasticIp, evidence, price)
                        == Decision::Unknown {
                            check: CheckId::UnassociatedElasticIp,
                            reason: UnknownReason::IncompleteDependencyScope,
                        });
                }
                return unknown(check, UnknownReason::IncompleteDependencyScope);
            }
            CheckId::NatWithoutRouteReferences => {
                if evidence.active_counterexample != Some(true) {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(classify_spec);
                        reveal(policy_spec);
                        reveal(dependency_scope_complete_spec);
                        assert(policy == policy_spec(CheckId::NatWithoutRouteReferences));
                        assert(evidence.subject == Some(subject));
                        assert(evidence.kind == Some(kind));
                        assert(kind_matches);
                        assert(kind_matches_policy_spec(CheckId::NatWithoutRouteReferences, kind));
                        assert(kind == NetworkKind::NatGateway) by {
                            reveal(kind_matches_policy_spec);
                        }
                        assert(evidence.interval == Some(interval));
                        assert(evidence.observed_at_ms == Some(observed_at_ms));
                        assert(interval_within_lookback_spec(
                            interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
                        ));
                        assert(evidence.dependency_scope == Some(scope));
                        assert(!dependency_scope_complete_spec(scope));
                        assert(evidence.active_counterexample != Some(true));
                        assert(classify_spec(CheckId::NatWithoutRouteReferences, evidence, price)
                            == Decision::Unknown {
                                check: CheckId::NatWithoutRouteReferences,
                                reason: UnknownReason::IncompleteDependencyScope,
                            });
                    }
                    return unknown(check, UnknownReason::IncompleteDependencyScope);
                }
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    reveal(policy_spec);
                    reveal(dependency_scope_complete_spec);
                    assert(policy == policy_spec(CheckId::NatWithoutRouteReferences));
                    assert(evidence.subject == Some(subject));
                    assert(evidence.kind == Some(kind));
                    assert(kind_matches_policy_spec(CheckId::NatWithoutRouteReferences, kind));
                    assert(kind == NetworkKind::NatGateway) by {
                        reveal(kind_matches_policy_spec);
                    }
                    assert(evidence.interval == Some(interval));
                    assert(evidence.observed_at_ms == Some(observed_at_ms));
                    assert(interval_within_lookback_spec(
                        interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
                    ));
                    assert(evidence.dependency_scope == Some(scope));
                    assert(!dependency_scope_complete_spec(scope));
                    assert(evidence.active_counterexample == Some(true));
                    assert(classify_spec(CheckId::NatWithoutRouteReferences, evidence, price)
                        == Decision::NoMatch);
                }
                return Decision::NoMatch;
            }
        }
    }
    let Some(source) = evidence.source else {
        return unknown(check, UnknownReason::MissingSource);
    };
    if !source_matches_policy(check, source) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(policy_spec);
            assert(policy == policy_spec(check));
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(kind_matches_policy_spec(check, kind));
            assert(evidence.interval == Some(interval));
            assert(evidence.observed_at_ms == Some(observed_at_ms));
            assert(evidence.dependency_scope == Some(DependencyScope::Complete));
            assert(evidence.source == Some(source));
            assert(!source_matches_policy_spec(check, source));
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::WrongSource });
        }
        return unknown(check, UnknownReason::WrongSource);
    }
    let Some(provenance) = evidence.provenance else {
        return unknown(check, UnknownReason::MissingProvenance);
    };
    if !provenance_observed(provenance) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(kind_matches_policy_spec(check, kind));
            assert(evidence.interval == Some(interval));
            assert(evidence.observed_at_ms == Some(observed_at_ms));
            assert(dependency_scope_complete_spec(scope));
            assert(source_matches_policy_spec(check, source));
            assert(evidence.provenance == Some(provenance));
            assert(!provenance_observed_spec(provenance));
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::UnverifiedProvenance });
        }
        return unknown(check, UnknownReason::UnverifiedProvenance);
    }
    let Some(unit) = evidence.unit else {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(kind_matches_policy_spec(check, kind));
            assert(evidence.interval == Some(interval));
            assert(evidence.observed_at_ms == Some(observed_at_ms));
            assert(dependency_scope_complete_spec(scope));
            assert(source_matches_policy_spec(check, source));
            assert(evidence.provenance == Some(provenance));
            assert(provenance_observed_spec(provenance));
            assert(evidence.unit == None);
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::MissingUnit });
        }
        return unknown(check, UnknownReason::MissingUnit);
    };
    if !unit_matches_policy(check, unit) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(kind_matches_policy_spec(check, kind));
            assert(evidence.interval == Some(interval));
            assert(evidence.observed_at_ms == Some(observed_at_ms));
            assert(dependency_scope_complete_spec(scope));
            assert(source_matches_policy_spec(check, source));
            assert(evidence.provenance == Some(provenance));
            assert(provenance_observed_spec(provenance));
            assert(evidence.unit == Some(unit));
            assert(!unit_matches_policy_spec(check, unit));
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::WrongUnit });
        }
        return unknown(check, UnknownReason::WrongUnit);
    }
    let Some(quantity) = evidence.quantity else {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(kind_matches_policy_spec(check, kind));
            assert(evidence.interval == Some(interval));
            assert(evidence.observed_at_ms == Some(observed_at_ms));
            assert(dependency_scope_complete_spec(scope));
            assert(source_matches_policy_spec(check, source));
            assert(evidence.provenance == Some(provenance));
            assert(provenance_observed_spec(provenance));
            assert(evidence.unit == Some(unit));
            assert(unit_matches_policy_spec(check, unit));
            assert(evidence.quantity == None);
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::MissingQuantity });
        }
        return unknown(check, UnknownReason::MissingQuantity);
    };
    if quantity < 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(kind_matches_policy_spec(check, kind));
            assert(evidence.interval == Some(interval));
            assert(evidence.observed_at_ms == Some(observed_at_ms));
            assert(dependency_scope_complete_spec(scope));
            assert(source_matches_policy_spec(check, source));
            assert(evidence.provenance == Some(provenance));
            assert(provenance_observed_spec(provenance));
            assert(evidence.unit == Some(unit));
            assert(unit_matches_policy_spec(check, unit));
            assert(evidence.quantity == Some(quantity));
            assert(quantity < 0);
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::InvalidQuantity });
        }
        return unknown(check, UnknownReason::InvalidQuantity);
    }
    let Some(protection) = evidence.protection else {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            assert(evidence.subject == Some(subject));
            assert(evidence.kind == Some(kind));
            assert(kind_matches_policy_spec(check, kind));
            assert(evidence.interval == Some(interval));
            assert(evidence.observed_at_ms == Some(observed_at_ms));
            assert(dependency_scope_complete_spec(scope));
            assert(source_matches_policy_spec(check, source));
            assert(evidence.provenance == Some(provenance));
            assert(provenance_observed_spec(provenance));
            assert(evidence.unit == Some(unit));
            assert(unit_matches_policy_spec(check, unit));
            assert(evidence.quantity == Some(quantity));
            assert(evidence.protection == None);
            assert(classify_spec(check, evidence, price)
                == Decision::Unknown { check, reason: UnknownReason::MissingProtection });
        }
        return unknown(check, UnknownReason::MissingProtection);
    };
    #[cfg(inventory_verus)]
    proof! { reveal(signal_spec); }
    let signal = match check {
        CheckId::UnassociatedElasticIp => match evidence.association {
            None => return unknown(check, UnknownReason::MissingSignal),
            Some(Association::Associated) => {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    reveal(policy_spec);
                    reveal(signal_spec);
                    assert(policy == policy_spec(check));
                    assert(evidence.subject == Some(subject));
                    assert(evidence.kind == Some(kind));
                    assert(kind_matches_policy_spec(check, kind));
                    assert(evidence.interval == Some(interval));
                    assert(evidence.observed_at_ms == Some(observed_at_ms));
                    assert(evidence.dependency_scope == Some(DependencyScope::Complete));
                    assert(evidence.source == Some(source));
                    assert(evidence.provenance == Some(provenance));
                    assert(evidence.unit == Some(unit));
                    assert(evidence.quantity == Some(quantity));
                    assert(evidence.protection == Some(protection));
                    assert(signal_spec(check, evidence) == Err(Decision::NoMatch));
                    assert(classify_spec(check, evidence, price) == Decision::NoMatch);
                }
                return Decision::NoMatch;
            }
            Some(Association::Unassociated) => Signal::UnassociatedElasticIp,
        },
        CheckId::NatWithoutRouteReferences => match evidence.route_references {
            None => return unknown(check, UnknownReason::MissingSignal),
            Some(0) => Signal::NatWithoutRouteReferences,
            Some(_) => {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    reveal(policy_spec);
                    reveal(signal_spec);
                    assert(policy == policy_spec(check));
                    assert(evidence.subject == Some(subject));
                    assert(evidence.kind == Some(kind));
                    assert(kind_matches_policy_spec(check, kind));
                    assert(evidence.interval == Some(interval));
                    assert(evidence.observed_at_ms == Some(observed_at_ms));
                    assert(evidence.dependency_scope == Some(DependencyScope::Complete));
                    assert(evidence.source == Some(source));
                    assert(evidence.provenance == Some(provenance));
                    assert(evidence.unit == Some(unit));
                    assert(evidence.quantity == Some(quantity));
                    assert(evidence.protection == Some(protection));
                    assert(signal_spec(check, evidence) == Err(Decision::NoMatch));
                    assert(classify_spec(check, evidence, price) == Decision::NoMatch);
                }
                return Decision::NoMatch;
            }
        },
    };
    match evidence.active_counterexample {
        None => return unknown(check, UnknownReason::MissingActiveCounterexample),
        Some(true) => return Decision::NoMatch,
        Some(false) => {}
    }
    let bound = EvidenceBinding {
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
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_spec);
        reveal(classify_spec_bound);
        reveal(policy_spec);
        assert(policy == policy_spec(check));
        assert(evidence.subject == Some(subject));
        assert(evidence.kind == Some(kind));
        assert(kind_matches_policy_spec(check, kind));
        assert(evidence.interval == Some(interval));
        assert(evidence.observed_at_ms == Some(observed_at_ms));
        assert(interval_within_lookback_spec(
            interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms,
        ));
        assert(evidence.dependency_scope == Some(scope));
        assert(dependency_scope_complete_spec(scope));
        assert(evidence.source == Some(source));
        assert(source_matches_policy_spec(check, source));
        assert(evidence.provenance == Some(provenance));
        assert(provenance_observed_spec(provenance));
        assert(evidence.unit == Some(unit));
        assert(unit_matches_policy_spec(check, unit));
        assert(evidence.quantity == Some(quantity));
        assert(evidence.protection == Some(protection));
        assert(protection == Protection::Unprotected
            || protection == Protection::Protected
            || protection == Protection::RetentionBlocked);
        assert(evidence.active_counterexample == Some(false));
        assert(signal_spec(check, evidence) == Ok(signal));
        assert(classify_spec(check, evidence, price) == classify_spec_bound(
            check, evidence, price, policy, subject, kind, signal, interval, unit, source,
            provenance, quantity, protection,
        ));
        assert(bound == EvidenceBinding {
            check, subject, kind, signal, interval, unit, source, provenance, quantity, protection,
        });
        assert(evidence.active_counterexample == Some(false));
    }
    match protection {
        Protection::Protected => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_spec_bound);
                assert(protection == Protection::Protected);
                assert(evidence.active_counterexample == Some(false));
                assert(evidence.protection == Some(Protection::Protected));
                assert(bound == EvidenceBinding {
                    check, subject, kind, signal, interval, unit, source, provenance, quantity, protection,
                });
                assert(classify_spec_bound(
                    check, evidence, price, policy, subject, kind, signal, interval, unit,
                    source, provenance, quantity, protection,
                ) == Decision::Protected { evidence: bound }) by {
                    reveal(classify_spec_bound);
                }
            }
            return Decision::Protected { evidence: bound };
        }
        Protection::RetentionBlocked => {
            #[cfg(inventory_verus)]
            proof! {
                reveal(classify_spec_bound);
                assert(protection == Protection::RetentionBlocked);
                assert(evidence.active_counterexample == Some(false));
                assert(evidence.protection == Some(Protection::RetentionBlocked));
                assert(bound == EvidenceBinding {
                    check, subject, kind, signal, interval, unit, source, provenance, quantity, protection,
                });
                assert(classify_spec_bound(
                    check, evidence, price, policy, subject, kind, signal, interval, unit,
                    source, provenance, quantity, protection,
                ) == Decision::Protected { evidence: bound }) by {
                    reveal(classify_spec_bound);
                }
            }
            return Decision::Protected { evidence: bound };
        }
        Protection::Unprotected => {}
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
            if !price_observation_matches(observation, check, subject, interval, quantity, unit) {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    reveal(classify_spec_bound);
                    assert(evidence.active_counterexample == Some(false));
                    assert(evidence.protection == Some(Protection::Unprotected));
                    assert(evidence.protection == Some(protection));
                    assert(protection == Protection::Unprotected);
                    assert(price == PriceEvidence::Priced(observation));
                    assert(!price_observation_matches_spec(
                        observation, check, subject, interval, quantity, unit,
                    ));
                    assert(classify_spec_bound(
                        check, evidence, price, policy, subject, kind, signal, interval, unit,
                        source, provenance, quantity, protection,
                    ) == Decision::Unknown {
                        check,
                        reason: UnknownReason::PriceEvidenceMismatch,
                    }) by {
                        reveal(classify_spec_bound);
                    }
                    assert(classify_spec(check, evidence, price)
                        == classify_spec_bound(
                            check, evidence, price, policy, subject, kind, signal, interval,
                            unit, source, provenance, quantity, protection,
                        ));
                }
                return unknown(check, UnknownReason::PriceEvidenceMismatch);
            }
            if observation.amount < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    reveal(classify_spec_bound);
                    assert(evidence.active_counterexample == Some(false));
                    assert(evidence.protection == Some(Protection::Unprotected));
                    assert(evidence.protection == Some(protection));
                    assert(protection == Protection::Unprotected);
                    assert(observation.amount < 0);
                    assert(price == PriceEvidence::Priced(observation));
                    assert(price_observation_matches_spec(
                        observation, check, subject, interval, quantity, unit,
                    ));
                    assert(classify_spec_bound(
                        check, evidence, price, policy, subject, kind, signal, interval, unit,
                        source, provenance, quantity, protection,
                    ) == Decision::Unknown {
                        check,
                        reason: UnknownReason::InvalidPriceAmount,
                    }) by {
                        reveal(classify_spec_bound);
                    }
                    assert(classify_spec(check, evidence, price)
                        == classify_spec_bound(
                            check, evidence, price, policy, subject, kind, signal, interval,
                            unit, source, provenance, quantity, protection,
                        ));
                }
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
    pub open spec fn provenance_observed_spec(provenance: Provenance) -> bool {
        match provenance {
            Provenance::Observed => true,
            Provenance::Derived | Provenance::Unknown => false,
        }
    }

    pub open spec fn unit_matches_policy_spec(_check: CheckId, unit: Unit) -> bool {
        match unit {
            Unit::Hours => true,
            Unit::Other => false,
        }
    }

    pub open spec fn dependency_scope_complete_spec(scope: DependencyScope) -> bool {
        match scope {
            DependencyScope::Complete => true,
            DependencyScope::Partial => false,
        }
    }

    pub open spec fn source_matches_policy_spec(check: CheckId, source: Source) -> bool {
        match (check, source) {
            (CheckId::UnassociatedElasticIp, Source::Ec2Addresses)
            | (CheckId::NatWithoutRouteReferences, Source::Ec2NatGateways) => true,
            _ => false,
        }
    }

    pub open spec fn kind_matches_policy_spec(check: CheckId, kind: NetworkKind) -> bool {
        match (check, kind) {
            (CheckId::UnassociatedElasticIp, NetworkKind::ElasticIp)
            | (CheckId::NatWithoutRouteReferences, NetworkKind::NatGateway) => true,
            _ => false,
        }
    }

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
                Some(kind) => if !kind_matches_policy_spec(check, kind) {
                    Decision::NoMatch
                } else {
                    match evidence.interval {
                    None => Decision::Unknown { check, reason: UnknownReason::MissingInterval },
                    Some(interval) => match evidence.observed_at_ms {
                        None => Decision::Unknown { check, reason: UnknownReason::MissingObservationTime },
                        Some(observed_at_ms) if !interval_within_lookback_spec(
                            interval.start_ms, interval.end_ms, observed_at_ms, policy.lookback_ms
                        ) => Decision::Unknown { check, reason: UnknownReason::InvalidInterval },
                        Some(_) => match evidence.dependency_scope {
                            None => if check == CheckId::NatWithoutRouteReferences
                                && evidence.active_counterexample == Some(true)
                            {
                                Decision::NoMatch
                            } else {
                                Decision::Unknown { check, reason: UnknownReason::MissingDependencyScope }
                            },
                            Some(scope) => if !dependency_scope_complete_spec(scope) {
                                if check == CheckId::NatWithoutRouteReferences
                                    && evidence.active_counterexample == Some(true)
                                {
                                    Decision::NoMatch
                                } else {
                                    Decision::Unknown { check, reason: UnknownReason::IncompleteDependencyScope }
                                }
                            } else { match evidence.source {
                                None => Decision::Unknown { check, reason: UnknownReason::MissingSource },
                                Some(source) => if !source_matches_policy_spec(check, source) {
                                    Decision::Unknown { check, reason: UnknownReason::WrongSource }
                                } else { match evidence.provenance {
                                    None => Decision::Unknown { check, reason: UnknownReason::MissingProvenance },
                                    Some(provenance) => if !provenance_observed_spec(provenance) {
                                        Decision::Unknown { check, reason: UnknownReason::UnverifiedProvenance }
                                    } else { match evidence.unit {
                                        None => Decision::Unknown { check, reason: UnknownReason::MissingUnit },
                                        Some(unit) => if !unit_matches_policy_spec(check, unit) {
                                            Decision::Unknown { check, reason: UnknownReason::WrongUnit }
                                        } else { match evidence.quantity {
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

    pub open spec fn price_observation_matches_spec(
        observation: PriceObservation,
        check: CheckId,
        subject: u64,
        interval: Interval,
        quantity: i128,
        unit: Unit,
    ) -> bool {
        match (observation.check, check) {
            (CheckId::UnassociatedElasticIp, CheckId::UnassociatedElasticIp)
            | (CheckId::NatWithoutRouteReferences, CheckId::NatWithoutRouteReferences) => {
                (match observation.subject {
                    Some(observed_subject) => observed_subject == subject,
                    None => false,
                })
                && (match observation.interval {
                    Some(observed_interval) => {
                        observed_interval.start_ms == interval.start_ms
                            && observed_interval.end_ms == interval.end_ms
                    }
                    None => false,
                })
                && (match observation.quantity {
                    Some(observed_quantity) => observed_quantity == quantity,
                    None => false,
                })
                && (match (observation.unit, unit) {
                    (Some(Unit::Hours), Unit::Hours) => true,
                    _ => false,
                })
                && (match observation.source {
                    Some(Source::AwsPriceIndex) => true,
                    _ => false,
                })
                && (match observation.provenance {
                    Some(Provenance::Observed) => true,
                    _ => false,
                })
                && (match observation.currency {
                    CurrencyCode::Usd => true,
                    CurrencyCode::Other => false,
                })
            }
            _ => false,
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
            Some(false) => match evidence.protection {
                None => Decision::Unknown {
                    check,
                    reason: UnknownReason::MissingProtection,
                },
                Some(evidence_protection) => {
                    if evidence_protection != protection {
                        Decision::Unknown {
                            check,
                            reason: UnknownReason::MissingProtection,
                        }
                    } else {
                        match protection {
                            Protection::Protected | Protection::RetentionBlocked => {
                                Decision::Protected { evidence: bound }
                            }
                            Protection::Unprotected => match price {
                                PriceEvidence::Unpriced(reason) => Decision::NotAssessed {
                                    evidence: bound,
                                    reason,
                                },
                                PriceEvidence::Missing => Decision::NotAssessed {
                                    evidence: bound,
                                    reason: UnpricedReason::EvidenceUnavailable,
                                },
                                PriceEvidence::Priced(observation) => {
                                    if !price_observation_matches_spec(
                                        observation, check, subject, interval, quantity, unit,
                                    ) {
                                        Decision::Unknown {
                                            check,
                                            reason: UnknownReason::PriceEvidenceMismatch,
                                        }
                                    } else if observation.amount < 0 {
                                        Decision::Unknown {
                                            check,
                                            reason: UnknownReason::InvalidPriceAmount,
                                        }
                                    } else {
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
            },
        }
    }
}
