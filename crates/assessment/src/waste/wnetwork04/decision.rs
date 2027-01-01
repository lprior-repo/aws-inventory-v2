#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    FirewallEndpoint,
    Accelerator,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NetworkKind {
    FirewallEndpoint,
    Accelerator,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalState {
    Unattached,
    Attached,
    Unused,
    Active,
    Reserved,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreSignal {
    pub kind: NetworkKind,
    pub state: SignalState,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceState {
    Missing,
    Invalid,
    Valid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeState {
    Complete,
    Partial,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Unprotected,
    Protected,
    Retained,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantityState {
    Missing,
    InvalidUnit,
    Valid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceState {
    Missing,
    Invalid,
    Valid,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreInterval {
    pub start_ms: i64,
    pub end_ms: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: CheckId,
    pub kind: NetworkKind,
    pub threshold_minor: i128,
    pub lookback_ms: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const FIREWALL_POLICY: Policy = Policy {
    id: CheckId::FirewallEndpoint,
    kind: NetworkKind::FirewallEndpoint,
    threshold_minor: 100,
    lookback_ms: 86_400_000,
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const ACCELERATOR_POLICY: Policy = Policy {
    id: CheckId::Accelerator,
    kind: NetworkKind::Accelerator,
    threshold_minor: 100,
    lookback_ms: 2_592_000_000,
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICIES: [Policy; 2] = [FIREWALL_POLICY, ACCELERATOR_POLICY];

#[cfg(inventory_verus)]
verus! {
    pub open spec fn policy_spec(id: CheckId) -> Policy {
        match id {
            CheckId::FirewallEndpoint => FIREWALL_POLICY,
            CheckId::Accelerator => ACCELERATOR_POLICY,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(id)))]
#[must_use]
pub const fn policy(id: CheckId) -> Policy {
    match id {
        CheckId::FirewallEndpoint => FIREWALL_POLICY,
        CheckId::Accelerator => ACCELERATOR_POLICY,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreInput {
    pub subject_present: bool,
    pub kind: NetworkKind,
    pub signal: Option<CoreSignal>,
    pub source: EvidenceState,
    pub provenance: EvidenceState,
    pub interval: Option<CoreInterval>,
    pub scope: Option<ScopeState>,
    pub protection: Option<Protection>,
    pub quantity: QuantityState,
    pub price: PriceState,
    pub amount: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    IneligibleKind,
    IneligibleSignal,
    ActiveCounterexample,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::reflect)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingSubject,
    MissingSignal,
    UnknownSignal,
    MissingSource,
    InvalidSource,
    MissingProvenance,
    InvalidProvenance,
    MissingInterval,
    InvalidInterval,
    MissingDependencyScope,
    IncompleteDependencyScope,
    MissingProtection,
    UnknownProtection,
    MissingQuantity,
    InvalidUnit,
    MissingPrice,
    InvalidPrice,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreDecision {
    Priced { amount: i128 },
    BelowThreshold { amount: i128 },
    CredibleZero,
    NoMatch(NoMatchReason),
    NotAssessed(NotAssessedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionBlock {
    Protected,
    Retained,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreGuidance {
    Allowed,
    Protected,
    Retained,
    Unknown,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn interval_matches_spec(start_ms: i64, end_ms: i64, lookback_ms: i64) -> bool {
        end_ms > start_ms
            && end_ms as int - start_ms as int == lookback_ms as int
    }

    pub open spec fn interval_matches_exec(
        start_ms: i64,
        end_ms: i64,
        lookback_ms: i64,
        result: bool,
    ) -> bool {
        result == (end_ms > start_ms && end_ms - start_ms == lookback_ms)
    }

    pub open spec fn amount_has_savings_spec(amount: i128, threshold: i128) -> bool {
        amount > 0 && amount >= threshold
    }

    pub open spec fn guidance_allowed_spec(protection: Protection) -> bool {
        match protection {
            Protection::Unprotected => true,
            Protection::Protected => false,
            Protection::Retained => false,
            Protection::Unknown => false,
        }
    }

    pub open spec fn guidance_spec(protection: Protection) -> CoreGuidance {
        match protection {
            Protection::Unprotected => CoreGuidance::Allowed,
            Protection::Protected => CoreGuidance::Protected,
            Protection::Retained => CoreGuidance::Retained,
            Protection::Unknown => CoreGuidance::Unknown,
        }
    }

    pub open spec fn subject_kind_spec(policy: Policy, input: CoreInput) -> Result<(), CoreDecision> {
        if !input.subject_present {
            Err(CoreDecision::NotAssessed(NotAssessedReason::MissingSubject))
        } else if !matches!((input.kind, policy.kind),
            (NetworkKind::FirewallEndpoint, NetworkKind::FirewallEndpoint)
                | (NetworkKind::Accelerator, NetworkKind::Accelerator)) {
            Err(CoreDecision::NoMatch(NoMatchReason::IneligibleKind))
        } else {
            Ok(())
        }
    }

    pub open spec fn signal_spec(policy: Policy, signal: Option<CoreSignal>) -> Result<(), CoreDecision> {
        match signal {
            None => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingSignal)),
            Some(signal) => {
                if !matches!((signal.kind, policy.kind),
                    (NetworkKind::FirewallEndpoint, NetworkKind::FirewallEndpoint)
                        | (NetworkKind::Accelerator, NetworkKind::Accelerator))
                {
                    Err(CoreDecision::NoMatch(NoMatchReason::IneligibleKind))
                } else if matches!(signal.state, SignalState::Unknown) {
                    Err(CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal))
                } else {
                    let expected = match policy.id {
                        CheckId::FirewallEndpoint => SignalState::Unattached,
                        CheckId::Accelerator => SignalState::Unused,
                    };
                    if signal.state == expected {
                        Ok(())
                    } else {
                        let active = match (policy.id, signal.state) {
                            (CheckId::FirewallEndpoint, SignalState::Attached) => true,
                            (CheckId::Accelerator, SignalState::Active) => true,
                            _ => false,
                        };
                        Err(CoreDecision::NoMatch(if active {
                            NoMatchReason::ActiveCounterexample
                        } else {
                            NoMatchReason::IneligibleSignal
                        }))
                    }
                }
            }
        }
    }

    pub open spec fn sources_spec(source: EvidenceState, provenance: EvidenceState) -> Result<(), CoreDecision> {
        match source {
            EvidenceState::Missing => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingSource)),
            EvidenceState::Invalid => Err(CoreDecision::NotAssessed(NotAssessedReason::InvalidSource)),
            EvidenceState::Valid => match provenance {
                EvidenceState::Missing => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingProvenance)),
                EvidenceState::Invalid => Err(CoreDecision::NotAssessed(NotAssessedReason::InvalidProvenance)),
                EvidenceState::Valid => Ok(()),
            },
        }
    }

    pub open spec fn interval_spec(policy: Policy, interval: Option<CoreInterval>) -> Result<(), CoreDecision> {
        match interval {
            None => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingInterval)),
            Some(interval) => {
                if interval_matches_spec(interval.start_ms, interval.end_ms, policy.lookback_ms) {
                    Ok(())
                } else {
                    Err(CoreDecision::NotAssessed(NotAssessedReason::InvalidInterval))
                }
            }
        }
    }

    pub open spec fn scope_spec(scope: Option<ScopeState>) -> Result<(), CoreDecision> {
        match scope {
            None => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingDependencyScope)),
            Some(ScopeState::Complete) => Ok(()),
            Some(ScopeState::Partial) => Err(CoreDecision::NotAssessed(NotAssessedReason::IncompleteDependencyScope)),
            Some(ScopeState::Unknown) => Err(CoreDecision::NotAssessed(NotAssessedReason::IncompleteDependencyScope)),
        }
    }

    pub open spec fn protection_spec(protection: Option<Protection>) -> Result<(), CoreDecision> {
        match protection {
            None => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingProtection)),
            Some(Protection::Unknown) => Err(CoreDecision::NotAssessed(NotAssessedReason::UnknownProtection)),
            Some(_) => Ok(()),
        }
    }

    pub open spec fn quantity_spec(quantity: QuantityState) -> Result<(), CoreDecision> {
        match quantity {
            QuantityState::Missing => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingQuantity)),
            QuantityState::InvalidUnit => Err(CoreDecision::NotAssessed(NotAssessedReason::InvalidUnit)),
            QuantityState::Valid => Ok(()),
        }
    }

    pub open spec fn price_spec(price: PriceState) -> Result<(), CoreDecision> {
        match price {
            PriceState::Missing => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingPrice)),
            PriceState::Invalid => Err(CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)),
            PriceState::Valid => Ok(()),
        }
    }

    pub open spec fn preflight_spec(policy: Policy, input: CoreInput) -> Result<(), CoreDecision> {
        match subject_kind_spec(policy, input) {
            Err(decision) => Err(decision),
            Ok(()) => match input.signal {
                None => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingSignal)),
                Some(signal) if !matches!((signal.kind, policy.kind),
                    (NetworkKind::FirewallEndpoint, NetworkKind::FirewallEndpoint)
                        | (NetworkKind::Accelerator, NetworkKind::Accelerator)) => {
                    Err(CoreDecision::NoMatch(NoMatchReason::IneligibleKind))
                }
                Some(_) => match sources_spec(input.source, input.provenance) {
                    Err(decision) => Err(decision),
                    Ok(()) => match scope_spec(input.scope) {
                        Err(decision) => Err(decision),
                        Ok(()) => match interval_spec(policy, input.interval) {
                            Err(decision) => Err(decision),
                            Ok(()) => match signal_spec(policy, input.signal) {
                                Err(decision) => Err(decision),
                                Ok(()) => match protection_spec(input.protection) {
                                    Err(decision) => Err(decision),
                                    Ok(()) => match quantity_spec(input.quantity) {
                                        Err(decision) => Err(decision),
                                        Ok(()) => price_spec(input.price),
                                    },
                                },
                            },
                        },
                    },
                },
            },
        }
    }

    pub open spec fn finish_spec(policy: Policy, price: PriceState, amount: Option<i128>) -> CoreDecision {
        match price {
            PriceState::Missing => CoreDecision::NotAssessed(NotAssessedReason::MissingPrice),
            PriceState::Invalid => CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
            PriceState::Valid => match amount {
                None => CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
                Some(amount) => {
                    if amount < 0 {
                        CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
                    } else if amount == 0 {
                        CoreDecision::CredibleZero
                    } else if amount_has_savings_spec(amount, policy.threshold_minor) {
                        CoreDecision::Priced { amount }
                    } else {
                        CoreDecision::BelowThreshold { amount }
                    }
                }
            },
        }
    }

    pub open spec fn evaluate_spec(policy: Policy, input: CoreInput) -> CoreDecision {
        match preflight_spec(policy, input) {
            Err(decision) => decision,
            Ok(()) => finish_spec(policy, input.price, input.amount),
        }
    }

    pub open spec fn savings_amount_spec(decision: CoreDecision) -> Option<i128> {
        match decision {
            CoreDecision::Priced { amount } => Some(amount),
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures interval_matches_exec(start_ms, end_ms, lookback_ms, result)))]
pub fn interval_matches(start_ms: i64, end_ms: i64, lookback_ms: i64) -> bool {
    let valid_order = end_ms > start_ms;
    valid_order
        && i128::from(end_ms).checked_sub(i128::from(start_ms)) == Some(i128::from(lookback_ms))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(amount_has_savings_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (amount > 0 && amount >= threshold)))]
