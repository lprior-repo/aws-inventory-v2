use super::threshold::count_at_threshold;
use crate::evidence::fact::ObservationKey;
#[cfg(not(inventory_verus))]
use std::vec::Vec;
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_MS: i128 = 30 * 24 * 60 * 60 * 1000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const UTC_DAY_MS: i128 = 24 * 60 * 60 * 1000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MONEY_SCALE: i128 = 10_000_000_000;

pub const MAX_OBSERVATIONS: usize = 1024;
pub const MAX_PRICES: usize = 1024;

#[cfg(inventory_verus)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum SubjectIdentityModel {
    Numeric(u64),
    Observation { stable_id: [u8; 32], period: u64 },
}

#[cfg(not(inventory_verus))]
pub trait SubjectIdentity: Copy {
    fn same_identity(left: &Self, right: &Self) -> bool;
}

#[cfg(inventory_verus)]
verus! {
    pub trait SubjectIdentity: Copy {
        spec fn identity_model(&self) -> SubjectIdentityModel;
        fn same_identity(left: &Self, right: &Self) -> (result: bool)
            ensures result == (left.identity_model() == right.identity_model());
    }

    impl SubjectIdentity for u64 {
        closed spec fn identity_model(&self) -> SubjectIdentityModel {
            SubjectIdentityModel::Numeric(*self)
        }

        fn same_identity(left: &Self, right: &Self) -> (result: bool)
            ensures result == (left.identity_model() == right.identity_model()) {
            left == right
        }
    }

    impl SubjectIdentity for ObservationKey {
        closed spec fn identity_model(&self) -> SubjectIdentityModel {
            SubjectIdentityModel::Observation {
                stable_id: self.stable_id,
                period: self.period,
            }
        }

        fn same_identity(left: &Self, right: &Self) -> (result: bool)
            ensures result == (left.identity_model() == right.identity_model()) {
            proof! {
                reveal(<ObservationKey as SubjectIdentity>::identity_model);
                assert(left.identity_model() == SubjectIdentityModel::Observation {
                    stable_id: left.stable_id,
                    period: left.period,
                }) by (compute);
                assert(right.identity_model() == SubjectIdentityModel::Observation {
                    stable_id: right.stable_id,
                    period: right.period,
                }) by (compute);
                assert((left == right)
                    == (left.stable_id == right.stable_id && left.period == right.period)) by (compute);
                assert((left.stable_id == right.stable_id && left.period == right.period)
                    == (left.identity_model() == right.identity_model())) by (compute);
            }
            *left == *right
        }
    }
}

#[cfg(not(inventory_verus))]
impl SubjectIdentity for u64 {
    fn same_identity(left: &Self, right: &Self) -> bool {
        left == right
    }
}

