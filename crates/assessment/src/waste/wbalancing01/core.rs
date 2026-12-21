use super::threshold::count_at_threshold;
#[cfg(not(inventory_verus))]
use std::vec::Vec;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_MS: i128 = 7 * 24 * 60 * 60 * 1000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MONEY_SCALE: i128 = 10_000_000_000;
pub const MAX_OBSERVATIONS: usize = 1024;
pub const MAX_PRICES: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(not(inventory_verus), derive(Ord, PartialOrd))]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum CheckId {
    LoadBalancerNoTargets,
    LoadBalancerEmptyListeners,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Kind {
    Elbv2LoadBalancer,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum AwsSource {
    DescribeLoadBalancers,
    DescribeListeners,
    DescribeTargetGroups,
    DescribeTargetHealth,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum SignalUnit {
    RegisteredTargets,
    Listeners,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum EvidenceScope {
    Complete,
    Partial,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Protection {
    None,
    Protected,
    RetentionLocked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Exclusion {
    Protection,
    RetentionLock,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Remediation {
    ReviewAndRemoveIdleLoadBalancer,
    ReviewAndRemoveOrConfigureLoadBalancer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceUnit {
    LoadBalancerHours,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceSource {
    AwsPriceList,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Interval {
    pub start_ms: i128,
    pub end_ms: i128,
    pub complete: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Provenance {
    pub evidence_id: u64,
    pub scope_digest: u64,
    pub observation_digest: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Signal {
    pub unit: SignalUnit,
    pub count: i128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Observation<S> {
    pub id: CheckId,
    pub subject: S,
    pub kind: Kind,
    pub source: Option<AwsSource>,
    pub dependency_source: Option<AwsSource>,
    pub provenance: Option<Provenance>,
    pub interval: Option<Interval>,
    pub scope: EvidenceScope,
    pub signal: Option<Signal>,
    pub protection: Protection,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Price<S> {
    pub id: CheckId,
    pub subject: S,
    pub interval: Interval,
    pub unit: PriceUnit,
    pub source: PriceSource,
    pub provenance: Option<Provenance>,
    pub quantity_scaled: i128,
    pub rate_minor_per_scaled_hour: i128,
    pub amount_minor: i128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PolicyCore {
    pub kind: Kind,
    pub source: AwsSource,
    pub dependency_source: AwsSource,
    pub unit: SignalUnit,
    pub threshold: i128,
    pub lookback_ms: i128,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    pub core: PolicyCore,
    pub eligible_kind: &'static str,
    pub aws_service: &'static str,
    pub sources: [AwsSource; 2],
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub exclusions: [Exclusion; 2],
    pub remediation: Remediation,
    pub remediation_guidance: &'static str,
}

#[cfg(not(inventory_verus))]
pub const POLICIES: [Policy; 2] = [
    Policy {
        core: PolicyCore {
            kind: Kind::Elbv2LoadBalancer,
            source: AwsSource::DescribeTargetGroups,
            dependency_source: AwsSource::DescribeTargetHealth,
            unit: SignalUnit::RegisteredTargets,
            threshold: 0,
            lookback_ms: LOOKBACK_MS,
        },
        eligible_kind: "AWS::ElasticLoadBalancingV2::LoadBalancer",
        aws_service: "Elastic Load Balancing v2",
        sources: [
            AwsSource::DescribeTargetGroups,
            AwsSource::DescribeTargetHealth,
        ],
        units: "registered targets",
        evidenced_signal: "zero registered targets in the complete target-group scope",
        exclusions: [Exclusion::Protection, Exclusion::RetentionLock],
        remediation: Remediation::ReviewAndRemoveIdleLoadBalancer,
        remediation_guidance: "Review dependencies, then remove or repurpose the idle load balancer.",
    },
    Policy {
        core: PolicyCore {
            kind: Kind::Elbv2LoadBalancer,
            source: AwsSource::DescribeLoadBalancers,
            dependency_source: AwsSource::DescribeListeners,
            unit: SignalUnit::Listeners,
            threshold: 0,
            lookback_ms: LOOKBACK_MS,
        },
        eligible_kind: "AWS::ElasticLoadBalancingV2::LoadBalancer",
        aws_service: "Elastic Load Balancing v2",
        sources: [
            AwsSource::DescribeLoadBalancers,
            AwsSource::DescribeListeners,
        ],
        units: "listeners",
        evidenced_signal: "zero listeners in the complete listener-set scope",
        exclusions: [Exclusion::Protection, Exclusion::RetentionLock],
        remediation: Remediation::ReviewAndRemoveOrConfigureLoadBalancer,
        remediation_guidance: "Review dependencies, then remove the idle load balancer or add intended listeners.",
    },
];

impl CheckId {
    #[cfg(not(inventory_verus))]
    pub const ALL: [Self; 2] = [
        Self::LoadBalancerNoTargets,
        Self::LoadBalancerEmptyListeners,
    ];

    #[cfg(not(inventory_verus))]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LoadBalancerNoTargets => "aiwbalancing01.load_balancer.no_targets",
            Self::LoadBalancerEmptyListeners => "aiwbalancing01.load_balancer.empty_listeners",
        }
    }

    #[cfg(not(inventory_verus))]
    pub const fn policy(self) -> Policy {
        match self {
            Self::LoadBalancerNoTargets => Policy {
                core: self.core(),
                eligible_kind: "AWS::ElasticLoadBalancingV2::LoadBalancer",
                aws_service: "Elastic Load Balancing v2",
                sources: [AwsSource::DescribeTargetGroups, AwsSource::DescribeTargetHealth],
                units: "registered targets",
                evidenced_signal: "zero registered targets in the complete target-group scope",
                exclusions: [Exclusion::Protection, Exclusion::RetentionLock],
                remediation: Remediation::ReviewAndRemoveIdleLoadBalancer,
                remediation_guidance: "Review dependencies, then remove or repurpose the idle load balancer.",
            },
            Self::LoadBalancerEmptyListeners => Policy {
                core: self.core(),
                eligible_kind: "AWS::ElasticLoadBalancingV2::LoadBalancer",
                aws_service: "Elastic Load Balancing v2",
                sources: [AwsSource::DescribeLoadBalancers, AwsSource::DescribeListeners],
                units: "listeners",
                evidenced_signal: "zero listeners in the complete listener-set scope",
                exclusions: [Exclusion::Protection, Exclusion::RetentionLock],
                remediation: Remediation::ReviewAndRemoveOrConfigureLoadBalancer,
                remediation_guidance: "Review dependencies, then remove the idle load balancer or add intended listeners.",
            },
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_core_spec(self)))]
    pub const fn core(self) -> PolicyCore {
        match self {
            Self::LoadBalancerNoTargets => PolicyCore {
                kind: Kind::Elbv2LoadBalancer,
                source: AwsSource::DescribeTargetGroups,
                dependency_source: AwsSource::DescribeTargetHealth,
                unit: SignalUnit::RegisteredTargets,
                threshold: 0,
                lookback_ms: LOOKBACK_MS,
            },
            Self::LoadBalancerEmptyListeners => PolicyCore {
                kind: Kind::Elbv2LoadBalancer,
                source: AwsSource::DescribeLoadBalancers,
                dependency_source: AwsSource::DescribeListeners,
                unit: SignalUnit::Listeners,
                threshold: 0,
                lookback_ms: LOOKBACK_MS,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NotAssessedReason {
    MissingSource,
    MissingDependencySource,
    MissingProvenance,
    MissingInterval,
    InvalidInterval,
    IncompleteInterval,
    InsufficientLookback,
    IncompleteScope,
    MissingSignal,
    InvalidSignal,
    ConflictingEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum UnpricedReason {
    MissingPrice,
    ConflictingPrice,
    SubjectMismatch,
    CheckMismatch,
    IntervalMismatch,
    UnitMismatch,
    UnknownSource,
    MissingProvenance,
    ProvenanceMismatch,
    InvalidQuantity,
    InvalidAmount,
    AmountOverflow,
    InexactAmount,
    AmountQuantityMismatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Decision {
    NotAssessed,
    NoSavings,
    RemediationRecommended,
    Protected,
    RetentionBlocked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Pricing<S> {
    Priced(Price<S>),
    Unpriced(UnpricedReason),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Assessment<S> {
    pub id: CheckId,
    pub subject: S,
    pub evidence: Observation<S>,
    pub pricing: Pricing<S>,
    pub decision: Decision,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Classification<S> {
    Match(Assessment<S>),
    NoMatch,
    Unknown(NotAssessedReason),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
enum PriceSelection<S> {
    Missing,
    One(Price<S>),
    Conflict,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observation_fault_spec(*observation)))]
fn observation_fault<S: Copy>(observation: &Observation<S>) -> Option<NotAssessedReason> {
    let policy = observation.id.core();
    let result = if observation.source.is_none() {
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
            Some(_) => match observation.signal {
                None => Some(NotAssessedReason::MissingSignal),
                Some(signal) if signal.count < 0 => Some(NotAssessedReason::InvalidSignal),
                Some(_) => None,
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(observation_fault_spec);
        reveal(policy_core_spec);
        assert(result == observation_fault_spec(*observation));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_spec(*observation)))]
fn eligible<S: Copy>(observation: &Observation<S>) -> bool {
    let policy = observation.id.core();
    let signal_matches = match observation.signal {
        Some(signal) => {
            signal.unit == policy.unit && count_at_threshold(signal.count, policy.threshold)
        }
        None => false,
    };
    let result = observation.kind == policy.kind
        && observation.source == Some(policy.source)
        && observation.dependency_source == Some(policy.dependency_source)
        && signal_matches;
    #[cfg(inventory_verus)]
    proof! {
        reveal(eligible_spec);
        reveal(policy_core_spec);
        assert(result == eligible_spec(*observation));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_fault_spec(*observation, *price)))]
fn price_fault<S: Copy + PartialEq>(
    observation: &Observation<S>,
    price: &Price<S>,
) -> Option<UnpricedReason> {
    let result = if price.subject != observation.subject {
        Some(UnpricedReason::SubjectMismatch)
    } else if price.id != observation.id {
        Some(UnpricedReason::CheckMismatch)
    } else if !matches!(observation.interval, Some(interval) if price.interval == interval) {
        Some(UnpricedReason::IntervalMismatch)
    } else if price.unit != PriceUnit::LoadBalancerHours {
        Some(UnpricedReason::UnitMismatch)
    } else if price.source != PriceSource::AwsPriceList {
        Some(UnpricedReason::UnknownSource)
    } else if price.provenance.is_none() {
        Some(UnpricedReason::MissingProvenance)
    } else if price.provenance != observation.provenance {
        Some(UnpricedReason::ProvenanceMismatch)
    } else if price.quantity_scaled < 0 || price.rate_minor_per_scaled_hour < 0 {
        Some(UnpricedReason::InvalidQuantity)
    } else if price.amount_minor < 0 {
        Some(UnpricedReason::InvalidAmount)
    } else {
        match price
            .quantity_scaled
            .checked_mul(price.rate_minor_per_scaled_hour)
        {
            None => Some(UnpricedReason::AmountOverflow),
            Some(product) if product % MONEY_SCALE != 0 => Some(UnpricedReason::InexactAmount),
            Some(product) if product / MONEY_SCALE != price.amount_minor => {
                Some(UnpricedReason::AmountQuantityMismatch)
            }
            Some(_) => None,
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(price_fault_spec);
        assert(result == price_fault_spec(*observation, *price)) by (nonlinear_arith);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_spec(*observation, amount_minor)))]
fn decision<S: Copy>(observation: &Observation<S>, amount_minor: i128) -> Decision {
    let result = if amount_minor == 0 {
        Decision::NoSavings
    } else {
        match observation.protection {
            Protection::None => Decision::RemediationRecommended,
            Protection::Protected => Decision::Protected,
            Protection::RetentionLocked => Decision::RetentionBlocked,
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(decision_spec);
        assert(result == decision_spec(*observation, amount_minor));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matched_selection_spec(observation, selection)))]
fn matched<S: Copy + PartialEq>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
) -> Classification<S> {
    let pricing = match selection {
        PriceSelection::Missing => Pricing::Unpriced(UnpricedReason::MissingPrice),
        PriceSelection::Conflict => Pricing::Unpriced(UnpricedReason::ConflictingPrice),
        PriceSelection::One(price) => match price_fault(&observation, &price) {
            Some(reason) => Pricing::Unpriced(reason),
            None => Pricing::Priced(price),
        },
    };
    let decision = match pricing {
        Pricing::Priced(price) => decision(&observation, price.amount_minor),
        Pricing::Unpriced(_) => Decision::NotAssessed,
    };
    let result = Classification::Match(Assessment {
        id: observation.id,
        subject: observation.subject,
        evidence: observation,
        pricing,
        decision,
    });
    #[cfg(inventory_verus)]
    proof! {
        reveal(matched_selection_spec);
        reveal(matched_spec);
        reveal(price_fault_spec);
        reveal(decision_spec);
        assert(result == matched_selection_spec(observation, selection));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_selection_spec(observation, selection)))]
fn classify_selection<S: Copy + PartialEq>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
) -> Classification<S> {
    let result = if let Some(reason) = observation_fault(&observation) {
        Classification::Unknown(reason)
    } else if !eligible(&observation) {
        Classification::NoMatch
    } else {
        matched(observation, selection)
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_selection_spec);
        reveal(observation_fault_spec);
        reveal(eligible_spec);
        reveal(matched_selection_spec);
        assert(result == classify_selection_spec(observation, selection));
    }
    result
}

/// Classify one observation.  `NoMatch` is an active counterexample or an
/// ineligible kind/source; `Unknown` is missing or insufficient evidence.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(observation, price)))]
pub fn classify<S: Copy + PartialEq>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Classification<S> {
    let selection = match price {
        Some(price) => PriceSelection::One(price),
        None => PriceSelection::Missing,
    };
    let result = classify_selection(observation, selection);
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_selection_spec);
        reveal(classify_spec);
        reveal(matched_selection_spec);
        reveal(matched_spec);
        assert(result == classify_spec(observation, price));
    }
    result
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Item<S> {
    Assessed(Assessment<S>),
    Unknown {
        id: CheckId,
        subject: S,
        reason: NotAssessedReason,
    },
}

#[cfg(not(inventory_verus))]
impl<S> Item<S> {
    pub fn id(&self) -> CheckId {
        match self {
            Self::Assessed(assessment) => assessment.id,
            Self::Unknown { id, .. } => *id,
        }
    }

    pub fn subject(&self) -> &S {
        match self {
            Self::Assessed(assessment) => &assessment.subject,
            Self::Unknown { subject, .. } => subject,
        }
    }

    pub fn amount_minor(&self) -> Option<i128> {
        match self {
            Self::Assessed(Assessment {
                pricing: Pricing::Priced(price),
                ..
            }) => Some(price.amount_minor),
            _ => None,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Batch<S> {
    pub items: Vec<Item<S>>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BatchError {
    TooManyObservations,
    TooManyPrices,
    AllocationFailed,
}

#[cfg(not(inventory_verus))]
fn same_key<S: PartialEq>(left: &Observation<S>, right: &Observation<S>) -> bool {
    left.id == right.id && left.subject == right.subject
}

#[cfg(not(inventory_verus))]
fn price_key<S: PartialEq>(observation: &Observation<S>, price: &Price<S>) -> bool {
    observation.id == price.id && observation.subject == price.subject
}

#[cfg(not(inventory_verus))]
fn push<S>(items: &mut Vec<Item<S>>, item: Item<S>) -> Result<(), BatchError> {
    items
        .try_reserve(1)
        .map_err(|_| BatchError::AllocationFailed)?;
    items.push(item);
    Ok(())
}

/// Consume evidence as a new bounded batch.  Exact duplicates collapse;
/// conflicting duplicates become unknown/unpriced.  Sorting by subject and ID
/// makes reordering observably irrelevant and prevents double counting.
#[cfg(not(inventory_verus))]
pub fn assess_batch<S: Copy + Ord>(
    observations: &[Observation<S>],
    prices: &[Price<S>],
) -> Result<Batch<S>, BatchError> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(BatchError::TooManyObservations);
    }
    if prices.len() > MAX_PRICES {
        return Err(BatchError::TooManyPrices);
    }
    let mut items = Vec::new();
    for (index, observation) in observations.iter().enumerate() {
        if observations
            .iter()
            .take(index)
            .any(|prior| same_key(prior, observation))
        {
            continue;
        }
        if observations
            .iter()
            .any(|other| same_key(observation, other) && other != observation)
        {
            push(
                &mut items,
                Item::Unknown {
                    id: observation.id,
                    subject: observation.subject,
                    reason: NotAssessedReason::ConflictingEvidence,
                },
            )?;
            continue;
        }
        let mut selected = None;
        let mut conflict = false;
        for price in prices {
            if !price_key(observation, price) {
                continue;
            }
            match selected {
                None => selected = Some(*price),
                Some(previous) if previous != *price => conflict = true,
                Some(_) => {}
            }
        }
        let selection = if conflict {
            PriceSelection::Conflict
        } else {
            match selected {
                Some(price) => PriceSelection::One(price),
                None => PriceSelection::Missing,
            }
        };
        match classify_selection(*observation, selection) {
            Classification::Match(assessment) => push(&mut items, Item::Assessed(assessment))?,
            Classification::Unknown(reason) => push(
                &mut items,
                Item::Unknown {
                    id: observation.id,
                    subject: observation.subject,
                    reason,
                },
            )?,
            Classification::NoMatch => {}
        }
    }
    items.sort_unstable_by(|left, right| {
        left.subject()
            .cmp(right.subject())
            .then_with(|| left.id().cmp(&right.id()))
    });
    Ok(Batch { items })
}

#[cfg(inventory_verus)]
verus! {
    use super::*;

    pub open spec fn policy_core_spec(id: CheckId) -> PolicyCore {
        match id {
            CheckId::LoadBalancerNoTargets => PolicyCore {
                kind: Kind::Elbv2LoadBalancer,
                source: AwsSource::DescribeTargetGroups,
                dependency_source: AwsSource::DescribeTargetHealth,
                unit: SignalUnit::RegisteredTargets,
                threshold: 0,
                lookback_ms: LOOKBACK_MS,
            },
            CheckId::LoadBalancerEmptyListeners => PolicyCore {
                kind: Kind::Elbv2LoadBalancer,
                source: AwsSource::DescribeLoadBalancers,
                dependency_source: AwsSource::DescribeListeners,
                unit: SignalUnit::Listeners,
                threshold: 0,
                lookback_ms: LOOKBACK_MS,
            },
        }
    }

    pub open spec fn observation_fault_spec<S>(observation: Observation<S>) -> Option<NotAssessedReason> {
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
        } else if observation.interval->Some_0.start_ms < 0
            || observation.interval->Some_0.end_ms <= observation.interval->Some_0.start_ms
        {
            Some(NotAssessedReason::InvalidInterval)
        } else if (observation.interval->Some_0.end_ms as int - observation.interval->Some_0.start_ms as int) < policy.lookback_ms as int {
            Some(NotAssessedReason::InsufficientLookback)
        } else if observation.scope != EvidenceScope::Complete {
            Some(NotAssessedReason::IncompleteScope)
        } else if observation.signal.is_none() {
            Some(NotAssessedReason::MissingSignal)
        } else if observation.signal->Some_0.count < 0 {
            Some(NotAssessedReason::InvalidSignal)
        } else {
            None
        }
    }

    pub open spec fn eligible_spec<S>(observation: Observation<S>) -> bool {
        let policy = policy_core_spec(observation.id);
        observation.kind == policy.kind
            && observation.source == Some(policy.source)
            && observation.dependency_source == Some(policy.dependency_source)
            && observation.signal.is_some()
            && observation.signal->Some_0.unit == policy.unit
            && observation.signal->Some_0.count == policy.threshold
    }

    pub open spec fn price_fault_spec<S>(observation: Observation<S>, price: Price<S>) -> Option<UnpricedReason> {
        if price.subject != observation.subject {
            Some(UnpricedReason::SubjectMismatch)
        } else if price.id != observation.id {
            Some(UnpricedReason::CheckMismatch)
        } else if observation.interval.is_none() || price.interval != observation.interval->Some_0 {
            Some(UnpricedReason::IntervalMismatch)
        } else if price.unit != PriceUnit::LoadBalancerHours {
            Some(UnpricedReason::UnitMismatch)
        } else if price.source != PriceSource::AwsPriceList {
            Some(UnpricedReason::UnknownSource)
        } else if price.provenance.is_none() {
            Some(UnpricedReason::MissingProvenance)
        } else if price.provenance != observation.provenance {
            Some(UnpricedReason::ProvenanceMismatch)
        } else if price.quantity_scaled < 0 || price.rate_minor_per_scaled_hour < 0 {
            Some(UnpricedReason::InvalidQuantity)
        } else if price.amount_minor < 0 {
            Some(UnpricedReason::InvalidAmount)
        } else if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int) > i128::MAX as int {
            Some(UnpricedReason::AmountOverflow)
        } else if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int) % MONEY_SCALE as int != 0 {
            Some(UnpricedReason::InexactAmount)
        } else if (price.quantity_scaled as int * price.rate_minor_per_scaled_hour as int) / MONEY_SCALE as int != price.amount_minor as int {
            Some(UnpricedReason::AmountQuantityMismatch)
        } else {
            None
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

    pub open spec fn matched_spec<S>(observation: Observation<S>, price: Option<Price<S>>) -> Classification<S> {
        let pricing = match price {
            None => Pricing::Unpriced(UnpricedReason::MissingPrice),
            Some(price) => match price_fault_spec(observation, price) {
                Some(reason) => Pricing::Unpriced(reason),
                None => Pricing::Priced(price),
            },
        };
        let decision = match pricing {
            Pricing::Priced(price) => decision_spec(observation, price.amount_minor),
            Pricing::Unpriced(_) => Decision::NotAssessed,
        };
        Classification::Match(Assessment {
            id: observation.id,
            subject: observation.subject,
            evidence: observation,
            pricing,
            decision,
        })
    }

    pub(crate) open spec fn matched_selection_spec<S>(
        observation: Observation<S>,
        selection: PriceSelection<S>,
    ) -> Classification<S> {
        match selection {
            PriceSelection::Missing => matched_spec(observation, None),
            PriceSelection::One(price) => matched_spec(observation, Some(price)),
            PriceSelection::Conflict => Classification::Match(Assessment {
                id: observation.id,
                subject: observation.subject,
                evidence: observation,
                pricing: Pricing::Unpriced(UnpricedReason::ConflictingPrice),
                decision: Decision::NotAssessed,
            }),
        }
    }

    pub(crate) open spec fn classify_selection_spec<S>(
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

    pub open spec fn classify_spec<S>(observation: Observation<S>, price: Option<Price<S>>) -> Classification<S> {
        match observation_fault_spec(observation) {
            Some(reason) => Classification::Unknown(reason),
            None => if !eligible_spec(observation) {
                Classification::NoMatch
            } else {
                matched_spec(observation, price)
            },
        }
    }
}
