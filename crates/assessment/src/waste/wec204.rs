//! EC2 waste decisions for expiring reserved capacity and idle dedicated hosts.
//!
//! Proof witnesses call the executable production classifier through its verified
//! contract; there is no proof-only classifier. Missing evidence is `NotAssessed`,
//! never zero, a negative, or a savings claim.

#[cfg(not(inventory_verus))]
use crate::evidence::fact::EvidenceReference;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExpiringReservedCapacity,
    IdleDedicatedHost,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    ReservedCapacityReservation,
    DedicatedHost,
    Instance,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protection,
    Retention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    AccountRegion,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationEvidence {
    pub lookback_days: Option<i128>,
    pub dependency_scope: Option<DependencyScope>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wec204Evidence {
    pub resource_kind: ResourceKind,
    /// Whole days until reservation end; absent means unobserved.
    pub end_days_away: Option<i128>,
    /// Proven reservation instance count or dedicated-host allocation capacity.
    pub instance_count: i128,
    /// Per-instance monthly whole-cent rates for the same proven instances.
    pub reserved_monthly_cents: Option<i128>,
    pub on_demand_monthly_cents: Option<i128>,
    /// Metered host hours over the observation window.
    pub hours_used_over_lookback: Option<i128>,
    /// Metered host utilization and the exact window over which it was observed.
    pub utilization_percent: Option<i128>,
    pub utilization_lookback_days: Option<i128>,
    pub host_monthly_cents: Option<i128>,
    pub observation: ObservationEvidence,
    pub exclusion: Option<Exclusion>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wec204Config {
    pub expiry_horizon_days: i128,
    pub savings_threshold_cents: i128,
    pub required_lookback_days: i128,
    pub idle_utilization_threshold_percent: i128,
}

#[cfg(not(inventory_verus))]
impl Default for Wec204Config {
    fn default() -> Self {
        Self {
            expiry_horizon_days: 30,
            savings_threshold_cents: 1000,
            required_lookback_days: DEFAULT_REQUIRED_MIN_DAYS,
            idle_utilization_threshold_percent: DEFAULT_IDLE_UTILIZATION_PERCENT,
        }
    }
}

#[cfg(not(inventory_verus))]
pub const DEFAULT_REQUIRED_MIN_DAYS: i128 = 14;
#[cfg(not(inventory_verus))]
pub const DEFAULT_IDLE_UTILIZATION_PERCENT: i128 = 5;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingResourceIdentity,
    MissingObservation,
    ShortObservationWindow,
    MismatchedObservationWindow,
    MissingDependencyScope,
    MissingSignal,
    InvalidQuantity,
    InvalidConfig,
    InvalidCost,
    MissingReservedCost,
    MissingOnDemandCost,
    MissingHostCost,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
    Excluded(Exclusion),
}

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum ClassificationView {
        Priced { monthly_savings: int },
        BelowThreshold { delta: int },
        NotAssessed(NotAssessedReason),
        NotEligible,
        Excluded(Exclusion),
    }

    pub open spec fn classification_view(c: Classification) -> ClassificationView {
        match c {
            Classification::Priced { monthly_savings } =>
                ClassificationView::Priced { monthly_savings: monthly_savings as int },
            Classification::BelowThreshold { delta } =>
                ClassificationView::BelowThreshold { delta: delta as int },
            Classification::NotAssessed(reason) => ClassificationView::NotAssessed(reason),
            Classification::NotEligible => ClassificationView::NotEligible,
            Classification::Excluded(e) => ClassificationView::Excluded(e),
        }
    }

    pub open spec fn config_valid(cfg: Wec204Config) -> bool {
        cfg.expiry_horizon_days >= 0 && cfg.savings_threshold_cents > 0
            && cfg.required_lookback_days >= 0
            && 0 <= cfg.idle_utilization_threshold_percent <= 100
    }

    pub open spec fn observation_ok(o: ObservationEvidence, cfg: Wec204Config) -> bool {
        match o.lookback_days {
            Some(d) => d >= 0 && d >= cfg.required_lookback_days,
            None => false,
        }
    }

    pub open spec fn observed(ev: Wec204Evidence, cfg: Wec204Config) -> bool {
        config_valid(cfg) && observation_ok(ev.observation, cfg)
            && ev.observation.dependency_scope is Some
    }

    pub open spec fn ready(ev: Wec204Evidence, cfg: Wec204Config) -> bool {
        observed(ev, cfg) && ev.exclusion is None
    }

    pub open spec fn eligible(check: CheckId, ev: Wec204Evidence) -> bool {
        match check {
            CheckId::ExpiringReservedCapacity =>
                ev.resource_kind == ResourceKind::ReservedCapacityReservation && ev.instance_count > 0,
            CheckId::IdleDedicatedHost =>
                ev.resource_kind == ResourceKind::DedicatedHost && ev.instance_count > 0,
        }
    }

    pub open spec fn signal_present(check: CheckId, ev: Wec204Evidence) -> bool {
        match check {
            CheckId::ExpiringReservedCapacity => ev.end_days_away is Some,
            CheckId::IdleDedicatedHost => ev.hours_used_over_lookback is Some
                && ev.utilization_percent is Some && ev.utilization_lookback_days is Some,
        }
    }

    pub open spec fn signal_valid(check: CheckId, ev: Wec204Evidence) -> bool {
        match check {
            CheckId::ExpiringReservedCapacity => match ev.end_days_away {
                Some(d) => d >= 0,
                None => false,
            },
            CheckId::IdleDedicatedHost => match (
                ev.hours_used_over_lookback,
                ev.utilization_percent,
                ev.utilization_lookback_days,
            ) {
                (Some(h), Some(utilization), Some(window)) =>
                    h >= 0 && 0 <= utilization <= 100 && window >= 0,
                _ => false,
            },
        }
    }

    pub open spec fn signal_window_matches(check: CheckId, ev: Wec204Evidence) -> bool {
        match check {
            CheckId::ExpiringReservedCapacity => true,
            CheckId::IdleDedicatedHost => match (
                ev.utilization_lookback_days,
                ev.observation.lookback_days,
            ) {
                (Some(signal), Some(observed)) => signal == observed,
                _ => false,
            },
        }
    }

    pub open spec fn signal_matches(check: CheckId, ev: Wec204Evidence, cfg: Wec204Config) -> bool {
        match check {
            CheckId::ExpiringReservedCapacity => match ev.end_days_away {
                Some(d) => d <= cfg.expiry_horizon_days,
                None => false,
            },
            CheckId::IdleDedicatedHost => signal_window_matches(check, ev)
                && ev.hours_used_over_lookback == Some(0)
                && match ev.utilization_percent {
                    Some(utilization) => utilization <= cfg.idle_utilization_threshold_percent,
                    None => false,
                },
        }
    }

    pub open spec fn reserved_delta(ev: Wec204Evidence) -> int {
        let reserved = match ev.reserved_monthly_cents { Some(v) => v as int, None => 0 };
        let on_demand = match ev.on_demand_monthly_cents { Some(v) => v as int, None => 0 };
        (on_demand - reserved) * ev.instance_count as int
    }

    pub open spec fn host_delta(ev: Wec204Evidence) -> int {
        match ev.host_monthly_cents { Some(v) => v as int, None => 0 }
    }

    pub open spec fn delta_fits_i128(delta: int) -> bool {
        delta >= i128::MIN as int && delta <= i128::MAX as int
    }

    pub open spec fn threshold_spec(delta: int, threshold: int) -> ClassificationView {
        if delta > 0 && delta >= threshold {
            ClassificationView::Priced { monthly_savings: delta }
        } else {
            ClassificationView::BelowThreshold { delta }
        }
    }

    pub open spec fn signal_evaluated(check: CheckId, ev: Wec204Evidence, cfg: Wec204Config) -> bool {
        ready(ev, cfg) && eligible(check, ev) && signal_present(check, ev)
            && signal_valid(check, ev) && signal_matches(check, ev, cfg)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    classification_view(result) == threshold_spec(delta as int, threshold as int)
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Classify only the supplied resource observation. No I/O, pricing lookup, or
/// cross-resource aggregation occurs here.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    !config_valid(cfg) ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::InvalidConfig),
    config_valid(cfg) && ev.observation.lookback_days is Some
        && ev.observation.lookback_days.unwrap() < 0 ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::InvalidQuantity),
    config_valid(cfg) && ev.observation.lookback_days is None ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::MissingObservation),
    config_valid(cfg) && ev.observation.lookback_days is Some
        && ev.observation.lookback_days.unwrap() >= 0
        && ev.observation.lookback_days.unwrap() < cfg.required_lookback_days ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::ShortObservationWindow),
    config_valid(cfg) && observation_ok(ev.observation, cfg)
        && ev.observation.dependency_scope is None ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::MissingDependencyScope),
    observed(ev, cfg) && ev.exclusion is Some ==>
        classification_view(result) == ClassificationView::Excluded(ev.exclusion.unwrap()),
    ready(ev, cfg) && ev.instance_count < 0 ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::InvalidQuantity),
    ready(ev, cfg) && !eligible(check, ev) && ev.instance_count >= 0 ==>
        classification_view(result) == ClassificationView::NotEligible,
    ready(ev, cfg) && eligible(check, ev) && !signal_present(check, ev) ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::MissingSignal),
    ready(ev, cfg) && eligible(check, ev) && signal_present(check, ev) && !signal_valid(check, ev) ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::InvalidQuantity),
    ready(ev, cfg) && eligible(check, ev) && signal_present(check, ev) && signal_valid(check, ev)
        && !signal_window_matches(check, ev) ==>
        classification_view(result) == ClassificationView::NotAssessed(
            NotAssessedReason::MismatchedObservationWindow,
        ),
    ready(ev, cfg) && eligible(check, ev) && signal_present(check, ev) && signal_valid(check, ev)
        && signal_window_matches(check, ev) && !signal_matches(check, ev, cfg) ==>
        classification_view(result) == ClassificationView::NotEligible,
    signal_evaluated(check, ev, cfg) && check == CheckId::ExpiringReservedCapacity
        && ev.reserved_monthly_cents is None ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::MissingReservedCost),
    signal_evaluated(check, ev, cfg) && check == CheckId::ExpiringReservedCapacity
        && ev.reserved_monthly_cents is Some && ev.on_demand_monthly_cents is None ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::MissingOnDemandCost),
    signal_evaluated(check, ev, cfg) && check == CheckId::ExpiringReservedCapacity
        && ev.reserved_monthly_cents is Some && ev.on_demand_monthly_cents is Some
        && (ev.reserved_monthly_cents.unwrap() < 0 || ev.on_demand_monthly_cents.unwrap() < 0) ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::InvalidCost),
    signal_evaluated(check, ev, cfg) && check == CheckId::ExpiringReservedCapacity
        && ev.reserved_monthly_cents is Some && ev.on_demand_monthly_cents is Some
        && ev.reserved_monthly_cents.unwrap() >= 0 && ev.on_demand_monthly_cents.unwrap() >= 0
        && !delta_fits_i128(reserved_delta(ev)) ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    signal_evaluated(check, ev, cfg) && check == CheckId::ExpiringReservedCapacity
        && ev.reserved_monthly_cents is Some && ev.on_demand_monthly_cents is Some
        && ev.reserved_monthly_cents.unwrap() >= 0 && ev.on_demand_monthly_cents.unwrap() >= 0
        && delta_fits_i128(reserved_delta(ev)) ==>
        classification_view(result) == threshold_spec(reserved_delta(ev), cfg.savings_threshold_cents as int),
    signal_evaluated(check, ev, cfg) && check == CheckId::IdleDedicatedHost
        && ev.host_monthly_cents is None ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::MissingHostCost),
    signal_evaluated(check, ev, cfg) && check == CheckId::IdleDedicatedHost
        && ev.host_monthly_cents is Some && ev.host_monthly_cents.unwrap() < 0 ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::InvalidCost),
    signal_evaluated(check, ev, cfg) && check == CheckId::IdleDedicatedHost
        && ev.host_monthly_cents is Some && ev.host_monthly_cents.unwrap() >= 0 ==>
        classification_view(result) == threshold_spec(host_delta(ev), cfg.savings_threshold_cents as int),
))]
pub fn classify(check: CheckId, ev: Wec204Evidence, cfg: Wec204Config) -> Classification {
    if cfg.expiry_horizon_days < 0
        || cfg.savings_threshold_cents <= 0
        || cfg.required_lookback_days < 0
        || cfg.idle_utilization_threshold_percent < 0
        || cfg.idle_utilization_threshold_percent > 100
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidConfig);
    }
    let lookback_days = match ev.observation.lookback_days {
        Some(days) if days < 0 => {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        Some(days) => days,
        None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
    };
    if lookback_days < cfg.required_lookback_days {
        return Classification::NotAssessed(NotAssessedReason::ShortObservationWindow);
    }
    if ev.observation.dependency_scope.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if let Some(exclusion) = ev.exclusion {
        return Classification::Excluded(exclusion);
    }
    if ev.instance_count < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let eligible = match check {
        CheckId::ExpiringReservedCapacity => {
            ev.resource_kind == ResourceKind::ReservedCapacityReservation && ev.instance_count > 0
        }
        CheckId::IdleDedicatedHost => {
            ev.resource_kind == ResourceKind::DedicatedHost && ev.instance_count > 0
        }
    };
    if !eligible {
        return Classification::NotEligible;
    }

    match check {
        CheckId::ExpiringReservedCapacity => {
            let Some(end_days_away) = ev.end_days_away else {
                return Classification::NotAssessed(NotAssessedReason::MissingSignal);
            };
            if end_days_away < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if end_days_away > cfg.expiry_horizon_days {
                return Classification::NotEligible;
            }
            let Some(reserved) = ev.reserved_monthly_cents else {
                return Classification::NotAssessed(NotAssessedReason::MissingReservedCost);
            };
            let Some(on_demand) = ev.on_demand_monthly_cents else {
                return Classification::NotAssessed(NotAssessedReason::MissingOnDemandCost);
            };
            if reserved < 0 || on_demand < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidCost);
            }
            let Some(unit_delta) = on_demand.checked_sub(reserved) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            let Some(delta) = unit_delta.checked_mul(ev.instance_count) else {
                return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
            };
            threshold_classification(delta, cfg.savings_threshold_cents)
        }
        CheckId::IdleDedicatedHost => {
            let (Some(hours_used), Some(utilization), Some(utilization_lookback)) = (
                ev.hours_used_over_lookback,
                ev.utilization_percent,
                ev.utilization_lookback_days,
            ) else {
                return Classification::NotAssessed(NotAssessedReason::MissingSignal);
            };
            if hours_used < 0 || utilization < 0 || utilization > 100 || utilization_lookback < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if Some(utilization_lookback) != ev.observation.lookback_days {
                return Classification::NotAssessed(NotAssessedReason::MismatchedObservationWindow);
            }
            if hours_used != 0 || utilization > cfg.idle_utilization_threshold_percent {
                return Classification::NotEligible;
            }
            let Some(monthly_cents) = ev.host_monthly_cents else {
                return Classification::NotAssessed(NotAssessedReason::MissingHostCost);
            };
            if monthly_cents < 0 {
                return Classification::NotAssessed(NotAssessedReason::InvalidCost);
            }
            threshold_classification(monthly_cents, cfg.savings_threshold_cents)
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub evidenced_signal: &'static str,
    pub signal_units: &'static str,
    pub amount_units: &'static str,
    pub threshold_cents: i128,
    pub lookback_days: i128,
    pub expiry_horizon_days: i128,
    pub utilization_threshold_percent: Option<i128>,
    pub exclusions: [Exclusion; 2],
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const EXPIRING_RESERVED_CAPACITY_POLICY: Policy = Policy {
    check: CheckId::ExpiringReservedCapacity,
    eligible_kind: "EC2 reserved-capacity reservation with a proven positive instance count",
    aws_source: "EC2 DescribeReservedInstances/DescribeInstances joined to the matching price records",
    evidenced_signal: "reservation end date within the configured horizon and like-for-like reserved/on-demand monthly rates",
    signal_units: "whole days until reservation end",
    amount_units: "matched-price minor currency units per month",
    threshold_cents: 1000,
    lookback_days: DEFAULT_REQUIRED_MIN_DAYS,
    expiry_horizon_days: 30,
    utilization_threshold_percent: None,
    exclusions: [Exclusion::Protection, Exclusion::Retention],
    remediation: "review renewal or replacement only after the priced quantity and exclusion scope are confirmed",
};

#[cfg(not(inventory_verus))]
pub const IDLE_DEDICATED_HOST_POLICY: Policy = Policy {
    check: CheckId::IdleDedicatedHost,
    eligible_kind: "EC2 dedicated host with proven positive allocation capacity",
    aws_source: "EC2 DescribeDedicatedHosts joined to complete CloudWatch usage and the matching host price",
    evidenced_signal: "zero metered host hours and utilization at or below 5% over the exact complete observation window",
    signal_units: "metered host hours and percent utilization per matching lookback",
    amount_units: "matched-price minor currency units per month",
    threshold_cents: 1000,
    lookback_days: DEFAULT_REQUIRED_MIN_DAYS,
    expiry_horizon_days: 30,
    utilization_threshold_percent: Some(DEFAULT_IDLE_UTILIZATION_PERCENT),
    exclusions: [Exclusion::Protection, Exclusion::Retention],
    remediation: "review release or reassignment only when retention and protection do not block cleanup",
};

#[cfg(not(inventory_verus))]
pub const POLICY_TABLE: [&Policy; 2] = [
    &EXPIRING_RESERVED_CAPACITY_POLICY,
    &IDLE_DEDICATED_HOST_POLICY,
];

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExpiringReservedCapacity => "wec204.expiring_reserved_capacity",
            Self::IdleDedicatedHost => "wec204.idle_dedicated_host",
        }
    }

    pub const fn policy(self) -> &'static Policy {
        match self {
            Self::ExpiringReservedCapacity => &EXPIRING_RESERVED_CAPACITY_POLICY,
            Self::IdleDedicatedHost => &IDLE_DEDICATED_HOST_POLICY,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClassifiedResource<'a> {
    subject: &'a [u8],
    period: u64,
    check: CheckId,
    evidence: Wec204Evidence,
    evidence_reference: EvidenceReference,
    classification: Classification,
}

