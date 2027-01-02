#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
macro_rules! balancing_core {
    ($($item:item)*) => { verus! { $($item)* } };
}

#[cfg(not(inventory_verus))]
macro_rules! balancing_core {
    ($($item:item)*) => { $($item)* };
}

#[path = "wbalancing02/flux_core.rs"]
mod flux_core;

#[cfg(not(inventory_verus))]
mod batch;
#[cfg(not(inventory_verus))]
mod consumer;
#[cfg(not(inventory_verus))]
mod generation;
#[cfg(not(inventory_verus))]
mod log;
#[cfg(not(inventory_verus))]
mod metadata;
#[cfg(not(inventory_verus))]
mod price;
#[cfg(not(inventory_verus))]
pub use batch::{MAX_BATCH_INPUTS, record_batch};
#[cfg(not(inventory_verus))]
pub use consumer::{MAX_REPORT_FINDINGS, savings_report_csv};
#[cfg(not(inventory_verus))]
pub use log::BalancingLog;
#[cfg(not(inventory_verus))]
pub use metadata::{PolicyInfo, policy_info};
#[cfg(not(inventory_verus))]
pub use price::BalancingPrice;

balancing_core! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum CheckId {
        ZeroRequests,
        ZeroConnections,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum BalancerKind {
        Application,
        Network,
        Gateway,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Signal {
        Requests,
        NewFlows,
        Other,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum AwsSource {
        CloudWatch,
        Other,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Unit {
        Count,
        Other,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Provenance {
        VerifiedRequests,
        VerifiedNewFlows,
        Unverified,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Scope {
        Known,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Completeness {
        Complete,
        Partial,
        Missing,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Protection {
        None,
        Protected,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Retention {
        None,
        Required,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Component {
        LoadBalancer,
        Other,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Interval {
        pub start_ms: u64,
        pub end_ms: u64,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Observation {
        pub kind: BalancerKind,
        pub signal: Signal,
        pub source: AwsSource,
        pub unit: Unit,
        pub value: Option<u64>,
        pub interval: Option<Interval>,
        pub observed_at_ms: u64,
        pub scope: Scope,
        pub provenance: Provenance,
        pub completeness: Completeness,
        pub conflicts: u32,
        pub protection: Protection,
        pub retention: Retention,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct PriceEvidence {
        pub component: Option<Component>,
        pub hours_scaled: Option<i128>,
        pub amount_micros: Option<i128>,
        pub amount_precise: bool,
        pub currency_usd: bool,
        pub unpriced: bool,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum UnknownReason {
        MissingValue,
        MissingInterval,
        InvalidInterval,
        UnknownScope,
        UnverifiedProvenance,
        MissingEvidence,
        PartialEvidence,
        UnknownEvidence,
        ConflictingEvidence,
        SourceMismatch,
        UnitMismatch,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PriceReason {
        Unpriced,
        ComponentMissing,
        ComponentMismatch,
        MissingQuantity,
        InvalidQuantity,
        QuantityMismatch,
        MissingAmount,
        InvalidAmount,
        AmountPrecision,
        CurrencyMismatch,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Exclusion {
        Protection,
        Retention,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PolicyExclusions {
        ProtectionAndRetention,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Amount {
        Priced { usd_micros: i128 },
        NotAssessed(PriceReason),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct MatchedFinding {
        pub component: Component,
        pub amount: Amount,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Classification {
        Matched(MatchedFinding),
        NotMatched,
        Unknown(UnknownReason),
        Excluded(Exclusion),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Remediation {
        ReviewDependenciesThenRemove,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Policy {
        pub id: CheckId,
        pub eligible_kind: BalancerKind,
        pub signal: Signal,
        pub source: AwsSource,
        pub unit: Unit,
        pub threshold: u64,
        pub lookback_ms: u64,
        pub exclusions: PolicyExclusions,
        pub remediation: Remediation,
    }

    pub const LOOKBACK_MS: u64 = 604_800_000;
    pub const HOUR_MS: u64 = 3_600_000;
    pub const DECIMAL_SCALE: i128 = 10_000_000_000;

    pub const POLICIES: [Policy; 2] = [
        Policy {
            id: CheckId::ZeroRequests,
            eligible_kind: BalancerKind::Application,
            signal: Signal::Requests,
            source: AwsSource::CloudWatch,
            unit: Unit::Count,
            threshold: 0,
            lookback_ms: LOOKBACK_MS,
            exclusions: PolicyExclusions::ProtectionAndRetention,
            remediation: Remediation::ReviewDependenciesThenRemove,
        },
        Policy {
            id: CheckId::ZeroConnections,
            eligible_kind: BalancerKind::Network,
            signal: Signal::NewFlows,
            source: AwsSource::CloudWatch,
            unit: Unit::Count,
            threshold: 0,
            lookback_ms: LOOKBACK_MS,
            exclusions: PolicyExclusions::ProtectionAndRetention,
            remediation: Remediation::ReviewDependenciesThenRemove,
        },
    ];
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(id)))]
#[must_use]
pub fn policy(id: CheckId) -> Policy {
    #[cfg(inventory_verus)]
    proof! {
        reveal(policy_spec);
    }
    match id {
        CheckId::ZeroRequests => POLICIES[0],
        CheckId::ZeroConnections => POLICIES[1],
    }
}

#[cfg_attr(flux, flux::sig(fn(value: u64, threshold: u64) -> bool[value == threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value == threshold)))]
#[must_use]
pub fn threshold_matches(value: u64, threshold: u64) -> bool {
    value == threshold
}

#[cfg_attr(flux, flux::sig(fn(start: u64, end: u64, lookback: u64) -> bool[
        lookback > 0 && end > start && end - start == lookback
    ]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(interval_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_spec(start, end, lookback)))]
#[must_use]
pub fn interval_matches(start: u64, end: u64, lookback: u64) -> bool {
    flux_core::interval_matches(start, end, lookback)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(expected_hours_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == expected_hours_spec(id)))]
#[must_use]
pub fn expected_hours_scaled(id: CheckId) -> i128 {
    #[cfg(inventory_verus)]
    proof! {
        reveal(expected_hours_spec);
    }
    match id {
        CheckId::ZeroRequests | CheckId::ZeroConnections => flux_core::expected_hours_scaled(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(price_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_spec(id, *price)))]
fn price_amount(id: CheckId, price: &PriceEvidence) -> Amount {
    if price.unpriced {
        return Amount::NotAssessed(PriceReason::Unpriced);
    }
    match price.component {
        None => return Amount::NotAssessed(PriceReason::ComponentMissing),
        Some(Component::Other) => return Amount::NotAssessed(PriceReason::ComponentMismatch),
        Some(Component::LoadBalancer) => {}
    }
    let Some(hours) = price.hours_scaled else {
        return Amount::NotAssessed(PriceReason::MissingQuantity);
    };
    if hours <= 0 {
        return Amount::NotAssessed(PriceReason::InvalidQuantity);
    }
    if hours != expected_hours_scaled(id) {
        return Amount::NotAssessed(PriceReason::QuantityMismatch);
    }
    let Some(amount) = price.amount_micros else {
        return Amount::NotAssessed(PriceReason::MissingAmount);
    };
    if amount < 0 {
        return Amount::NotAssessed(PriceReason::InvalidAmount);
    }
    if !price.amount_precise {
        return Amount::NotAssessed(PriceReason::AmountPrecision);
    }
    if !price.currency_usd {
        return Amount::NotAssessed(PriceReason::CurrencyMismatch);
    }
    Amount::Priced { usd_micros: amount }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == identity_failure_spec(id, observation)))]
fn identity_failure(id: CheckId, observation: Observation) -> Option<Classification> {
    let policy = policy(id);
    #[cfg(inventory_verus)]
    proof! {
        assert(policy == policy_spec(id));
    }
    if observation.kind != policy.eligible_kind || observation.signal != policy.signal {
        return Some(Classification::NotMatched);
    }
    if observation.source != policy.source {
        return Some(Classification::Unknown(UnknownReason::SourceMismatch));
    }
    if observation.unit != policy.unit {
        return Some(Classification::Unknown(UnknownReason::UnitMismatch));
    }
    let expected_provenance = match id {
        CheckId::ZeroRequests => Provenance::VerifiedRequests,
        CheckId::ZeroConnections => Provenance::VerifiedNewFlows,
    };
    if observation.provenance != expected_provenance {
        return Some(Classification::Unknown(UnknownReason::UnverifiedProvenance));
    }
    if observation.scope != Scope::Known {
        return Some(Classification::Unknown(UnknownReason::UnknownScope));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evidence_failure_spec(observation)))]
fn evidence_failure(observation: Observation) -> Option<Classification> {
    match observation.completeness {
        Completeness::Complete => {}
        Completeness::Partial => {
            return Some(Classification::Unknown(UnknownReason::PartialEvidence));
        }
        Completeness::Missing => {
            return Some(Classification::Unknown(UnknownReason::MissingEvidence));
        }
        Completeness::Unknown => {
            return Some(Classification::Unknown(UnknownReason::UnknownEvidence));
        }
    }
    if observation.conflicts != 0 {
        return Some(Classification::Unknown(UnknownReason::ConflictingEvidence));
    }
    if observation.value.is_none() {
        return Some(Classification::Unknown(UnknownReason::MissingValue));
    }
    if observation.interval.is_none() {
        return Some(Classification::Unknown(UnknownReason::MissingInterval));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == measured_failure_spec(id, observation)))]
fn measured_failure(id: CheckId, observation: Observation) -> Option<Classification> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(measured_failure_spec);
        reveal(policy_spec);
        reveal(interval_spec);
    }
    let Some(value) = observation.value else {
        return Some(Classification::Unknown(UnknownReason::MissingValue));
    };
    let Some(interval) = observation.interval else {
        return Some(Classification::Unknown(UnknownReason::MissingInterval));
    };
    let complete_window = match id {
        CheckId::ZeroRequests => flux_core::zero_requests_window_matches(
            interval.start_ms,
            interval.end_ms,
            observation.observed_at_ms,
        ),
        CheckId::ZeroConnections => flux_core::zero_connections_window_matches(
            interval.start_ms,
            interval.end_ms,
            observation.observed_at_ms,
        ),
    };
    if !complete_window {
        return Some(Classification::Unknown(UnknownReason::InvalidInterval));
    }
    let threshold_matches = match id {
        CheckId::ZeroRequests => flux_core::zero_requests_threshold_matches(value),
        CheckId::ZeroConnections => flux_core::zero_connections_threshold_matches(value),
    };
    if !threshold_matches {
        return Some(Classification::NotMatched);
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == exclusion_failure_spec(observation)))]
fn exclusion_failure(observation: Observation) -> Option<Classification> {
    if observation.protection == Protection::Protected {
        return Some(Classification::Excluded(Exclusion::Protection));
    }
    if observation.retention == Retention::Required {
        return Some(Classification::Excluded(Exclusion::Retention));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(id, observation, price)))]
#[must_use]
pub fn classify(id: CheckId, observation: Observation, price: PriceEvidence) -> Classification {
    let result = if let Some(failure) = identity_failure(id, observation) {
        failure
    } else if let Some(failure) = evidence_failure(observation) {
        failure
    } else if let Some(failure) = measured_failure(id, observation) {
        failure
    } else if let Some(failure) = exclusion_failure(observation) {
        failure
    } else {
        Classification::Matched(MatchedFinding {
            component: Component::LoadBalancer,
            amount: price_amount(id, &price),
        })
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_spec);
        reveal(identity_failure_spec);
        reveal(evidence_failure_spec);
        reveal(measured_failure_spec);
        reveal(exclusion_failure_spec);
        reveal(policy_spec);
        reveal(interval_spec);
        reveal(price_spec);
        assert(result == classify_spec(id, observation, price));
    }
    result
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn policy_spec(id: CheckId) -> Policy {
        match id {
            CheckId::ZeroRequests => Policy {
                id: CheckId::ZeroRequests,
                eligible_kind: BalancerKind::Application,
            signal: Signal::Requests,
            source: AwsSource::CloudWatch,
            unit: Unit::Count,
            threshold: 0,
            lookback_ms: LOOKBACK_MS,
                exclusions: PolicyExclusions::ProtectionAndRetention,
                remediation: Remediation::ReviewDependenciesThenRemove,
            },
            CheckId::ZeroConnections => Policy {
                id: CheckId::ZeroConnections,
                eligible_kind: BalancerKind::Network,
            signal: Signal::NewFlows,
            source: AwsSource::CloudWatch,
            unit: Unit::Count,
            threshold: 0,
            lookback_ms: LOOKBACK_MS,
                exclusions: PolicyExclusions::ProtectionAndRetention,
                remediation: Remediation::ReviewDependenciesThenRemove,
            },
        }
    }

    pub open spec fn expected_hours_spec(_id: CheckId) -> i128 {
        1_680_000_000_000i128
    }

    pub open spec fn interval_spec(start: u64, end: u64, lookback: u64) -> bool {
        end > start && (end as int) - (start as int) == lookback as int
    }

    pub open spec fn price_spec(id: CheckId, price: PriceEvidence) -> Amount {
        if price.unpriced {
            Amount::NotAssessed(PriceReason::Unpriced)
        } else {
            match price.component {
                None => Amount::NotAssessed(PriceReason::ComponentMissing),
                Some(component) if component != Component::LoadBalancer => {
                    Amount::NotAssessed(PriceReason::ComponentMismatch)
                }
                Some(_) => match price.hours_scaled {
                    None => Amount::NotAssessed(PriceReason::MissingQuantity),
                    Some(hours) if hours <= 0 => Amount::NotAssessed(PriceReason::InvalidQuantity),
                    Some(hours) if hours != expected_hours_spec(id) => {
                        Amount::NotAssessed(PriceReason::QuantityMismatch)
                    }
                    Some(_) => match price.amount_micros {
                        None => Amount::NotAssessed(PriceReason::MissingAmount),
                        Some(amount) if amount < 0 => Amount::NotAssessed(PriceReason::InvalidAmount),
                        Some(_) if !price.amount_precise => {
                            Amount::NotAssessed(PriceReason::AmountPrecision)
                        }
                        Some(_) if !price.currency_usd => {
                            Amount::NotAssessed(PriceReason::CurrencyMismatch)
                        }
                        Some(amount) => Amount::Priced { usd_micros: amount },
                    },
                },
            }
        }
    }

    pub open spec fn expected_provenance_spec(id: CheckId) -> Provenance {
        match id {
            CheckId::ZeroRequests => Provenance::VerifiedRequests,
            CheckId::ZeroConnections => Provenance::VerifiedNewFlows,
        }
    }

    pub open spec fn identity_failure_spec(
        id: CheckId,
        observed: Observation,
    ) -> Option<Classification> {
        let policy = policy_spec(id);
        if observed.kind != policy.eligible_kind || observed.signal != policy.signal {
            Some(Classification::NotMatched)
        } else if observed.source != policy.source {
            Some(Classification::Unknown(UnknownReason::SourceMismatch))
        } else if observed.unit != policy.unit {
            Some(Classification::Unknown(UnknownReason::UnitMismatch))
        } else if observed.provenance != expected_provenance_spec(id) {
            Some(Classification::Unknown(UnknownReason::UnverifiedProvenance))
        } else if observed.scope != Scope::Known {
            Some(Classification::Unknown(UnknownReason::UnknownScope))
        } else {
            None
        }
    }

    pub open spec fn evidence_failure_spec(observed: Observation) -> Option<Classification> {
        if observed.completeness != Completeness::Complete {
            match observed.completeness {
                Completeness::Partial => {
                    Some(Classification::Unknown(UnknownReason::PartialEvidence))
                }
                Completeness::Missing => {
                    Some(Classification::Unknown(UnknownReason::MissingEvidence))
                }
                Completeness::Unknown => {
                    Some(Classification::Unknown(UnknownReason::UnknownEvidence))
                }
                Completeness::Complete => Some(Classification::NotMatched),
            }
        } else if observed.conflicts != 0 {
            Some(Classification::Unknown(UnknownReason::ConflictingEvidence))
        } else if observed.value.is_None() {
            Some(Classification::Unknown(UnknownReason::MissingValue))
        } else if observed.interval.is_None() {
            Some(Classification::Unknown(UnknownReason::MissingInterval))
        } else {
            None
        }
    }

    pub open spec fn measured_failure_spec(
        id: CheckId,
        observed: Observation,
    ) -> Option<Classification> {
        let policy = policy_spec(id);
        match observed.value {
            None => Some(Classification::Unknown(UnknownReason::MissingValue)),
            Some(value) => match observed.interval {
                None => Some(Classification::Unknown(UnknownReason::MissingInterval)),
                Some(interval) => {
                    if observed.observed_at_ms != interval.end_ms
                        || !interval_spec(interval.start_ms, interval.end_ms, policy.lookback_ms)
                    {
                        Some(Classification::Unknown(UnknownReason::InvalidInterval))
                    } else if value != policy.threshold {
                        Some(Classification::NotMatched)
                    } else {
                        None
                    }
                }
            },
        }
    }

    pub open spec fn exclusion_failure_spec(observed: Observation) -> Option<Classification> {
        if observed.protection == Protection::Protected {
            Some(Classification::Excluded(Exclusion::Protection))
        } else if observed.retention == Retention::Required {
            Some(Classification::Excluded(Exclusion::Retention))
        } else {
            None
        }
    }

    pub open spec fn classify_spec(
        id: CheckId,
        observed: Observation,
        price: PriceEvidence,
    ) -> Classification {
        match identity_failure_spec(id, observed) {
            Some(failure) => failure,
            None => match evidence_failure_spec(observed) {
                Some(failure) => failure,
                None => match measured_failure_spec(id, observed) {
                    Some(failure) => failure,
                    None => match exclusion_failure_spec(observed) {
                        Some(failure) => failure,
                        None => Classification::Matched(MatchedFinding {
                            component: Component::LoadBalancer,
                            amount: price_spec(id, price),
                        }),
                    },
                },
            },
        }
    }
}

#[cfg(not(inventory_verus))]
mod public {
    use super::{
        Amount, AwsSource, BalancingLog, BalancingPrice, CheckId, Classification, Component,
        MatchedFinding, Observation, PriceEvidence, Provenance, Scope, Unit, UnknownReason,
        classify, expected_hours_scaled, generation, policy,
    };
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        FactError, Finding, ReasonCode, ResourceScope, SnapshotEnvelope,
    };
    use crate::evidence::view::FindingView;
    use crate::ops::networking_cost::NetworkingCostError;
    use crate::prices::p01::Currency;
    use crate::prices::p06::{ComponentCharge, NetworkingFixedPrice};
    use crate::prices::quote::UnpricedReason;
    use crate::report::csv::savings::{
        BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    };
    use inventory_core::inventory::ResourceKey;

    pub const RULE_VERSION: &[u8] = b"1";
    const MONEY_UNITS_PER_MICRO: i128 = 10_000;

    #[derive(Clone, Copy)]
    struct RecordContext {
        classification: Classification,
        no_match: bool,
        adverse: bool,
        unpriced_reason: Option<UnpricedReason>,
    }

    impl RecordContext {
        fn new(classification: Classification, unpriced_reason: Option<UnpricedReason>) -> Self {
            Self {
                classification,
                no_match: matches!(
                    classification,
                    Classification::NotMatched | Classification::Excluded(_)
                ),
                adverse: matches!(
                    classification,
                    Classification::NotMatched
                        | Classification::Unknown(_)
                        | Classification::Excluded(_)
                ),
                unpriced_reason,
            }
        }

        fn requires_conflict_check(&self, existing: &Finding, finding: &Finding) -> bool {
            !self.adverse
                && existing.envelope().amount_basis() != AmountBasis::Absent
                && (finding.envelope().observed_at_ms() == existing.envelope().observed_at_ms()
                    || gross_amount_differs(existing, finding))
        }
    }

    impl Classification {
        #[must_use]
        pub const fn priced_micros(self) -> Option<i128> {
            match self {
                Self::Matched(MatchedFinding {
                    amount: Amount::Priced { usd_micros },
                    ..
                }) => Some(usd_micros),
                Self::Matched(_) | Self::NotMatched | Self::Unknown(_) | Self::Excluded(_) => None,
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub struct FindingInput<'a> {
        pub check: CheckId,
        pub resource: &'a ResourceKey,
        pub scope_id: &'a [u8],
        pub evidence_reference: EvidenceReference,
        pub observation: Observation,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct PriceProjection {
        pub evidence: PriceEvidence,
        pub unpriced_reason: Option<UnpricedReason>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum RecordOutcome {
        Added,
        Duplicate,
        Replaced,
        Removed,
        Superseded,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RecordResult {
        pub classification: Classification,
        pub outcome: Option<RecordOutcome>,
        pub unpriced_reason: Option<UnpricedReason>,
    }

    #[derive(Debug, thiserror::Error)]
    pub enum BalanceError {
        #[error("finding evidence rejected: {0}")]
        Fact(#[from] FactError),
        #[error("networking price evidence rejected: {0}")]
        NetworkingCost(#[from] NetworkingCostError),
        #[error("finding, view, and price resource keys differ")]
        ResourceMismatch,
        #[error("balancing log position no longer identifies an entry")]
        LogInvariant,
        #[error("finding view is not the log's current active finding")]
        StaleFinding,
        #[error("savings recommendation rejected: {0}")]
        SavingsInput(#[from] SavingsInputError),
        #[error("savings consumer rejected the binding: {0}")]
        SavingsProjection(#[from] SavingsProjectionError),
        #[error("priced amount cannot be represented as non-negative USD micros")]
        AmountOutOfRange,
        #[error("finding rule is not a balancing check")]
        UnsupportedRule,
        #[error("finding interval does not match the policy lookback")]
        IntervalMismatch,
        #[error("finding rule version or CloudWatch evidence source is not accepted")]
        EvidenceBindingMismatch,
        #[error("priced finding lacks a fresh, eligible, known-scope assessment")]
        UnassessedContext,
        #[error("finding amount basis is not supported by this policy")]
        UnsupportedAmountBasis,
        #[error("finding amount and resolved LoadBalancer charge differ")]
        AmountMismatch,
        #[error("finding quantity and resolved LoadBalancer hours differ")]
        QuantityMismatch,
        #[error("resolved LoadBalancer charge is not USD")]
        CurrencyMismatch,
        #[error("priced finding requires canonical amount text")]
        AmountTextMismatch,
        #[error("unassessed or adverse finding must not carry amount text")]
        UnexpectedAmountText,
        #[error("balancing batch exceeds the supported item limit")]
        BatchTooLarge,
        #[error("balancing batch inputs and prices have different lengths")]
        BatchLengthMismatch,
        #[error("could not reserve memory for balancing batch results")]
        BatchAllocation,
        #[error("balancing report exceeds the supported finding limit")]
        ReportTooLarge,
        #[error("could not reserve memory for balancing report results")]
        ReportAllocation,
    }

    #[must_use]
    pub fn project_price(price: &NetworkingFixedPrice<'_>) -> PriceProjection {
        let charge = price
            .charges()
            .iter()
            .find(|charge| {
                charge.component() == crate::prices::p06::NetworkingComponent::LoadBalancer
            })
            .copied();
        match charge {
            Some(ComponentCharge::Priced(priced)) => {
                let scaled = priced.amount().scaled_units();
                PriceProjection {
                    evidence: PriceEvidence {
                        component: Some(Component::LoadBalancer),
                        hours_scaled: Some(priced.billed_hours().scaled_units()),
                        amount_micros: Some(scaled / MONEY_UNITS_PER_MICRO),
                        amount_precise: scaled % MONEY_UNITS_PER_MICRO == 0,
                        currency_usd: priced.amount().currency() == Currency::USD,
                        unpriced: false,
                    },
                    unpriced_reason: None,
                }
            }
            Some(ComponentCharge::Unpriced { reason, .. }) => PriceProjection {
                evidence: PriceEvidence {
                    component: Some(Component::LoadBalancer),
                    hours_scaled: None,
                    amount_micros: None,
                    amount_precise: true,
                    currency_usd: true,
                    unpriced: true,
                },
                unpriced_reason: Some(reason),
            },
            None => PriceProjection {
                evidence: PriceEvidence {
                    component: None,
                    hours_scaled: None,
                    amount_micros: None,
                    amount_precise: true,
                    currency_usd: true,
                    unpriced: false,
                },
                unpriced_reason: None,
            },
        }
    }

    fn evidence_source(check: CheckId, observation: &Observation) -> &'static [u8] {
        match (
            check,
            observation.source,
            observation.unit,
            observation.provenance,
        ) {
            (
                CheckId::ZeroRequests,
                AwsSource::CloudWatch,
                Unit::Count,
                Provenance::VerifiedRequests,
            ) => b"aws.cloudwatch.count.verified.requests",
            (
                CheckId::ZeroConnections,
                AwsSource::CloudWatch,
                Unit::Count,
                Provenance::VerifiedNewFlows,
            ) => b"aws.cloudwatch.count.verified.new-flows",
            _ => b"aws.balancing.invalid-source-unit-provenance",
        }
    }

    fn scope_matches_resource(input: &FindingInput<'_>) -> bool {
        let scope = input.scope_id;
        let account = input.resource.account.as_str().as_bytes();
        scope.len() == 16
            && scope.starts_with(b"aws/")
            && account.len() == 12
            && account.iter().all(u8::is_ascii_digit)
            && scope.get(4..) == Some(account)
    }

    fn context(input: &FindingInput<'_>) -> Result<EvidenceContext, FactError> {
        match input.observation.scope {
            Scope::Known if scope_matches_resource(input) => {
                EvidenceContext::known(Eligibility::Eligible, input.scope_id)
            }
            Scope::Known | Scope::Unknown => {
                Ok(EvidenceContext::unknown_scope(Eligibility::Unknown))
            }
        }
    }

    fn finding(
        input: &FindingInput<'_>,
        price: &PriceEvidence,
    ) -> Result<(Finding, Classification), BalanceError> {
        let classification =
            if input.observation.scope == Scope::Known && !scope_matches_resource(input) {
                Classification::Unknown(UnknownReason::UnknownScope)
            } else {
                classify(input.check, input.observation, *price)
            };
        let context = context(input)?;
        let envelope = match classification {
            Classification::Matched(MatchedFinding { amount, .. }) => {
                let basis = match amount {
                    Amount::Priced { usd_micros } => AmountBasis::Gross {
                        usd_micros: u64::try_from(usd_micros)
                            .map_err(|_| BalanceError::AmountOutOfRange)?,
                    },
                    Amount::NotAssessed(_) => AmountBasis::Uncertain { usd_micros: 0 },
                };
                Envelope::new(&crate::evidence::fact::EnvelopeInput {
                    context,
                    coverage_class: CoverageClass::Fresh,
                    reason_code: ReasonCode::None,
                    observed_at_ms: input.observation.observed_at_ms,
                    confidence_permille: 1000,
                    amount_basis: basis,
                })?
            }
            Classification::NotMatched
            | Classification::Unknown(_)
            | Classification::Excluded(_) => {
                Envelope::new(&crate::evidence::fact::EnvelopeInput {
                    context,
                    coverage_class: CoverageClass::NoCoverage,
                    reason_code: ReasonCode::FieldAbsent,
                    observed_at_ms: input.observation.observed_at_ms,
                    confidence_permille: 0,
                    amount_basis: AmountBasis::Absent,
                })?
            }
        };
        let (version, version_len) =
            generation::resource_bound_version(RULE_VERSION, input.resource)?;
        let inner_version = version
            .get(..version_len)
            .ok_or(BalanceError::EvidenceBindingMismatch)?;
        let finding = Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: input.check.rule_id(),
            rule_version: inner_version,
            subject_key: input.resource.id.as_str().as_bytes(),
            evidence_source: evidence_source(input.check, &input.observation),
            evidence_reference: input.evidence_reference,
            period: policy(input.check).lookback_ms,
            envelope,
        })?;
        Ok((finding, classification))
    }

    fn basis_micros(basis: AmountBasis) -> u64 {
        match basis {
            AmountBasis::Gross { usd_micros }
            | AmountBasis::Incremental { usd_micros }
            | AmountBasis::Uncertain { usd_micros } => usd_micros,
            AmountBasis::Absent | AmountBasis::KnownZero => 0,
        }
    }

    fn conflict(existing: &Finding, incoming: &Finding) -> BalanceError {
        let existing_basis = existing.envelope().amount_basis();
        let incoming_basis = incoming.envelope().amount_basis();
        BalanceError::Fact(FactError::ConflictingObservation {
            existing_code: existing.envelope().amount_basis_code(),
            incoming_code: incoming.envelope().amount_basis_code(),
            existing_amount: basis_micros(existing_basis),
            incoming_amount: basis_micros(incoming_basis),
        })
    }

    fn gross_amount_differs(existing: &Finding, incoming: &Finding) -> bool {
        match (
            existing.envelope().amount_basis(),
            incoming.envelope().amount_basis(),
        ) {
            (
                AmountBasis::Gross {
                    usd_micros: inner_existing,
                },
                AmountBasis::Gross {
                    usd_micros: inner_incoming,
                },
            ) => inner_existing != inner_incoming,
            _ => false,
        }
    }

    pub fn record(
        log: &mut BalancingLog,
        input: FindingInput<'_>,
        price: &BalancingPrice<'_, '_>,
    ) -> Result<RecordResult, BalanceError> {
        if input.resource != price.resource() {
            return Err(BalanceError::ResourceMismatch);
        }
        let projected = project_price(price.fixed_price());
        record_projected(log, input, &projected)
    }

    fn record_projected(
        log: &mut BalancingLog,
        input: FindingInput<'_>,
        projected: &PriceProjection,
    ) -> Result<RecordResult, BalanceError> {
        let (finding, classification) = finding(&input, &projected.evidence)?;
        let context = RecordContext::new(classification, projected.unpriced_reason);
        let active = log.active_position(&finding, input.resource);
        let retired = log.retired_position(&finding, input.resource);
        let Some(index) = active.or(retired) else {
            return record_new(log, input.resource, finding, context);
        };
        let outcome = reconcile_existing(log, finding, index, active.is_some(), &context)?;
        Ok(RecordResult {
            classification,
            outcome: Some(outcome),
            unpriced_reason: context.unpriced_reason,
        })
    }

    fn record_new(
        log: &mut BalancingLog,
        resource: &ResourceKey,
        finding: Finding,
        context: RecordContext,
    ) -> Result<RecordResult, BalanceError> {
        let owned = ResourceKey::clone(resource);
        if context.no_match {
            log.retired.push(finding);
            log.retired_resources.push(owned);
        } else {
            log.entries.push(finding);
            log.entry_resources.push(owned);
        }
        Ok(RecordResult {
            classification: context.classification,
            outcome: if context.no_match {
                None
            } else {
                Some(RecordOutcome::Added)
            },
            unpriced_reason: context.unpriced_reason,
        })
    }

    fn reconcile_existing(
        log: &mut BalancingLog,
        finding: Finding,
        index: usize,
        active: bool,
        context: &RecordContext,
    ) -> Result<RecordOutcome, BalanceError> {
        let existing = existing_at(log, index, active)?;
        if existing == finding && (active != context.no_match) {
            return Ok(RecordOutcome::Duplicate);
        }
        if finding.envelope().observed_at_ms() < existing.envelope().observed_at_ms() {
            return Ok(RecordOutcome::Superseded);
        }
        if context.no_match {
            return remove_existing(log, finding, index, active);
        }
        if !active {
            return restore_existing(log, finding, index);
        }
        if context.requires_conflict_check(&existing, &finding) {
            return Err(conflict(&existing, &finding));
        }
        replace_existing(log, finding, index)
    }

    fn existing_at(
        log: &BalancingLog,
        index: usize,
        active: bool,
    ) -> Result<Finding, BalanceError> {
        if active {
            log.entries
                .get(index)
                .copied()
                .ok_or(BalanceError::LogInvariant)
        } else {
            log.retired
                .get(index)
                .copied()
                .ok_or(BalanceError::LogInvariant)
        }
    }

    fn remove_existing(
        log: &mut BalancingLog,
        finding: Finding,
        index: usize,
        active: bool,
    ) -> Result<RecordOutcome, BalanceError> {
        if active {
            let resource = log.entry_resources.remove(index);
            log.entries.remove(index);
            log.retired.push(finding);
            log.retired_resources.push(resource);
        } else {
            *log.retired
                .get_mut(index)
                .ok_or(BalanceError::LogInvariant)? = finding;
        }
        Ok(RecordOutcome::Removed)
    }

    fn restore_existing(
        log: &mut BalancingLog,
        finding: Finding,
        index: usize,
    ) -> Result<RecordOutcome, BalanceError> {
        let resource = log.retired_resources.remove(index);
        log.retired.remove(index);
        log.entries.push(finding);
        log.entry_resources.push(resource);
        Ok(RecordOutcome::Added)
    }

    fn replace_existing(
        log: &mut BalancingLog,
        finding: Finding,
        index: usize,
    ) -> Result<RecordOutcome, BalanceError> {
        *log.entries
            .get_mut(index)
            .ok_or(BalanceError::LogInvariant)? = finding;
        Ok(RecordOutcome::Replaced)
    }

    pub(super) fn monthly_text(check: CheckId, usd_micros: u64) -> Result<String, BalanceError> {
        let amount = i128::from(usd_micros)
            .checked_mul(10_000)
            .ok_or(BalanceError::AmountMismatch)?;
        let mut text =
            crate::waste::priced_consumer::monthly_amount(amount, expected_hours_scaled(check))
                .and_then(crate::waste::priced_consumer::scaled_amount_text)
                .map_err(|_| BalanceError::AmountMismatch)?;
        text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
        Ok(text)
    }

    #[derive(Clone, Copy)]
    struct RecommendationBinding {
        check: CheckId,
        check_source_matches: bool,
    }

    fn recommendation_binding<'a>(
        log: &BalancingLog,
        finding: FindingView<'a>,
        price: &BalancingPrice<'_, '_>,
    ) -> Result<RecommendationBinding, BalanceError> {
        if finding.resource() != price.resource()
            || finding.finding().subject_key() != price.resource().id.as_str().as_bytes()
        {
            return Err(BalanceError::ResourceMismatch);
        }
        let check = CheckId::from_rule_id(finding.finding().rule_id())
            .ok_or(BalanceError::UnsupportedRule)?;
        if finding.finding().period() != policy(check).lookback_ms {
            return Err(BalanceError::IntervalMismatch);
        }
        let (version, version_len) =
            generation::resource_bound_version(RULE_VERSION, finding.resource())?;
        let inner_version = version
            .get(..version_len)
            .ok_or(BalanceError::EvidenceBindingMismatch)?;
        if finding.finding().rule_version() != inner_version {
            return Err(BalanceError::ResourceMismatch);
        }
        let actual_source = finding.finding().evidence_source();
        let check_source_matches = actual_source
            == match check {
                CheckId::ZeroRequests => b"aws.cloudwatch.count.verified.requests".as_slice(),
                CheckId::ZeroConnections => b"aws.cloudwatch.count.verified.new-flows".as_slice(),
            };
        let invalid_source_matches =
            actual_source == b"aws.balancing.invalid-source-unit-provenance".as_slice();
        if !check_source_matches && !invalid_source_matches {
            return Err(BalanceError::ResourceMismatch);
        }
        let Some(index) = log.active_position(finding.finding(), finding.resource()) else {
            return Err(BalanceError::StaleFinding);
        };
        if log.entries.get(index) != Some(finding.finding()) {
            return Err(BalanceError::StaleFinding);
        }
        Ok(RecommendationBinding {
            check,
            check_source_matches,
        })
    }

    fn recommendation_amount<'a>(
        finding: FindingView<'a>,
        price: &BalancingPrice<'_, '_>,
        amount_text: Option<&'a str>,
        binding: RecommendationBinding,
    ) -> Result<Option<&'a str>, BalanceError> {
        let envelope = finding.finding().envelope();
        match envelope.amount_basis() {
            AmountBasis::Gross { usd_micros } => {
                gross_recommendation_amount(envelope, price, amount_text, binding, usd_micros)
            }
            AmountBasis::Absent | AmountBasis::Uncertain { .. } => {
                if amount_text.is_some() {
                    return Err(BalanceError::UnexpectedAmountText);
                }
                Ok(None)
            }
            AmountBasis::KnownZero | AmountBasis::Incremental { .. } => {
                Err(BalanceError::UnsupportedAmountBasis)
            }
        }
    }

    fn gross_recommendation_amount<'a>(
        envelope: &SnapshotEnvelope,
        price: &BalancingPrice<'_, '_>,
        amount_text: Option<&'a str>,
        binding: RecommendationBinding,
        usd_micros: u64,
    ) -> Result<Option<&'a str>, BalanceError> {
        if !binding.check_source_matches {
            return Err(BalanceError::EvidenceBindingMismatch);
        }
        let context = envelope.context();
        if envelope.coverage_class() != CoverageClass::Fresh
            || envelope.reason_code() != ReasonCode::None
            || context.eligibility() != Eligibility::Eligible
            || !matches!(context.scope(), ResourceScope::Known(_))
        {
            return Err(BalanceError::UnassessedContext);
        }
        let evidence = project_price(price.fixed_price()).evidence;
        if evidence.unpriced
            || evidence.amount_micros != Some(i128::from(usd_micros))
            || !evidence.amount_precise
        {
            return Err(BalanceError::AmountMismatch);
        }
        if evidence.hours_scaled != Some(expected_hours_scaled(binding.check)) {
            return Err(BalanceError::QuantityMismatch);
        }
        if !evidence.currency_usd {
            return Err(BalanceError::CurrencyMismatch);
        }
        let expected = monthly_text(binding.check, usd_micros)?;
        if amount_text != Some(expected.as_str()) {
            return Err(BalanceError::AmountTextMismatch);
        }
        Ok(amount_text)
    }

    pub fn recommendation<'a>(
        log: &BalancingLog,
        finding: FindingView<'a>,
        price: &BalancingPrice<'_, '_>,
        amount_text: Option<&'a str>,
    ) -> Result<SavingsRecommendationInput<'a>, BalanceError> {
        let binding = recommendation_binding(log, finding, price)?;
        let amount = recommendation_amount(finding, price, amount_text, binding)?;
        Ok(SavingsRecommendationInput::new(
            finding,
            amount,
            "USD",
            BillingPeriod::Monthly,
        )?)
    }
}

#[cfg(not(inventory_verus))]
pub use public::*;
