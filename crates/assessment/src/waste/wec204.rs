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

use flux_core::{idle_dedicated_host_signal_gate, reserved_capacity_signal_gate};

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
    Compliance,
    DisasterRecovery,
    ReservedHost,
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
    pub reservation_term_days: Option<i128>,
    pub reservation_coverage_complete: Option<bool>,
    pub eligible_workload_forecast: Option<i128>,
    pub renewal_planned: Option<bool>,
    pub instance_count: i128,
    pub host_allocated: Option<bool>,
    pub host_compliance_exception: Option<bool>,
    pub host_disaster_recovery_exception: Option<bool>,
    pub running_instances: Option<i128>,
    pub host_assignment_history_days: Option<i128>,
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
        hash_optional_i128(&mut hasher, self.reservation_term_days);
        hash_optional_bool(&mut hasher, self.reservation_coverage_complete);
        hash_optional_i128(&mut hasher, self.eligible_workload_forecast);
        hash_optional_bool(&mut hasher, self.renewal_planned);
        hasher.update(self.instance_count.to_le_bytes());
        hash_optional_i128(&mut hasher, self.reserved_monthly_cents);
        hash_optional_i128(&mut hasher, self.on_demand_monthly_cents);
        hash_optional_i128(&mut hasher, self.hours_used_over_lookback);
        hash_optional_i128(&mut hasher, self.utilization_percent);
        hash_optional_i128(&mut hasher, self.utilization_lookback_days);
        hash_optional_i128(&mut hasher, self.host_monthly_cents);
        hash_optional_bool(&mut hasher, self.host_allocated);
        hash_optional_bool(&mut hasher, self.host_compliance_exception);
        hash_optional_bool(&mut hasher, self.host_disaster_recovery_exception);
        hash_optional_i128(&mut hasher, self.running_instances);
        hash_optional_i128(&mut hasher, self.host_assignment_history_days);
        hash_optional_i128(&mut hasher, self.observation.lookback_days);
        hasher.update([match self.observation.dependency_scope {
            None => 0,
            Some(DependencyScope::AccountRegion) => 1,
        }]);
        hasher.update([match self.exclusion {
            None => 0,
            Some(Exclusion::Protection) => 1,
            Some(Exclusion::Retention) => 2,
            Some(Exclusion::Compliance) => 3,
            Some(Exclusion::DisasterRecovery) => 4,
            Some(Exclusion::ReservedHost) => 5,
        }]);
        EvidenceReference::from_bytes(hasher.finalize().into())
    }
}

#[cfg(not(inventory_verus))]
fn hash_optional_bool(hasher: &mut Sha256, value: Option<bool>) {
    hasher.update([match value {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    }]);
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
    pub required_lookback_days: i128,
}

#[cfg(not(inventory_verus))]
impl Default for Wec204Config {
    fn default() -> Self {
        Self {
            expiry_horizon_days: 30,
            required_lookback_days: DEFAULT_REQUIRED_MIN_DAYS,
        }
    }
}