#[cfg(not(inventory_verus))]
impl<'a> ClassifiedResource<'a> {
    pub fn new(
        subject: &'a [u8],
        period: u64,
        check: CheckId,
        evidence: Wec204Evidence,
        evidence_reference: EvidenceReference,
        cfg: Wec204Config,
    ) -> Self {
        let classification = if subject.is_empty() {
            Classification::NotAssessed(NotAssessedReason::MissingResourceIdentity)
        } else {
            classify(check, evidence, cfg)
        };
        Self {
            subject,
            period,
            check,
            evidence,
            evidence_reference,
            classification,
        }
    }

    pub fn subject(&self) -> &'a [u8] {
        self.subject
    }
    pub fn period(&self) -> u64 {
        self.period
    }
    pub fn check(&self) -> CheckId {
        self.check
    }
    pub fn evidence(&self) -> Wec204Evidence {
        self.evidence
    }
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.evidence_reference
    }
    pub fn classification(&self) -> Classification {
        self.classification
    }

    /// Publication cannot re-classify or substitute an amount: every field comes
    /// from this one classified resource observation.
    pub fn publish(&self) -> Publication<'a> {
        match self.classification {
            Classification::Priced { monthly_savings } if monthly_savings > 0 => {
                Publication::Priced(Wec204SavingsRow {
                    subject: self.subject,
                    period: self.period,
                    check: self.check,
                    evidence: self.evidence,
                    evidence_reference: self.evidence_reference,
                    monthly_savings,
                })
            }
            classification => Publication::Unpriced(Unpriced {
                subject: self.subject,
                period: self.period,
                check: self.check,
                evidence: self.evidence,
                evidence_reference: self.evidence_reference,
                reason: UnpricedReason::from_classification(classification),
            }),
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wec204SavingsRow<'a> {
    subject: &'a [u8],
    period: u64,
    check: CheckId,
    evidence: Wec204Evidence,
    evidence_reference: EvidenceReference,
    monthly_savings: i128,
}