#[cfg(not(inventory_verus))]
impl SubjectIdentity for ObservationKey {
    fn same_identity(left: &Self, right: &Self) -> bool {
        left == right
    }
}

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
pub enum Exclusion {
    Failover,
    WarmTarget,
    HealthCheckListener,
    SharedListener,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum RoleEvidence {
    Applicable,
    Failover,
    WarmTarget,
    HealthCheckListener,
    SharedListener,
    Unknown,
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
    pub role_evidence: RoleEvidence,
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
        exclusions: [Exclusion::Failover, Exclusion::WarmTarget],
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
        exclusions: [Exclusion::HealthCheckListener, Exclusion::SharedListener],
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
            Self::LoadBalancerNoTargets => "balancing.lb_no_targets",
            Self::LoadBalancerEmptyListeners => "balancing.empty_listener_set",
        }
    }

    #[cfg(not(inventory_verus))]
    pub const fn policy(self) -> Policy {
        match self {
            Self::LoadBalancerNoTargets => Policy {
                core: self.core(),
                eligible_kind: "AWS::ElasticLoadBalancingV2::LoadBalancer",
                aws_service: "Elastic Load Balancing v2",
                sources: [
                    AwsSource::DescribeTargetGroups,
                    AwsSource::DescribeTargetHealth,
                ],
                units: "registered targets",
                evidenced_signal: "zero registered targets in the complete target-group scope",
                exclusions: [Exclusion::Failover, Exclusion::WarmTarget],
                remediation: Remediation::ReviewAndRemoveIdleLoadBalancer,
                remediation_guidance: "Review dependencies, then remove or repurpose the idle load balancer.",
            },
            Self::LoadBalancerEmptyListeners => Policy {
                core: self.core(),
                eligible_kind: "AWS::ElasticLoadBalancingV2::LoadBalancer",
                aws_service: "Elastic Load Balancing v2",
                sources: [
                    AwsSource::DescribeLoadBalancers,
                    AwsSource::DescribeListeners,
                ],
                units: "listeners",
                evidenced_signal: "zero listeners in the complete listener-set scope",
                exclusions: [Exclusion::HealthCheckListener, Exclusion::SharedListener],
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
    InvalidExclusion,
    UnknownRoleEvidence,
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
    Excluded(Exclusion),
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
#[allow(clippy::large_enum_variant)]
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
#[allow(clippy::arithmetic_side_effects)]
fn observation_fault<S: Copy>(observation: &Observation<S>) -> Option<NotAssessedReason> {
    let policy = observation.id.core();
    if observation.role_evidence == RoleEvidence::Unknown {
        return Some(NotAssessedReason::UnknownRoleEvidence);
    }
    let valid_role = matches!(
        (observation.id, observation.role_evidence),
        (_, RoleEvidence::Applicable | RoleEvidence::Unknown)
            | (
                CheckId::LoadBalancerNoTargets,
                RoleEvidence::Failover | RoleEvidence::WarmTarget
            )
            | (
                CheckId::LoadBalancerEmptyListeners,
                RoleEvidence::HealthCheckListener | RoleEvidence::SharedListener
            )
    );
    if !valid_role {
        return Some(NotAssessedReason::InvalidExclusion);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(observation_fault_spec);
        reveal(policy_core_spec);
        assert(policy == policy_core_spec(observation.id)) by (compute);
    }
    let result = match observation.source {
        None => Some(NotAssessedReason::MissingSource),
        Some(_) => match observation.dependency_source {
            None => Some(NotAssessedReason::MissingDependencySource),
            Some(_) => match observation.provenance {
                None => Some(NotAssessedReason::MissingProvenance),
                Some(_) => match observation.interval {
                    None => Some(NotAssessedReason::MissingInterval),
                    Some(interval) => {
                        if !interval.complete {
                            Some(NotAssessedReason::IncompleteInterval)
                        } else if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
                            Some(NotAssessedReason::InvalidInterval)
                        } else if interval.end_ms - interval.start_ms < policy.lookback_ms {
                            Some(NotAssessedReason::InsufficientLookback)
                        } else if interval.end_ms - interval.start_ms != policy.lookback_ms
                            || interval.start_ms % UTC_DAY_MS != 0
                        {
                            Some(NotAssessedReason::InvalidInterval)
                        } else {
                            match observation.scope {
                                EvidenceScope::Partial | EvidenceScope::Unknown => {
                                    Some(NotAssessedReason::IncompleteScope)
                                }
                                EvidenceScope::Complete => match observation.signal {
                                    Some(signal) if signal.count < 0 => {
                                        Some(NotAssessedReason::InvalidSignal)
                                    }
                                    Some(_) => None,
                                    None => Some(NotAssessedReason::MissingSignal),
                                },
                            }
                        }
                    }
                },
            },
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(observation_fault_spec);
        reveal(policy_core_spec);
        assert(policy == policy_core_spec(observation.id)) by (compute);
        assert(result == observation_fault_spec(*observation));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_spec(*observation)))]
fn eligible<S: Copy>(observation: &Observation<S>) -> bool {
    let policy = observation.id.core();
    let result = same_kind(observation.kind, policy.kind)
        && same_optional_source(&observation.source, &Some(policy.source))
        && same_optional_source(
            &observation.dependency_source,
            &Some(policy.dependency_source),
        )
        && match observation.signal {
            Some(signal) => {
                same_signal_unit(signal.unit, policy.unit)
                    && count_at_threshold(signal.count, policy.threshold)
            }
            None => false,
        };
    #[cfg(inventory_verus)]
    proof! {
        reveal(eligible_spec);
        reveal(policy_core_spec);
        assert(policy == policy_core_spec(observation.id)) by (compute);
        assert(result == eligible_spec(*observation));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int * right as int,
))]
pub fn checked_price_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn same_check_id(left: CheckId, right: CheckId) -> bool {
    matches!(
        (left, right),
        (
            CheckId::LoadBalancerNoTargets,
            CheckId::LoadBalancerNoTargets
        ) | (
            CheckId::LoadBalancerEmptyListeners,
            CheckId::LoadBalancerEmptyListeners
        )
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn same_kind(left: Kind, right: Kind) -> bool {
    matches!(
        (left, right),
        (Kind::Elbv2LoadBalancer, Kind::Elbv2LoadBalancer) | (Kind::Other, Kind::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn same_source(left: AwsSource, right: AwsSource) -> bool {
    matches!(
        (left, right),
        (
            AwsSource::DescribeLoadBalancers,
            AwsSource::DescribeLoadBalancers
        ) | (AwsSource::DescribeListeners, AwsSource::DescribeListeners)
            | (
                AwsSource::DescribeTargetGroups,
                AwsSource::DescribeTargetGroups
            )
            | (
                AwsSource::DescribeTargetHealth,
                AwsSource::DescribeTargetHealth
            )
            | (AwsSource::Other, AwsSource::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (*left == *right)))]
fn same_optional_source(left: &Option<AwsSource>, right: &Option<AwsSource>) -> bool {
    match (*left, *right) {
        (None, None) => true,
        (Some(left), Some(right)) => same_source(left, right),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn same_signal_unit(left: SignalUnit, right: SignalUnit) -> bool {
    matches!(
        (left, right),
        (SignalUnit::RegisteredTargets, SignalUnit::RegisteredTargets)
            | (SignalUnit::Listeners, SignalUnit::Listeners)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left == right)))]
fn same_interval(left: Interval, right: Interval) -> bool {
    left.start_ms == right.start_ms
        && left.end_ms == right.end_ms
        && left.complete == right.complete
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left.identity_model() == right.identity_model())))]
fn same_subject<S: SubjectIdentity>(left: &S, right: &S) -> bool {
    S::same_identity(left, right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_fault_spec(*observation, *price)))]
fn price_fault<S: Copy + SubjectIdentity>(
    observation: &Observation<S>,
    price: &Price<S>,
) -> Option<UnpricedReason> {
    let result = if !S::same_identity(&price.subject, &observation.subject) {
        Some(UnpricedReason::SubjectMismatch)
    } else if !same_check_id(price.id, observation.id) {
        Some(UnpricedReason::CheckMismatch)
    } else if let Some(interval) = observation.interval {
        if !same_interval(price.interval, interval) {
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
        } else if let Some(product) =
            checked_price_product(price.quantity_scaled, price.rate_minor_per_scaled_hour)
        {
            #[cfg(inventory_verus)]
            proof! {
                reveal(checked_price_product_spec);
                assert(checked_price_product_spec(
                    price.quantity_scaled,
                    price.rate_minor_per_scaled_hour,
                ).is_some());
                assert(checked_price_product_spec(
                    price.quantity_scaled,
                    price.rate_minor_per_scaled_hour,
                ).unwrap() == product);
            }
            if product % MONEY_SCALE != 0 {
                Some(UnpricedReason::InexactAmount)
            } else if product / MONEY_SCALE != price.amount_minor {
                Some(UnpricedReason::AmountQuantityMismatch)
            } else {
                None
            }
        } else {
            Some(UnpricedReason::AmountOverflow)
        }
    } else {
        Some(UnpricedReason::IntervalMismatch)
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(price_fault_spec);
        assert(result == price_fault_spec(*observation, *price));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_spec(*observation, amount_minor)))]
fn decision<S: Copy>(observation: &Observation<S>, amount_minor: i128) -> Decision {
    let result = match observation.role_evidence {
        RoleEvidence::Failover => Decision::Excluded(Exclusion::Failover),
        RoleEvidence::WarmTarget => Decision::Excluded(Exclusion::WarmTarget),
        RoleEvidence::HealthCheckListener => Decision::Excluded(Exclusion::HealthCheckListener),
        RoleEvidence::SharedListener => Decision::Excluded(Exclusion::SharedListener),
        RoleEvidence::Applicable if amount_minor > 0 => Decision::RemediationRecommended,
        RoleEvidence::Applicable => Decision::NoSavings,
        RoleEvidence::Unknown => Decision::NotAssessed,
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
fn matched<S: Copy + SubjectIdentity>(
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
    let outcome = if matches!(
        observation.role_evidence,
        RoleEvidence::Failover
            | RoleEvidence::WarmTarget
            | RoleEvidence::HealthCheckListener
            | RoleEvidence::SharedListener
    ) {
        decision(&observation, 0)
    } else {
        match pricing {
            Pricing::Priced(price) => decision(&observation, price.amount_minor),
            Pricing::Unpriced(_) => Decision::NotAssessed,
        }
    };
    let result = Classification::Match(Assessment {
        id: observation.id,
        subject: observation.subject,
        evidence: observation,
        pricing,
        decision: outcome,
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
fn classify_selection<S: Copy + SubjectIdentity>(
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(observation, price)))]
pub fn classify<S: Copy + SubjectIdentity>(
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
#[allow(clippy::large_enum_variant)]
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
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BatchError {
    #[error("batch exceeds the supported observation limit")]
    TooManyObservations,
    #[error("batch exceeds the supported price limit")]
    TooManyPrices,
    #[error("unable to allocate batch results")]
    AllocationFailed,
}

#[cfg(not(inventory_verus))]
fn same_key<S: SubjectIdentity>(left: &Observation<S>, right: &Observation<S>) -> bool {
    left.id == right.id && same_subject(&left.subject, &right.subject)
}

#[cfg(not(inventory_verus))]
fn price_key<S: SubjectIdentity>(observation: &Observation<S>, price: &Price<S>) -> bool {
    observation.id == price.id && same_subject(&observation.subject, &price.subject)
}

#[cfg(not(inventory_verus))]
fn push<S>(items: &mut Vec<Item<S>>, item: Item<S>) -> Result<(), BatchError> {
    items
        .try_reserve(1)
        .map_err(|_| BatchError::AllocationFailed)?;
    items.push(item);
    Ok(())
}

#[cfg(not(inventory_verus))]
pub fn assess_batch<S: Copy + Ord + SubjectIdentity>(
    observations: &[Observation<S>],
    prices: &[Price<S>],
) -> Result<Batch<S>, BatchError> {
    assess_batch_by(observations, prices, Ord::cmp)
}

#[cfg(not(inventory_verus))]
pub(super) fn assess_batch_by<S: Copy + PartialEq + SubjectIdentity>(
    observations: &[Observation<S>],
    prices: &[Price<S>],
    compare_subjects: impl Fn(&S, &S) -> std::cmp::Ordering,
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
        compare_subjects(left.subject(), right.subject()).then_with(|| left.id().cmp(&right.id()))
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
        if observation.role_evidence == RoleEvidence::Unknown {
            Some(NotAssessedReason::UnknownRoleEvidence)
        } else if !matches!(
            (observation.id, observation.role_evidence),
            (_, RoleEvidence::Applicable)
                | (CheckId::LoadBalancerNoTargets, RoleEvidence::Failover | RoleEvidence::WarmTarget)
                | (CheckId::LoadBalancerEmptyListeners, RoleEvidence::HealthCheckListener | RoleEvidence::SharedListener)
        ) {
            Some(NotAssessedReason::InvalidExclusion)
        } else if observation.source.is_none() {
            Some(NotAssessedReason::MissingSource)
        } else if observation.dependency_source.is_none() {
            Some(NotAssessedReason::MissingDependencySource)
        } else if observation.provenance.is_none() {
            Some(NotAssessedReason::MissingProvenance)
        } else {
            match observation.interval {
                None => Some(NotAssessedReason::MissingInterval),
                Some(interval) => {
                    if !interval.complete {
                        Some(NotAssessedReason::IncompleteInterval)
                    } else if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
                        Some(NotAssessedReason::InvalidInterval)
                    } else if interval.end_ms - interval.start_ms < policy.lookback_ms {
                        Some(NotAssessedReason::InsufficientLookback)
                    } else if interval.end_ms - interval.start_ms != policy.lookback_ms
                        || interval.start_ms % UTC_DAY_MS != 0
                    {
                        Some(NotAssessedReason::InvalidInterval)
                    } else if observation.scope == EvidenceScope::Partial || observation.scope == EvidenceScope::Unknown {
                        Some(NotAssessedReason::IncompleteScope)
                    } else {
                        match observation.signal {
                            Some(signal) if signal.count < 0 => Some(NotAssessedReason::InvalidSignal),
                            Some(_) => None,
                            None => Some(NotAssessedReason::MissingSignal),
                        }
                    }
                }
            }
        }
    }

    pub open spec fn eligible_spec<S>(observation: Observation<S>) -> bool {
        let policy = policy_core_spec(observation.id);
        observation.kind == policy.kind
            && observation.source == Some(policy.source)
            && observation.dependency_source == Some(policy.dependency_source)
            && observation.role_evidence != RoleEvidence::Unknown
            && match observation.signal {
                Some(signal) => signal.unit == policy.unit && signal.count == policy.threshold,
                None => false,
            }
    }

    #[verifier::opaque]
    pub open spec fn checked_price_product_spec(left: i128, right: i128) -> Option<i128> {
        left.checked_mul(right)
    }

    pub open spec fn price_fault_spec<S: SubjectIdentity>(observation: Observation<S>, price: Price<S>) -> Option<UnpricedReason> {
        if price.subject.identity_model() != observation.subject.identity_model() {
            Some(UnpricedReason::SubjectMismatch)
        } else if price.id != observation.id {
            Some(UnpricedReason::CheckMismatch)
        } else if match observation.interval {
            Some(interval) => price.interval != interval,
            None => true,
        } {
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
            match checked_price_product_spec(price.quantity_scaled, price.rate_minor_per_scaled_hour) {
                None => Some(UnpricedReason::AmountOverflow),
                Some(product) => {
                    if product % MONEY_SCALE != 0 {
                        Some(UnpricedReason::InexactAmount)
                    } else if product / MONEY_SCALE != price.amount_minor {
                        Some(UnpricedReason::AmountQuantityMismatch)
                    } else {
                        None
                    }
                }
            }
        }
    }

    pub open spec fn decision_spec<S>(observation: Observation<S>, amount_minor: i128) -> Decision {
        match observation.role_evidence {
            RoleEvidence::Failover => Decision::Excluded(Exclusion::Failover),
            RoleEvidence::WarmTarget => Decision::Excluded(Exclusion::WarmTarget),
            RoleEvidence::HealthCheckListener => Decision::Excluded(Exclusion::HealthCheckListener),
            RoleEvidence::SharedListener => Decision::Excluded(Exclusion::SharedListener),
            RoleEvidence::Applicable if amount_minor > 0 => Decision::RemediationRecommended,
            RoleEvidence::Applicable => Decision::NoSavings,
            RoleEvidence::Unknown => Decision::NotAssessed,
        }
    }

    pub open spec fn matched_spec<S: SubjectIdentity>(observation: Observation<S>, price: Option<Price<S>>) -> Classification<S> {
        let pricing = match price {
            None => Pricing::Unpriced(UnpricedReason::MissingPrice),
            Some(price) => match price_fault_spec(observation, price) {
                Some(reason) => Pricing::Unpriced(reason),
                None => Pricing::Priced(price),
            },
        };
        let decision = if matches!(
            observation.role_evidence,
            RoleEvidence::Failover
                | RoleEvidence::WarmTarget
                | RoleEvidence::HealthCheckListener
                | RoleEvidence::SharedListener
        ) {
            decision_spec(observation, 0)
        } else {
            match pricing {
                Pricing::Priced(price) => decision_spec(observation, price.amount_minor),
                Pricing::Unpriced(_) => Decision::NotAssessed,
            }
        };
        Classification::Match(Assessment {
            id: observation.id,
            subject: observation.subject,
            evidence: observation,
            pricing,
            decision,
        })
    }

    closed spec fn matched_selection_spec<S: SubjectIdentity>(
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

    closed spec fn classify_selection_spec<S: SubjectIdentity>(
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

    pub open spec fn classify_spec<S: SubjectIdentity>(observation: Observation<S>, price: Option<Price<S>>) -> Classification<S> {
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