#[cfg(not(inventory_verus))]
pub const DEFAULT_REQUIRED_MIN_DAYS: i128 = 30;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingResourceIdentity,
    MissingObservation,
    ShortObservationWindow,
    MismatchedObservationWindow,
    MissingDependencyScope,
    MissingSignal,
    MissingTerm,
    MissingReservationCoverage,
    MissingWorkloadForecast,
    MissingRenewalState,
    MissingAssignmentHistory,
    MissingComplianceExceptionState,
    MissingDisasterRecoveryExceptionState,
    InvalidQuantity,
    InvalidConfig,
    UnpricedCost,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingReason {
    ExpiringReservedCapacity,
    IdleDedicatedHost,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Finding(FindingReason),
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
    Excluded(Exclusion),
}

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, PartialEq, Eq)]

    pub enum ClassificationView {
        Finding(FindingReason),
        NoFinding(NoFindingReason),
        NotAssessed(NotAssessedReason),
        NotEligible,
        Excluded(Exclusion),
    }

    pub open spec fn classification_view(c: Classification) -> ClassificationView {
        match c {
            Classification::Finding(reason) => ClassificationView::Finding(reason),
            Classification::NoFinding(reason) => ClassificationView::NoFinding(reason),
            Classification::NotAssessed(reason) => ClassificationView::NotAssessed(reason),
            Classification::NotEligible => ClassificationView::NotEligible,
            Classification::Excluded(e) => ClassificationView::Excluded(e),
        }
    }

    pub open spec fn config_valid(cfg: Wec204Config) -> bool {
        cfg.expiry_horizon_days >= 0 && cfg.required_lookback_days >= 0
    }

    pub open spec fn ready(ev: Wec204Evidence, cfg: Wec204Config) -> bool {
        config_valid(cfg) && ev.observation.dependency_scope is Some && ev.exclusion is None
    }

    pub open spec fn eligible_spec(check: CheckId, ev: Wec204Evidence) -> bool {
        match (check, ev.resource_kind) {
            (CheckId::ExpiringReservedCapacity, ResourceKind::ReservedCapacityReservation) => true,
            (CheckId::IdleDedicatedHost, ResourceKind::DedicatedHost) => true,
            _ => false,
        }
    }

    pub open spec fn signal_reason(check: CheckId, ev: Wec204Evidence) -> Option<NotAssessedReason> {
        match check {
            CheckId::ExpiringReservedCapacity => {
                if ev.end_days_away is None { Some(NotAssessedReason::MissingSignal) }
                else if ev.reservation_term_days is None { Some(NotAssessedReason::MissingTerm) }
                else if ev.reservation_coverage_complete is None || ev.reservation_coverage_complete == Some(false) {
                    Some(NotAssessedReason::MissingReservationCoverage)
                } else if ev.eligible_workload_forecast is None {
                    Some(NotAssessedReason::MissingWorkloadForecast)
                } else if ev.renewal_planned is None {
                    Some(NotAssessedReason::MissingRenewalState)
                } else { None }
            },
            CheckId::IdleDedicatedHost => {
                if ev.host_allocated is None { Some(NotAssessedReason::MissingSignal) }
                else if ev.host_compliance_exception is None {
                    Some(NotAssessedReason::MissingComplianceExceptionState)
                }
                else if ev.host_disaster_recovery_exception is None {
                    Some(NotAssessedReason::MissingDisasterRecoveryExceptionState)
                }
                else if ev.host_assignment_history_days is None || ev.running_instances is None {
                    Some(NotAssessedReason::MissingAssignmentHistory)
                } else { None }
            },
        }
    }

    pub open spec fn signal_evaluated(check: CheckId, ev: Wec204Evidence, cfg: Wec204Config) -> bool {
        ready(ev, cfg) && eligible_spec(check, ev) && signal_reason(check, ev) is None
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn classify_spec(
        check: CheckId,
        ev: Wec204Evidence,
        cfg: Wec204Config,
    ) -> Classification {
        if cfg.expiry_horizon_days < 0 || cfg.required_lookback_days < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidConfig)
        } else if ev.observation.dependency_scope is None {
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        } else if ev.observation.lookback_days is None {
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        } else if let Some(observed_days) = ev.observation.lookback_days {
            if observed_days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if observed_days < cfg.required_lookback_days {
                Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
            } else if let Some(exclusion) = ev.exclusion {
                Classification::Excluded(exclusion)
            } else if ev.instance_count < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if ev.instance_count == 0 {
                Classification::NotEligible
            } else if check == CheckId::IdleDedicatedHost
                && ev.resource_kind == ResourceKind::DedicatedHost
                && ev.host_allocated is None {
                Classification::NotAssessed(NotAssessedReason::MissingSignal)
            } else if check == CheckId::IdleDedicatedHost
                && ev.resource_kind == ResourceKind::DedicatedHost
                && ev.host_compliance_exception is None {
                Classification::NotAssessed(NotAssessedReason::MissingComplianceExceptionState)
            } else if check == CheckId::IdleDedicatedHost
                && ev.resource_kind == ResourceKind::DedicatedHost
                && ev.host_disaster_recovery_exception is None {
                Classification::NotAssessed(NotAssessedReason::MissingDisasterRecoveryExceptionState)
            } else if check == CheckId::IdleDedicatedHost
                && ev.resource_kind == ResourceKind::DedicatedHost
                && ev.host_compliance_exception == Some(true) {
                Classification::Excluded(Exclusion::Compliance)
            } else if check == CheckId::IdleDedicatedHost
                && ev.resource_kind == ResourceKind::DedicatedHost
                && ev.host_disaster_recovery_exception == Some(true) {
                Classification::Excluded(Exclusion::DisasterRecovery)
            } else if !eligible_spec(check, ev) {
                Classification::NotEligible
            } else if check == CheckId::ExpiringReservedCapacity {
                let code = if ev.end_days_away is None {
                    0
                } else if ev.reservation_term_days is None {
                    10
                } else if ev.reservation_coverage_complete != Some(true) {
                    11
                } else if ev.eligible_workload_forecast is None {
                    12
                } else if ev.renewal_planned is None {
                    13
                } else if ev.end_days_away.unwrap_or(0) < 0
                    || ev.instance_count < 0
                    || ev.reservation_term_days.unwrap_or(0) <= 0
                    || ev.eligible_workload_forecast.unwrap_or(0) < 0
                {
                    1
                } else if ev.end_days_away.unwrap_or(0) > cfg.expiry_horizon_days {
                    3
                } else if ev.instance_count != 1
                    || ev.eligible_workload_forecast.unwrap_or(0) != 0
                    || ev.renewal_planned == Some(true)
                {
                    9
                } else {
                    4
                };
                match code {
                    0 => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                    10 => Classification::NotAssessed(NotAssessedReason::MissingTerm),
                    11 => Classification::NotAssessed(NotAssessedReason::MissingReservationCoverage),
                    12 => Classification::NotAssessed(NotAssessedReason::MissingWorkloadForecast),
                    13 => Classification::NotAssessed(NotAssessedReason::MissingRenewalState),
                    1 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                    3 | 9 => Classification::NoFinding(NoFindingReason::PredicateFalse),
                    4 => Classification::Finding(FindingReason::ExpiringReservedCapacity),
                    _ => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                }
            } else {
                let code = if ev.host_allocated is None {
                    0
                } else if ev.host_compliance_exception is None {
                    20
                } else if ev.host_disaster_recovery_exception is None {
                    21
                } else if ev.running_instances is None || ev.host_assignment_history_days is None {
                    5
                } else if ev.running_instances.unwrap_or(0) < 0
                    || ev.host_assignment_history_days.unwrap_or(0) < 0
                {
                    1
                } else if ev.host_assignment_history_days.unwrap_or(0) < cfg.required_lookback_days {
                    2
                } else if ev.host_allocated != Some(true) || ev.running_instances.unwrap_or(0) != 0 {
                    9
                } else {
                    4
                };
                match code {
                    0 => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                    20 => Classification::NotAssessed(NotAssessedReason::MissingComplianceExceptionState),
                    21 => Classification::NotAssessed(
                        NotAssessedReason::MissingDisasterRecoveryExceptionState,
                    ),
                    5 => Classification::NotAssessed(NotAssessedReason::MissingAssignmentHistory),
                    1 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                    2 => Classification::NotAssessed(NotAssessedReason::ShortObservationWindow),
                    9 => Classification::NoFinding(NoFindingReason::PredicateFalse),
                    4 => Classification::Finding(FindingReason::IdleDedicatedHost),
                    _ => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                }
            }
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_spec(check, ev),))]
fn eligible_resource(check: CheckId, ev: Wec204Evidence) -> bool {
    matches!(
        (check, ev.resource_kind),
        (
            CheckId::ExpiringReservedCapacity,
            ResourceKind::ReservedCapacityReservation
        ) | (CheckId::IdleDedicatedHost, ResourceKind::DedicatedHost)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, cfg),
))]
pub fn classify(check: CheckId, ev: Wec204Evidence, cfg: Wec204Config) -> Classification {
    if cfg.expiry_horizon_days < 0 || cfg.required_lookback_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidConfig);
    }
    if ev.observation.dependency_scope.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    let Some(observed_days) = ev.observation.lookback_days else {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    };
    if observed_days < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if observed_days < cfg.required_lookback_days {
        return Classification::NotAssessed(NotAssessedReason::ShortObservationWindow);
    }
    if let Some(exclusion) = ev.exclusion {
        return Classification::Excluded(exclusion);
    }
    if ev.instance_count < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if ev.instance_count == 0 {
        return Classification::NotEligible;
    }
    if matches!(check, CheckId::IdleDedicatedHost)
        && matches!(ev.resource_kind, ResourceKind::DedicatedHost)
    {
        if ev.host_allocated.is_none() {
            return Classification::NotAssessed(NotAssessedReason::MissingSignal);
        }
        if ev.host_compliance_exception.is_none() {
            return Classification::NotAssessed(NotAssessedReason::MissingComplianceExceptionState);
        }
        if ev.host_disaster_recovery_exception.is_none() {
            return Classification::NotAssessed(
                NotAssessedReason::MissingDisasterRecoveryExceptionState,
            );
        }
        if ev.host_compliance_exception == Some(true) {
            return Classification::Excluded(Exclusion::Compliance);
        }
        if ev.host_disaster_recovery_exception == Some(true) {
            return Classification::Excluded(Exclusion::DisasterRecovery);
        }
    }
    if !eligible_resource(check, ev) {
        return Classification::NotEligible;
    }
    match check {
        CheckId::ExpiringReservedCapacity => {
            let code = reserved_capacity_signal_gate(
                ev.end_days_away.is_some(),
                ev.end_days_away.unwrap_or(0),
                cfg.expiry_horizon_days,
                ev.instance_count,
                ev.reservation_term_days.is_some(),
                ev.reservation_term_days.unwrap_or(0),
                ev.reservation_coverage_complete.is_some(),
                ev.reservation_coverage_complete == Some(true),
                ev.eligible_workload_forecast.is_some(),
                ev.eligible_workload_forecast.unwrap_or(0),
                ev.renewal_planned.is_some(),
                ev.renewal_planned == Some(true),
            );
            match code {
                0 => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                10 => Classification::NotAssessed(NotAssessedReason::MissingTerm),
                11 => Classification::NotAssessed(NotAssessedReason::MissingReservationCoverage),
                12 => Classification::NotAssessed(NotAssessedReason::MissingWorkloadForecast),
                13 => Classification::NotAssessed(NotAssessedReason::MissingRenewalState),
                1 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                3 | 9 => Classification::NoFinding(NoFindingReason::PredicateFalse),
                4 => Classification::Finding(FindingReason::ExpiringReservedCapacity),
                _ => Classification::NotAssessed(NotAssessedReason::MissingSignal),
            }
        }
        CheckId::IdleDedicatedHost => {
            let code = idle_dedicated_host_signal_gate(
                ev.host_allocated.is_some(),
                ev.host_compliance_exception.is_some(),
                ev.host_disaster_recovery_exception.is_some(),
                ev.host_allocated == Some(true),
                ev.running_instances.is_some(),
                ev.running_instances.unwrap_or(0),
                ev.host_assignment_history_days.is_some(),
                ev.host_assignment_history_days.unwrap_or(0),
                cfg.required_lookback_days,
            );
            match code {
                0 => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                20 => {
                    Classification::NotAssessed(NotAssessedReason::MissingComplianceExceptionState)
                }
                21 => Classification::NotAssessed(
                    NotAssessedReason::MissingDisasterRecoveryExceptionState,
                ),
                5 => Classification::NotAssessed(NotAssessedReason::MissingAssignmentHistory),
                1 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                2 => Classification::NotAssessed(NotAssessedReason::ShortObservationWindow),
                9 => Classification::NoFinding(NoFindingReason::PredicateFalse),
                4 => Classification::Finding(FindingReason::IdleDedicatedHost),
                _ => Classification::NotAssessed(NotAssessedReason::MissingSignal),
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
    pub lookback_days: i128,
    pub expiry_horizon_days: i128,
    pub exclusions: [Exclusion; 5],
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const EXPIRING_RESERVED_CAPACITY_POLICY: Policy = Policy {
    check: CheckId::ExpiringReservedCapacity,
    eligible_kind: "EC2 reserved-capacity reservation with count exactly one",
    aws_source: RESERVED_CAPACITY_EVIDENCE_SOURCE,
    evidenced_signal: "reservation expires within 30 days, complete coverage, zero eligible workload forecast, and no renewal",
    signal_units: "whole days until reservation end",
    amount_units: "no price claim; evaluate the waste finding independently",
    lookback_days: DEFAULT_REQUIRED_MIN_DAYS,
    expiry_horizon_days: 30,
    exclusions: [
        Exclusion::Protection,
        Exclusion::Retention,
        Exclusion::Compliance,
        Exclusion::DisasterRecovery,
        Exclusion::ReservedHost,
    ],
    remediation: "review future demand and renewal options; do not treat reservation face value as realized savings",
};

#[cfg(not(inventory_verus))]
pub const IDLE_DEDICATED_HOST_POLICY: Policy = Policy {
    check: CheckId::IdleDedicatedHost,
    eligible_kind: "EC2 dedicated host with proven positive allocation capacity",
    aws_source: IDLE_DEDICATED_HOST_EVIDENCE_SOURCE,
    evidenced_signal: "allocated host with zero running instances over 30 days and explicit absence of compliance and disaster-recovery exceptions",
    signal_units: "assigned instance count over complete days",
    amount_units: "no price claim; evaluate the waste finding independently",
    lookback_days: DEFAULT_REQUIRED_MIN_DAYS,
    expiry_horizon_days: 0,
    exclusions: [
        Exclusion::Protection,
        Exclusion::Retention,
        Exclusion::Compliance,
        Exclusion::DisasterRecovery,
        Exclusion::ReservedHost,
    ],
    remediation: "review placement or release only after compliance and disaster-recovery requirements are confirmed",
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
        Publication::Unpriced(Unpriced {
            subject: self.subject,
            resource: self.resource,
            period: self.period,
            check: self.check,
            evidence: self.evidence,
            evidence_reference: self.evidence_reference,
            reason: UnpricedReason::from_classification(self.classification),
        })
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
    Finding(FindingReason),
    NoFinding(NoFindingReason),
    NotEligible,
    Excluded(Exclusion),
}

#[cfg(not(inventory_verus))]
impl UnpricedReason {
    fn from_classification(classification: Classification) -> Self {
        match classification {
            Classification::NotAssessed(reason) => Self::NotAssessed(reason),
            Classification::NoFinding(reason) => Self::NoFinding(reason),
            Classification::NotEligible => Self::NotEligible,
            Classification::Excluded(exclusion) => Self::Excluded(exclusion),
            Classification::Finding(reason) => Self::Finding(reason),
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
