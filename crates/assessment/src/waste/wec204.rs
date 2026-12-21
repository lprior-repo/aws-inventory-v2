#[cfg(not(inventory_verus))]
use crate::evidence::fact::EvidenceReference;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;
#[cfg(not(inventory_verus))]
use sha2::{Digest, Sha256};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wec204/flux_core.rs"]
mod flux_core;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExpiringReservedCapacity,
    IdleDedicatedHost,
}

#[cfg(not(inventory_verus))]
const RESERVED_CAPACITY_EVIDENCE_SOURCE: &str = "ec2://DescribeReservedInstances";
#[cfg(not(inventory_verus))]
const IDLE_DEDICATED_HOST_EVIDENCE_SOURCE: &str = "ec2://DescribeHosts";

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
    pub end_days_away: Option<i128>,
    pub instance_count: i128,
    pub reserved_monthly_cents: Option<i128>,
    pub on_demand_monthly_cents: Option<i128>,
    pub hours_used_over_lookback: Option<i128>,
    pub utilization_percent: Option<i128>,
    pub utilization_lookback_days: Option<i128>,
    pub host_monthly_cents: Option<i128>,
    pub observation: ObservationEvidence,
    pub exclusion: Option<Exclusion>,
}

#[cfg(not(inventory_verus))]
impl Wec204Evidence {
    pub fn evidence_reference(self, check: CheckId) -> EvidenceReference {
        let mut hasher = Sha256::new();
        hasher.update(b"aws-inventory-v2:wec204:evidence:v1");
        hasher.update([match check {
            CheckId::ExpiringReservedCapacity => 0,
            CheckId::IdleDedicatedHost => 1,
        }]);
        hasher.update([match self.resource_kind {
            ResourceKind::ReservedCapacityReservation => 0,
            ResourceKind::DedicatedHost => 1,
            ResourceKind::Instance => 2,
        }]);
        hash_optional_i128(&mut hasher, self.end_days_away);
        hasher.update(self.instance_count.to_le_bytes());
        hash_optional_i128(&mut hasher, self.reserved_monthly_cents);
        hash_optional_i128(&mut hasher, self.on_demand_monthly_cents);
        hash_optional_i128(&mut hasher, self.hours_used_over_lookback);
        hash_optional_i128(&mut hasher, self.utilization_percent);
        hash_optional_i128(&mut hasher, self.utilization_lookback_days);
        hash_optional_i128(&mut hasher, self.host_monthly_cents);
        hash_optional_i128(&mut hasher, self.observation.lookback_days);
        hasher.update([match self.observation.dependency_scope {
            None => 0,
            Some(DependencyScope::AccountRegion) => 1,
        }]);
        hasher.update([match self.exclusion {
            None => 0,
            Some(Exclusion::Protection) => 1,
            Some(Exclusion::Retention) => 2,
        }]);
        EvidenceReference::from_bytes(hasher.finalize().into())
    }
}