#[cfg_attr(flux, flux::sig(fn(amount: i128, threshold: i128) -> bool{result:
    result == (amount > 0 && amount >= threshold)
}))]
pub fn amount_has_savings(amount: i128, threshold: i128) -> bool {
    super::micros::meets_threshold(amount, threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(guidance_allowed_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == guidance_allowed_spec(protection)))]
#[cfg_attr(flux, flux::sig(fn(protection: Protection) -> bool{result:
    result == (protection == Protection::Unprotected)
}))]
pub fn guidance_allowed(protection: Protection) -> bool {
    match protection {
        Protection::Unprotected => true,
        Protection::Protected | Protection::Retained | Protection::Unknown => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == guidance_spec(protection)))]
pub fn guidance(protection: Protection) -> CoreGuidance {
    if guidance_allowed(protection) {
        return CoreGuidance::Allowed;
    }
    match protection {
        Protection::Protected => CoreGuidance::Protected,
        Protection::Retained => CoreGuidance::Retained,
        Protection::Unknown | Protection::Unprotected => CoreGuidance::Unknown,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(preflight_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == preflight_spec(policy, input)))]
pub fn preflight(policy: Policy, input: CoreInput) -> Result<(), CoreDecision> {
    if !input.subject_present {
        return Err(CoreDecision::NotAssessed(NotAssessedReason::MissingSubject));
    }
    if !matches!(
        (input.kind, policy.kind),
        (NetworkKind::FirewallEndpoint, NetworkKind::FirewallEndpoint)
            | (NetworkKind::Accelerator, NetworkKind::Accelerator)
    ) {
        return Err(CoreDecision::NoMatch(NoMatchReason::IneligibleKind));
    }
    let Some(signal) = input.signal else {
        return Err(CoreDecision::NotAssessed(NotAssessedReason::MissingSignal));
    };
    if !matches!(
        (signal.kind, policy.kind),
        (NetworkKind::FirewallEndpoint, NetworkKind::FirewallEndpoint)
            | (NetworkKind::Accelerator, NetworkKind::Accelerator)
    ) {
        return Err(CoreDecision::NoMatch(NoMatchReason::IneligibleKind));
    }
    match input.source {
        EvidenceState::Missing => {
            return Err(CoreDecision::NotAssessed(NotAssessedReason::MissingSource));
        }
        EvidenceState::Invalid => {
            return Err(CoreDecision::NotAssessed(NotAssessedReason::InvalidSource));
        }
        EvidenceState::Valid => {}
    }
    match input.provenance {
        EvidenceState::Missing => {
            return Err(CoreDecision::NotAssessed(
                NotAssessedReason::MissingProvenance,
            ));
        }
        EvidenceState::Invalid => {
            return Err(CoreDecision::NotAssessed(
                NotAssessedReason::InvalidProvenance,
            ));
        }
        EvidenceState::Valid => {}
    }
    match input.scope {
        None => {
            return Err(CoreDecision::NotAssessed(
                NotAssessedReason::MissingDependencyScope,
            ));
        }
        Some(ScopeState::Complete) => {}
        Some(ScopeState::Partial | ScopeState::Unknown) => {
            return Err(CoreDecision::NotAssessed(
                NotAssessedReason::IncompleteDependencyScope,
            ));
        }
    }
    let Some(interval) = input.interval else {
        return Err(CoreDecision::NotAssessed(
            NotAssessedReason::MissingInterval,
        ));
    };
    if !interval_matches(interval.start_ms, interval.end_ms, policy.lookback_ms) {
        return Err(CoreDecision::NotAssessed(
            NotAssessedReason::InvalidInterval,
        ));
    }
    let expected = match policy.id {
        CheckId::FirewallEndpoint => SignalState::Unattached,
        CheckId::Accelerator => SignalState::Unused,
    };
    if matches!(signal.state, SignalState::Unknown) {
        return Err(CoreDecision::NotAssessed(NotAssessedReason::UnknownSignal));
    }
    if !matches!(
        (signal.state, expected),
        (SignalState::Unattached, SignalState::Unattached)
            | (SignalState::Unused, SignalState::Unused)
    ) {
        let active = matches!(
            (policy.id, signal.state),
            (CheckId::FirewallEndpoint, SignalState::Attached)
                | (CheckId::Accelerator, SignalState::Active)
        );
        return Err(CoreDecision::NoMatch(if active {
            NoMatchReason::ActiveCounterexample
        } else {
            NoMatchReason::IneligibleSignal
        }));
    }
    match input.protection {
        None => {
            return Err(CoreDecision::NotAssessed(
                NotAssessedReason::MissingProtection,
            ));
        }
        Some(Protection::Unknown) => {
            return Err(CoreDecision::NotAssessed(
                NotAssessedReason::UnknownProtection,
            ));
        }
        Some(_) => {}
    }
    match input.quantity {
        QuantityState::Missing => {
            return Err(CoreDecision::NotAssessed(
                NotAssessedReason::MissingQuantity,
            ));
        }
        QuantityState::InvalidUnit => {
            return Err(CoreDecision::NotAssessed(NotAssessedReason::InvalidUnit));
        }
        QuantityState::Valid => {}
    }
    match input.price {
        PriceState::Missing => Err(CoreDecision::NotAssessed(NotAssessedReason::MissingPrice)),
        PriceState::Invalid => Err(CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)),
        PriceState::Valid => Ok(()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(finish_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == finish_spec(policy, price, amount)))]