#[cfg(not(inventory_verus))]
impl<'a> Wec204SavingsRow<'a> {
    pub fn subject(&self) -> &'a [u8] {
        self.subject
    }
    pub fn period(&self) -> u64 {
        self.period
    }
    pub fn check(&self) -> CheckId {
        self.check
    }
    pub fn evidence(&self) -> Wec204Evidence {
        self.evidence
    }
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.evidence_reference
    }
    pub fn monthly_savings(&self) -> i128 {
        self.monthly_savings
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    NotAssessed(NotAssessedReason),
    BelowThreshold { delta: i128 },
    NotEligible,
    Excluded(Exclusion),
}

#[cfg(not(inventory_verus))]
impl UnpricedReason {
    fn from_classification(classification: Classification) -> Self {
        match classification {
            Classification::NotAssessed(reason) => Self::NotAssessed(reason),
            Classification::BelowThreshold { delta } => Self::BelowThreshold { delta },
            Classification::NotEligible => Self::NotEligible,
            Classification::Excluded(exclusion) => Self::Excluded(exclusion),
            Classification::Priced { .. } => {
                unreachable!("positive priced rows are handled by publish")
            }
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unpriced<'a> {
    subject: &'a [u8],
    period: u64,
    check: CheckId,
    evidence: Wec204Evidence,
    evidence_reference: EvidenceReference,
    reason: UnpricedReason,
}

#[cfg(not(inventory_verus))]
impl<'a> Unpriced<'a> {
    pub fn subject(&self) -> &'a [u8] {
        self.subject
    }
    pub fn period(&self) -> u64 {
        self.period
    }
    pub fn check(&self) -> CheckId {
        self.check
    }
    pub fn evidence(&self) -> Wec204Evidence {
        self.evidence
    }
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.evidence_reference
    }
    pub fn reason(&self) -> UnpricedReason {
        self.reason
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication<'a> {
    Priced(Wec204SavingsRow<'a>),
    Unpriced(Unpriced<'a>),
}

#[cfg(not(inventory_verus))]
pub fn recommendation_amount(row: &Wec204SavingsRow<'_>) -> Option<i128> {
    (row.monthly_savings > 0).then_some(row.monthly_savings)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeError {
    ConflictingPublication,
}

#[cfg(not(inventory_verus))]
fn same_recommendation_key(left: &Publication<'_>, right: &Publication<'_>) -> bool {
    match (left, right) {
        (Publication::Priced(a), Publication::Priced(b)) => {
            a.subject == b.subject && a.period == b.period && a.check == b.check
        }
        (Publication::Priced(a), Publication::Unpriced(b))
        | (Publication::Unpriced(b), Publication::Priced(a)) => {
            a.subject == b.subject && a.period == b.period && a.check == b.check
        }
        (Publication::Unpriced(a), Publication::Unpriced(b)) => {
            a.subject == b.subject && a.period == b.period && a.check == b.check
        }
    }
}

/// Deduplicate exact retries and reject conflicting amounts, evidence, or
/// outcomes for the same subject, period, and check. Distinct periods and check
/// IDs remain distinct. On error no partial vector escapes.
#[cfg(not(inventory_verus))]
pub fn intake_publications<'a>(
    publications: &[Publication<'a>],
) -> Result<Vec<Publication<'a>>, IntakeError> {
    let mut accepted: Vec<Publication<'a>> = Vec::new();
    for &publication in publications {
        if let Some(existing) = accepted
            .iter()
            .find(|existing| same_recommendation_key(existing, &publication))
        {
            if *existing == publication {
                continue;
            }
            return Err(IntakeError::ConflictingPublication);
        }
        accepted.push(publication);
    }
    Ok(accepted)
}

#[cfg(inventory_verus)]
#[path = "wec204/proofs.rs"]
mod proofs;

#[cfg(not(inventory_verus))]
#[path = "wec204/savings.rs"]
pub mod savings;

#[cfg(all(test, not(inventory_verus)))]
#[path = "wec204/tests.rs"]
mod tests;

#[cfg(all(test, not(inventory_verus)))]
#[path = "wec204/consumer_tests.rs"]
mod consumer_tests;

#[cfg(all(test, not(inventory_verus)))]
#[path = "wec204/controls.rs"]
mod controls;