#[cfg(not(inventory_verus))]
fn hash_optional_i128(hasher: &mut Sha256, value: Option<i128>) {
    match value {
        Some(value) => {
            hasher.update([1]);
            hasher.update(value.to_le_bytes());
        }
        None => hasher.update([0]),
    }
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
    UnpricedCost,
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

    pub open spec fn eligible_spec(check: CheckId, ev: Wec204Evidence) -> bool {
        match (check, ev.resource_kind) {
            (CheckId::ExpiringReservedCapacity, ResourceKind::ReservedCapacityReservation) =>
                ev.instance_count > 0,
            (CheckId::IdleDedicatedHost, ResourceKind::DedicatedHost) =>
                ev.instance_count > 0,
            _ => false,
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


    pub open spec fn signal_evaluated(check: CheckId, ev: Wec204Evidence, cfg: Wec204Config) -> bool {
        ready(ev, cfg) && eligible_spec(check, ev) && signal_present(check, ev)
            && signal_valid(check, ev) && signal_matches(check, ev, cfg)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_spec(check, ev),))]
fn eligible_resource(check: CheckId, ev: Wec204Evidence) -> bool {
    let result = match (check, ev.resource_kind) {
        (CheckId::ExpiringReservedCapacity, ResourceKind::ReservedCapacityReservation) => {
            ev.instance_count > 0
        }
        (CheckId::IdleDedicatedHost, ResourceKind::DedicatedHost) => ev.instance_count > 0,
        _ => false,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(eligible_spec);
        assert(result == eligible_spec(check, ev));
    }
    result
}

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
    ready(ev, cfg) && !eligible_spec(check, ev) && ev.instance_count >= 0 ==>
        classification_view(result) == ClassificationView::NotEligible,
    ready(ev, cfg) && eligible_spec(check, ev) && !signal_present(check, ev) ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::MissingSignal),
    ready(ev, cfg) && eligible_spec(check, ev) && signal_present(check, ev) && !signal_valid(check, ev) ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::InvalidQuantity),
    ready(ev, cfg) && eligible_spec(check, ev) && signal_present(check, ev) && signal_valid(check, ev)
        && signal_window_matches(check, ev) && !signal_matches(check, ev, cfg) ==>
        classification_view(result) == ClassificationView::NotEligible,
    ready(ev, cfg) && eligible_spec(check, ev) && signal_present(check, ev) && signal_valid(check, ev)
        && !signal_window_matches(check, ev) ==>
        classification_view(result) == ClassificationView::NotAssessed(
            NotAssessedReason::MismatchedObservationWindow,
        ),
    signal_evaluated(check, ev, cfg) ==>
        classification_view(result) == ClassificationView::NotAssessed(NotAssessedReason::UnpricedCost),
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(config_valid);
        reveal(observation_ok);
        reveal(observed);
        reveal(ready);
        assert(ready(ev, cfg));
    }
    let eligible_resource = eligible_resource(check, ev);
    if !eligible_resource {
        return Classification::NotEligible;
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(eligible_spec);
        assert(eligible_spec(check, ev));
    }

    match check {
        CheckId::ExpiringReservedCapacity => {
            let (end_days_away_present, end_days_away) = match ev.end_days_away {
                Some(days) => (true, days),
                None => (false, 0),
            };
            let decision = flux_core::reserved_capacity_signal_gate(
                end_days_away_present,
                end_days_away,
                cfg.expiry_horizon_days,
            );
            #[cfg(inventory_verus)]
            proof! {
                reveal(signal_present);
                reveal(signal_valid);
                reveal(signal_matches);
            }
            match decision {
                0 => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                1 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                3 => Classification::NotEligible,
                4 => Classification::NotAssessed(NotAssessedReason::UnpricedCost),
                _ => unreachable!("invalid reserved-capacity signal decision"),
            }
        }
        CheckId::IdleDedicatedHost => {
            let (hours_used_present, hours_used) = match ev.hours_used_over_lookback {
                Some(hours) => (true, hours),
                None => (false, 0),
            };
            let (utilization_present, utilization) = match ev.utilization_percent {
                Some(utilization) => (true, utilization),
                None => (false, 0),
            };
            let (window_present, window) = match ev.utilization_lookback_days {
                Some(window) => (true, window),
                None => (false, 0),
            };
            let decision = flux_core::idle_dedicated_host_signal_gate(
                hours_used_present,
                hours_used,
                utilization_present,
                utilization,
                window_present,
                window,
                lookback_days,
                cfg.idle_utilization_threshold_percent,
            );
            #[cfg(inventory_verus)]
            proof! {
                reveal(signal_present);
                reveal(signal_valid);
                reveal(signal_window_matches);
                reveal(signal_matches);
            }
            match decision {
                0 => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                1 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                2 => Classification::NotAssessed(NotAssessedReason::MismatchedObservationWindow),
                3 => Classification::NotEligible,
                4 => Classification::NotAssessed(NotAssessedReason::UnpricedCost),
                _ => unreachable!("invalid dedicated-host signal decision"),
            }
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
    aws_source: RESERVED_CAPACITY_EVIDENCE_SOURCE,
    evidenced_signal: "reservation end date within the configured horizon; caller-supplied rate scalars do not establish savings",
    signal_units: "whole days until reservation end",
    amount_units: "no savings amount until an authoritative price is bound",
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
    aws_source: IDLE_DEDICATED_HOST_EVIDENCE_SOURCE,
    evidenced_signal: "zero CloudWatch-metered host hours and utilization at or below 5% over the exact complete observation window; caller-supplied rate scalars do not establish savings",
    signal_units: "metered host hours and percent utilization per matching lookback",
    amount_units: "no savings amount until an authoritative price is bound",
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
    resource: Option<&'a ResourceKey>,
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
            resource: None,
            period,
            check,
            evidence,
            evidence_reference,
            classification,
        }
    }

    pub fn new_for_resource(
        resource: &'a ResourceKey,
        period: u64,
        check: CheckId,
        evidence: Wec204Evidence,
        evidence_reference: EvidenceReference,
        cfg: Wec204Config,
    ) -> Self {
        let mut classified = Self::new(
            resource.id.as_str().as_bytes(),
            period,
            check,
            evidence,
            evidence_reference,
            cfg,
        );
        classified.resource = Some(resource);
        classified
    }

    pub fn subject(&self) -> &'a [u8] {
        self.subject
    }
    pub fn resource(&self) -> Option<&'a ResourceKey> {
        self.resource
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

    pub fn publish(&self) -> Publication<'a> {
        match self.classification {
            Classification::Priced { monthly_savings }
                if flux_core::positive_savings_amount(monthly_savings) =>
            {
                Publication::Priced(Wec204SavingsRow {
                    subject: self.subject,
                    resource: self.resource,
                    period: self.period,
                    check: self.check,
                    evidence: self.evidence,
                    evidence_reference: self.evidence_reference,
                    monthly_savings,
                })
            }
            classification => Publication::Unpriced(Unpriced {
                subject: self.subject,
                resource: self.resource,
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
    resource: Option<&'a ResourceKey>,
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
    pub fn resource(&self) -> Option<&'a ResourceKey> {
        self.resource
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
    resource: Option<&'a ResourceKey>,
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
    pub fn resource(&self) -> Option<&'a ResourceKey> {
        self.resource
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
    flux_core::positive_savings_amount(row.monthly_savings).then_some(row.monthly_savings)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub enum IntakeError {
    #[error("conflicting publication for the same recommendation key")]
    ConflictingPublication,
    #[error("too many publications")]
    TooManyPublications,
    #[error("publication allocation failed")]
    AllocationFailed,
}

#[cfg(not(inventory_verus))]
fn same_resource_key(left: Option<&ResourceKey>, right: Option<&ResourceKey>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        (None, None) => true,
        _ => false,
    }
}

#[cfg(not(inventory_verus))]
fn same_recommendation_key(left: &Publication<'_>, right: &Publication<'_>) -> bool {
    match (left, right) {
        (Publication::Priced(a), Publication::Priced(b)) => {
            same_resource_key(a.resource, b.resource)
                && a.subject == b.subject
                && a.period == b.period
                && a.check == b.check
        }
        (Publication::Priced(a), Publication::Unpriced(b))
        | (Publication::Unpriced(b), Publication::Priced(a)) => {
            same_resource_key(a.resource, b.resource)
                && a.subject == b.subject
                && a.period == b.period
                && a.check == b.check
        }
        (Publication::Unpriced(a), Publication::Unpriced(b)) => {
            same_resource_key(a.resource, b.resource)
                && a.subject == b.subject
                && a.period == b.period
                && a.check == b.check
        }
    }
}

#[cfg(not(inventory_verus))]
pub fn intake_publications<'a>(
    publications: &[Publication<'a>],
) -> Result<Vec<Publication<'a>>, IntakeError> {
    if publications.len() > crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS {
        return Err(IntakeError::TooManyPublications);
    }
    let mut accepted: Vec<Publication<'a>> = Vec::new();
    accepted
        .try_reserve_exact(publications.len())
        .map_err(|_| IntakeError::AllocationFailed)?;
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

#[cfg(not(inventory_verus))]
impl<'a> Publication<'a> {
    pub(super) fn with_resource(self, resource: &'a ResourceKey) -> Self {
        match self {
            Self::Priced(mut row) => {
                row.resource = Some(resource);
                Self::Priced(row)
            }
            Self::Unpriced(mut row) => {
                row.resource = Some(resource);
                Self::Unpriced(row)
            }
        }
    }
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