pub fn finish(policy: Policy, price: PriceState, amount: Option<i128>) -> CoreDecision {
    match price {
        PriceState::Missing => CoreDecision::NotAssessed(NotAssessedReason::MissingPrice),
        PriceState::Invalid => CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice),
        PriceState::Valid => {
            let Some(present_amount) = amount else {
                return CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice);
            };
            if present_amount < 0 {
                CoreDecision::NotAssessed(NotAssessedReason::InvalidPrice)
            } else if present_amount == 0 {
                CoreDecision::CredibleZero
            } else if amount_has_savings(present_amount, policy.threshold_minor) {
                CoreDecision::Priced {
                    amount: present_amount,
                }
            } else {
                CoreDecision::BelowThreshold {
                    amount: present_amount,
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(evaluate_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evaluate_spec(policy, input)))]
pub fn evaluate_core(policy: Policy, input: CoreInput) -> CoreDecision {
    match preflight(policy, input) {
        Err(decision) => decision,
        Ok(()) => finish(policy, input.price, input.amount),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(savings_amount_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == savings_amount_spec(decision)))]
pub const fn savings_amount(decision: CoreDecision) -> Option<i128> {
    match decision {
        CoreDecision::Priced { amount } => Some(amount),
        CoreDecision::BelowThreshold { .. }
        | CoreDecision::CredibleZero
        | CoreDecision::NoMatch(_)
        | CoreDecision::NotAssessed(_) => None,
    }
}
