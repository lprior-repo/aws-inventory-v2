#[cfg(inventory_verus)]
use vstd::arithmetic::div_mod::rust_div;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(all(not(inventory_verus), not(flux)))]
pub mod consumer;

pub const HOUR_SCALE: i128 = 10_000_000_000;
pub const LOOKBACK_HOURS: i64 = 720;
#[cfg(not(flux))]
pub const SCALED_UNITS_PER_MINOR: i128 = 100_000_000;

#[cfg(not(flux))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == scaled_to_minor_spec(scaled),
))]
#[must_use]
pub fn scaled_to_minor(scaled: i128) -> Option<i128> {
    if scaled < 0 {
        Some(scaled)
    } else {
        scaled.checked_div(100_000_000)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyId {
    #[cfg_attr(flux, flux::variant(PolicyId[0]))]
    UnreferencedEndpoint,
    #[cfg_attr(flux, flux::variant(PolicyId[1]))]
    DisabledRegionRetainedAddress,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkKind {
    #[cfg_attr(flux, flux::variant(NetworkKind[0]))]
    VpcEndpoint,
    #[cfg_attr(flux, flux::variant(NetworkKind[1]))]
    PublicIpv4,
}

impl PolicyId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::sig(fn(id: PolicyId[@kind]) -> i128[kind]))]
    #[must_use]
    pub const fn indexed(self) -> i128 {
        match self {
            Self::UnreferencedEndpoint => 0,
            Self::DisabledRegionRetainedAddress => 1,
        }
    }
}

impl PolicyId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnreferencedEndpoint => "wnetwork07.unreferenced_endpoint",
            Self::DisabledRegionRetainedAddress => "wnetwork07.disabled_region_retained_address",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Usd,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceSource {
    AwsPriceIndex,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingDeployment,
    MissingObservationInterval,
    InvalidObservationInterval,
    MissingDependencyScope,
    MissingRegionStatus,
    MissingRetentionEvidence,
    MissingQuantity,
    InvalidQuantity,
    QuantityIntervalMismatch,
    MissingPrice,
    MissingPriceProvenance,
    InvalidPrice,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    RateUnavailable,
    AmbiguousRate,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    None,
    NeedsPricing,
    ReviewRemediation,
    BlockedByProtection,
    BlockedByRetention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Priced { amount_minor: i128 },
    BelowThreshold { amount_minor: i128 },
    Unpriced(UnpricedReason),
    NoMatch,
    Unknown(UnknownReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(start_hour: int, end_hour: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    #[cfg_attr(flux, flux::field(i64[start_hour]))]
    pub start_hour: i64,
    #[cfg_attr(flux, flux::field(i64[end_hour]))]
    pub end_hour: i64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(active_references: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    #[cfg_attr(flux, flux::variant((u64[@active_references]) -> DependencyScope[active_references]))]
    Complete { active_references: u64 },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(protected: bool, retention_required: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub deployed: Option<bool>,
    pub interval: Option<Interval>,
    pub dependency_scope: Option<DependencyScope>,
    pub region_enabled: Option<bool>,
    pub address_retained: Option<bool>,
    #[cfg_attr(flux, flux::field(bool[protected]))]
    pub protected: bool,
    #[cfg_attr(flux, flux::field(bool[retention_required]))]
    pub retention_required: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChargeEvidence {
    pub quantity_scaled: Option<i128>,
    pub amount_minor: Option<i128>,
    pub currency: Option<Currency>,
    pub source: Option<PriceSource>,
    pub provenance_present: bool,
    pub unpriced_reason: Option<UnpricedReason>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(
    policy_index: int,
    evidence_protected: bool,
    evidence_retention_required: bool,
))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    #[cfg_attr(flux, flux::field(PolicyId[policy_index]))]
    pub id: PolicyId,
    pub kind: NetworkKind,
    #[cfg_attr(flux, flux::field(Evidence[evidence_protected, evidence_retention_required]))]
    pub evidence: Evidence,
    pub charge: ChargeEvidence,
    pub decision: Decision,
    pub guidance: Guidance,
}

impl Assessment {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[must_use]
    pub const fn savings_minor(&self) -> Option<i128> {
        match self.decision {
            Decision::Priced { amount_minor } => Some(amount_minor),
            Decision::BelowThreshold { .. }
            | Decision::Unpriced(_)
            | Decision::NoMatch
            | Decision::Unknown(_) => None,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[must_use]
    pub const fn observed_charge_minor(&self) -> Option<i128> {
        match self.decision {
            Decision::Priced { amount_minor } | Decision::BelowThreshold { amount_minor } => {
                Some(amount_minor)
            }
            Decision::Unpriced(_) | Decision::NoMatch | Decision::Unknown(_) => None,
        }
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: PolicyId,
    pub eligible_kind: NetworkKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_minor: i128,
    pub lookback_hours: i64,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub const POLICIES: [Policy; 2] = [
    Policy {
        id: PolicyId::UnreferencedEndpoint,
        eligible_kind: NetworkKind::VpcEndpoint,
        aws_source: "AWS::EC2::VPCEndpoint + complete VPC dependency inventory",
        units: "scaled endpoint-hours and USD minor units",
        evidenced_signal: "deployed endpoint with zero active references for the full lookback",
        threshold_minor: 100,
        lookback_hours: LOOKBACK_HOURS,
        exclusions: "active references, incomplete dependency scope, protected endpoints",
        remediation: "review then remove the unreferenced VPC endpoint; protection blocks cleanup",
    },
    Policy {
        id: PolicyId::DisabledRegionRetainedAddress,
        eligible_kind: NetworkKind::PublicIpv4,
        aws_source: "AWS::EC2::EIP + regional enablement and address retention inventory",
        units: "scaled address-hours and USD minor units",
        evidenced_signal: "retained address in an evidenced disabled region for the full lookback",
        threshold_minor: 200,
        lookback_hours: LOOKBACK_HOURS,
        exclusions: "enabled regions, released addresses, retention locks, protected addresses",
        remediation: "review region re-enablement then release; retention blocks cleanup",
    },
];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(id: PolicyId[@kind]) -> NetworkKind[if kind == 0 { 0 } else { 1 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_kind_spec(id)))]
#[must_use]
pub const fn policy_kind(id: PolicyId) -> NetworkKind {
    match id {
        PolicyId::UnreferencedEndpoint => NetworkKind::VpcEndpoint,
        PolicyId::DisabledRegionRetainedAddress => NetworkKind::PublicIpv4,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(id: PolicyId[@kind]) -> i128[if kind == 0 { 100 } else { 200 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_spec(id)))]
#[must_use]
pub const fn threshold_for(id: PolicyId) -> i128 {
    match id {
        PolicyId::UnreferencedEndpoint => 100,
        PolicyId::DisabledRegionRetainedAddress => 200,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == priced_spec(amount, threshold),
))]
#[cfg_attr(flux, flux::sig(fn(amount: i128[@a], threshold: i128[@t]) -> bool[a > 0 && a >= t]))]
#[must_use]
pub fn priced(amount: i128, threshold: i128) -> bool {
    super::micros::meets_threshold(amount, threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_valid_spec(interval)))]
#[must_use]
pub fn interval_valid(interval: Interval) -> bool {
    interval.end_hour.checked_sub(interval.start_hour) == Some(720)
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn scaled_to_minor_spec(scaled: i128) -> Option<i128> {
        if scaled < 0 {
            Some(scaled)
        } else {
            Some(rust_div(scaled as int, 100_000_000 as int) as i128)
        }
    }

    pub open spec fn policy_kind_spec(id: PolicyId) -> NetworkKind {
        match id {
            PolicyId::UnreferencedEndpoint => NetworkKind::VpcEndpoint,
            PolicyId::DisabledRegionRetainedAddress => NetworkKind::PublicIpv4,
        }
    }

    pub open spec fn threshold_spec(id: PolicyId) -> i128 {
        match id {
            PolicyId::UnreferencedEndpoint => 100,
            PolicyId::DisabledRegionRetainedAddress => 200,
        }
    }

    pub open spec fn priced_spec(amount: i128, threshold: i128) -> bool {
        amount > 0 && amount >= threshold
    }

    pub open spec fn interval_valid_spec(interval: Interval) -> bool {
        interval.end_hour as int - interval.start_hour as int == 720
    }

    pub open spec fn deployment_gate_spec(
        eligible: bool,
        deployed_present: bool,
        deployed: bool,
        interval_present: bool,
        interval_valid: bool,
    ) -> DeploymentGate {
        if !eligible {
            DeploymentGate::NotEligible
        } else if !deployed_present {
            DeploymentGate::MissingDeployment
        } else if !deployed {
            DeploymentGate::NotDeployed
        } else if !interval_present {
            DeploymentGate::MissingInterval
        } else if !interval_valid {
            DeploymentGate::InvalidInterval
        } else {
            DeploymentGate::Ready
        }
    }

    pub open spec fn decision_spec(
        id: PolicyId,
        kind: NetworkKind,
        evidence: Evidence,
        charge: ChargeEvidence,
    ) -> Decision {
        match (id, kind) {
            (PolicyId::UnreferencedEndpoint, NetworkKind::VpcEndpoint) => {
                match evidence.deployed {
                    None => Decision::Unknown(UnknownReason::MissingDeployment),
                    Some(false) => Decision::NoMatch,
                    Some(true) => match evidence.interval {
                        None => Decision::Unknown(UnknownReason::MissingObservationInterval),
                        Some(interval) if !interval_valid_spec(interval) => {
                            Decision::Unknown(UnknownReason::InvalidObservationInterval)
                        }
                        Some(_) => endpoint_decision_spec(evidence, charge),
                    },
                }
            }
            (PolicyId::DisabledRegionRetainedAddress, NetworkKind::PublicIpv4) => {
                match evidence.deployed {
                    None => Decision::Unknown(UnknownReason::MissingDeployment),
                    Some(false) => Decision::NoMatch,
                    Some(true) => match evidence.interval {
                        None => Decision::Unknown(UnknownReason::MissingObservationInterval),
                        Some(interval) if !interval_valid_spec(interval) => {
                            Decision::Unknown(UnknownReason::InvalidObservationInterval)
                        }
                        Some(_) => address_decision_spec(evidence, charge),
                    },
                }
            }
            _ => Decision::NoMatch,
        }
    }

    pub open spec fn endpoint_decision_spec(evidence: Evidence, charge: ChargeEvidence) -> Decision {
        match evidence.dependency_scope {
            None => Decision::Unknown(UnknownReason::MissingDependencyScope),
            Some(DependencyScope::Complete { active_references }) if active_references > 0 => {
                Decision::NoMatch
            }
            Some(DependencyScope::Complete { .. }) => charge_decision_spec(
                charge,
                threshold_spec(PolicyId::UnreferencedEndpoint),
            ),
        }
    }

    pub open spec fn address_decision_spec(evidence: Evidence, charge: ChargeEvidence) -> Decision {
        match evidence.region_enabled {
            None => Decision::Unknown(UnknownReason::MissingRegionStatus),
            Some(true) => Decision::NoMatch,
            Some(false) => match evidence.address_retained {
                None => Decision::Unknown(UnknownReason::MissingRetentionEvidence),
                Some(false) => Decision::NoMatch,
                Some(true) => charge_decision_spec(
                    charge,
                    threshold_spec(PolicyId::DisabledRegionRetainedAddress),
                ),
            },
        }
    }

    pub open spec fn charge_conflict_spec(charge: ChargeEvidence) -> bool {
        match charge.amount_minor {
            Some(_) => match charge.unpriced_reason {
                Some(_) => true,
                None => false,
            },
            None => match charge.currency {
                Some(_) => true,
                None => match charge.source {
                    Some(_) => true,
                    None => charge.provenance_present,
                },
            },
        }
    }

    pub open spec fn charge_decision_spec(charge: ChargeEvidence, threshold: i128) -> Decision {
        if charge_conflict_spec(charge) {
            Decision::Unknown(UnknownReason::ConflictingEvidence)
        } else {
            match charge.quantity_scaled {
                None => Decision::Unknown(UnknownReason::MissingQuantity),
                Some(quantity) if quantity < 0 => Decision::Unknown(UnknownReason::InvalidQuantity),
                Some(quantity) if quantity != 720 as i128 * 10_000_000_000 => {
                    Decision::Unknown(UnknownReason::QuantityIntervalMismatch)
                }
                Some(_) => match charge.amount_minor {
                    None => match charge.unpriced_reason {
                        Some(reason) => Decision::Unpriced(reason),
                        None => Decision::Unknown(UnknownReason::MissingPrice),
                    },
                    Some(amount) if amount < 0 => Decision::Unknown(UnknownReason::InvalidPrice),
                    Some(amount) => match charge.currency {
                        None => Decision::Unknown(UnknownReason::MissingPriceProvenance),
                        Some(_) => match charge.source {
                            None => Decision::Unknown(UnknownReason::MissingPriceProvenance),
                            Some(_) if !charge.provenance_present => {
                                Decision::Unknown(UnknownReason::MissingPriceProvenance)
                            }
                            Some(_) if priced_spec(amount, threshold) => {
                                Decision::Priced { amount_minor: amount }
                            }
                            Some(_) => Decision::BelowThreshold { amount_minor: amount },
                        },
                    },
                },
            }
        }
    }

    pub open spec fn guidance_spec(evidence: Evidence, decision: Decision) -> Guidance {
        match decision {
            Decision::Priced { .. } if evidence.protected => Guidance::BlockedByProtection,
            Decision::Priced { .. } if evidence.retention_required => Guidance::BlockedByRetention,
            Decision::Priced { .. } => Guidance::ReviewRemediation,
            Decision::Unpriced(_) => Guidance::NeedsPricing,
            _ => Guidance::None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == charge_conflict_spec(charge),
))]
#[must_use]
pub fn charge_conflict(charge: ChargeEvidence) -> bool {
    match charge.amount_minor {
        Some(_) => charge.unpriced_reason.is_some(),
        None => match charge.currency {
            Some(_) => true,
            None => match charge.source {
                Some(_) => true,
                None => charge.provenance_present,
            },
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == charge_decision_spec(charge, threshold),
))]
#[must_use]
pub fn charge_decision(charge: ChargeEvidence, threshold: i128) -> Decision {
    if charge_conflict(charge) {
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    } else {
        match charge.quantity_scaled {
            None => Decision::Unknown(UnknownReason::MissingQuantity),
            Some(quantity) if quantity < 0 => Decision::Unknown(UnknownReason::InvalidQuantity),
            Some(quantity) if quantity != 720_i128 * 10_000_000_000 => {
                Decision::Unknown(UnknownReason::QuantityIntervalMismatch)
            }
            Some(_) => match charge.amount_minor {
                None => match charge.unpriced_reason {
                    Some(reason) => Decision::Unpriced(reason),
                    None => Decision::Unknown(UnknownReason::MissingPrice),
                },
                Some(amount) if amount < 0 => Decision::Unknown(UnknownReason::InvalidPrice),
                Some(amount) => match charge.currency {
                    None => Decision::Unknown(UnknownReason::MissingPriceProvenance),
                    Some(_) => match charge.source {
                        None => Decision::Unknown(UnknownReason::MissingPriceProvenance),
                        Some(_) if !charge.provenance_present => {
                            Decision::Unknown(UnknownReason::MissingPriceProvenance)
                        }
                        Some(_) if priced(amount, threshold) => Decision::Priced {
                            amount_minor: amount,
                        },
                        Some(_) => Decision::BelowThreshold {
                            amount_minor: amount,
                        },
                    },
                },
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if !scope_present { 0i128 } else if active_references > 0 { 1i128 } else { 2i128 }))]
#[cfg_attr(flux, flux::sig(fn(scope_present: bool, active_references: u64) -> i128[if !scope_present { 0 } else if active_references > 0 { 1 } else { 2 }]))]
#[must_use]
pub fn endpoint_scope_gate(scope_present: bool, active_references: u64) -> i128 {
    if !scope_present {
        0
    } else if active_references > 0 {
        1
    } else {
        2
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == endpoint_decision_spec(evidence, charge),
))]
#[must_use]
pub fn endpoint_decision(evidence: Evidence, charge: ChargeEvidence) -> Decision {
    let (scope_present, active_references) = match evidence.dependency_scope {
        None => (false, 0),
        Some(DependencyScope::Complete { active_references }) => (true, active_references),
    };
    match endpoint_scope_gate(scope_present, active_references) {
        0 => Decision::Unknown(UnknownReason::MissingDependencyScope),
        1 => Decision::NoMatch,
        _ => charge_decision(charge, threshold_for(PolicyId::UnreferencedEndpoint)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if !region_present { 0i128 } else if region_enabled { 1i128 } else if !retention_present { 2i128 } else if !address_retained { 3i128 } else { 4i128 }))]
#[cfg_attr(flux, flux::sig(fn(region_present: bool, region_enabled: bool, retention_present: bool, address_retained: bool) -> i128[if !region_present { 0 } else if region_enabled { 1 } else if !retention_present { 2 } else if !address_retained { 3 } else { 4 }]))]
#[must_use]
pub fn address_evidence_gate(
    region_present: bool,
    region_enabled: bool,
    retention_present: bool,
    address_retained: bool,
) -> i128 {
    if !region_present {
        0
    } else if region_enabled {
        1
    } else if !retention_present {
        2
    } else if !address_retained {
        3
    } else {
        4
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == address_decision_spec(evidence, charge),
))]
#[must_use]
pub fn address_decision(evidence: Evidence, charge: ChargeEvidence) -> Decision {
    let (region_present, region_enabled) = match evidence.region_enabled {
        None => (false, false),
        Some(value) => (true, value),
    };
    let (retention_present, address_retained) = match evidence.address_retained {
        None => (false, false),
        Some(value) => (true, value),
    };
    match address_evidence_gate(
        region_present,
        region_enabled,
        retention_present,
        address_retained,
    ) {
        0 => Decision::Unknown(UnknownReason::MissingRegionStatus),
        1 => Decision::NoMatch,
        2 => Decision::Unknown(UnknownReason::MissingRetentionEvidence),
        3 => Decision::NoMatch,
        _ => charge_decision(
            charge,
            threshold_for(PolicyId::DisabledRegionRetainedAddress),
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(status: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeploymentGate {
    #[cfg_attr(flux, flux::variant(DeploymentGate[0]))]
    NotEligible,
    #[cfg_attr(flux, flux::variant(DeploymentGate[1]))]
    MissingDeployment,
    #[cfg_attr(flux, flux::variant(DeploymentGate[2]))]
    NotDeployed,
    #[cfg_attr(flux, flux::variant(DeploymentGate[3]))]
    MissingInterval,
    #[cfg_attr(flux, flux::variant(DeploymentGate[4]))]
    InvalidInterval,
    #[cfg_attr(flux, flux::variant(DeploymentGate[5]))]
    Ready,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == deployment_gate_spec(eligible, deployed_present, deployed, interval_present, interval_is_valid),
))]
#[cfg_attr(flux, flux::sig(fn(eligible: bool, deployed_present: bool, deployed: bool, interval_present: bool, interval_is_valid: bool) -> DeploymentGate[if !eligible { 0 } else if !deployed_present { 1 } else if !deployed { 2 } else if !interval_present { 3 } else if !interval_is_valid { 4 } else { 5 }]))]
pub(crate) fn deployment_gate(
    eligible: bool,
    deployed_present: bool,
    deployed: bool,
    interval_present: bool,
    interval_is_valid: bool,
) -> DeploymentGate {
    if !eligible {
        DeploymentGate::NotEligible
    } else if !deployed_present {
        DeploymentGate::MissingDeployment
    } else if !deployed {
        DeploymentGate::NotDeployed
    } else if !interval_present {
        DeploymentGate::MissingInterval
    } else if !interval_is_valid {
        DeploymentGate::InvalidInterval
    } else {
        DeploymentGate::Ready
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == decision_spec(id, kind, evidence, charge),
))]
#[must_use]
pub fn decide(
    id: PolicyId,
    kind: NetworkKind,
    evidence: Evidence,
    charge: ChargeEvidence,
) -> Decision {
    let deployed = match evidence.deployed {
        Some(value) => (true, value),
        None => (false, false),
    };
    let interval = match evidence.interval {
        Some(value) => (true, interval_valid(value)),
        None => (false, false),
    };
    let eligible = matches!(
        (id, kind),
        (PolicyId::UnreferencedEndpoint, NetworkKind::VpcEndpoint)
            | (
                PolicyId::DisabledRegionRetainedAddress,
                NetworkKind::PublicIpv4
            )
    );
    match deployment_gate(eligible, deployed.0, deployed.1, interval.0, interval.1) {
        DeploymentGate::NotEligible | DeploymentGate::NotDeployed => Decision::NoMatch,
        DeploymentGate::MissingDeployment => Decision::Unknown(UnknownReason::MissingDeployment),
        DeploymentGate::MissingInterval => {
            Decision::Unknown(UnknownReason::MissingObservationInterval)
        }
        DeploymentGate::InvalidInterval => {
            Decision::Unknown(UnknownReason::InvalidObservationInterval)
        }
        DeploymentGate::Ready => match id {
            PolicyId::UnreferencedEndpoint => endpoint_decision(evidence, charge),
            PolicyId::DisabledRegionRetainedAddress => address_decision(evidence, charge),
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == guidance_spec(evidence, decision),
))]
#[must_use]
pub const fn guidance(evidence: Evidence, decision: Decision) -> Guidance {
    match decision {
        Decision::Priced { .. } if evidence.protected => Guidance::BlockedByProtection,
        Decision::Priced { .. } if evidence.retention_required => Guidance::BlockedByRetention,
        Decision::Priced { .. } => Guidance::ReviewRemediation,
        Decision::Unpriced(_) => Guidance::NeedsPricing,
        Decision::BelowThreshold { .. } | Decision::NoMatch | Decision::Unknown(_) => {
            Guidance::None
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(id: PolicyId[@input_policy], kind: NetworkKind, evidence: Evidence[@input_protected, @input_retention_required], charge: ChargeEvidence) -> Assessment{result: result.policy_index == input_policy && result.evidence_protected == input_protected && result.evidence_retention_required == input_retention_required}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.id == id
    && result.kind == kind
    && result.evidence == evidence
    && result.charge == charge
    && result.decision == decision_spec(id, kind, evidence, charge)
    && result.guidance == guidance_spec(evidence, result.decision),
))]
#[must_use]
pub fn assess(
    id: PolicyId,
    kind: NetworkKind,
    evidence: Evidence,
    charge: ChargeEvidence,
) -> Assessment {
    let decision = decide(id, kind, evidence, charge);
    Assessment {
        id,
        kind,
        evidence,
        charge,
        decision,
        guidance: guidance(evidence, decision),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence() -> Evidence {
        Evidence {
            deployed: Some(true),
            interval: Some(Interval {
                start_hour: 100,
                end_hour: 820,
            }),
            dependency_scope: Some(DependencyScope::Complete {
                active_references: 0,
            }),
            region_enabled: Some(false),
            address_retained: Some(true),
            protected: false,
            retention_required: false,
        }
    }

    fn charge(amount_minor: Option<i128>) -> ChargeEvidence {
        ChargeEvidence {
            quantity_scaled: Some(i128::from(LOOKBACK_HOURS) * HOUR_SCALE),
            amount_minor,
            currency: if amount_minor.is_some() {
                Some(Currency::Usd)
            } else {
                None
            },
            source: if amount_minor.is_some() {
                Some(PriceSource::AwsPriceIndex)
            } else {
                None
            },
            provenance_present: amount_minor.is_some(),
            unpriced_reason: None,
        }
    }

    fn assess_with(id: PolicyId, evidence: Evidence, charge: ChargeEvidence) -> Assessment {
        assess(id, policy_kind(id), evidence, charge)
    }

    #[test]
    fn policy_ids_are_stable_and_distinct() {
        assert_eq!(
            PolicyId::UnreferencedEndpoint.as_str(),
            "wnetwork07.unreferenced_endpoint"
        );
        assert_eq!(
            PolicyId::DisabledRegionRetainedAddress.as_str(),
            "wnetwork07.disabled_region_retained_address"
        );
        assert_ne!(
            PolicyId::UnreferencedEndpoint.as_str(),
            PolicyId::DisabledRegionRetainedAddress.as_str()
        );
    }

    #[test]
    fn table_thresholds_are_exact_at_both_boundaries() {
        for policy in POLICIES {
            assert_eq!(policy.eligible_kind, policy_kind(policy.id));
            assert_eq!(policy.threshold_minor, threshold_for(policy.id));
            assert_eq!(policy.lookback_hours, LOOKBACK_HOURS);
            let below = assess_with(
                policy.id,
                evidence(),
                charge(Some(policy.threshold_minor - 1)),
            );
            assert_eq!(
                below.decision,
                Decision::BelowThreshold {
                    amount_minor: policy.threshold_minor - 1,
                }
            );
            let exact = assess_with(policy.id, evidence(), charge(Some(policy.threshold_minor)));
            assert_eq!(
                exact.decision,
                Decision::Priced {
                    amount_minor: policy.threshold_minor,
                }
            );
            assert_eq!(exact.savings_minor(), Some(policy.threshold_minor));
            let above = assess_with(
                policy.id,
                evidence(),
                charge(Some(policy.threshold_minor + 1)),
            );
            assert_eq!(
                above.decision,
                Decision::Priced {
                    amount_minor: policy.threshold_minor + 1,
                }
            );
        }
    }

    #[test]
    fn missing_and_invalid_evidence_never_becomes_a_price() {
        let id = PolicyId::UnreferencedEndpoint;
        let mut missing = evidence();
        missing.dependency_scope = None;
        assert_eq!(
            assess_with(id, missing, charge(Some(100))).decision,
            Decision::Unknown(UnknownReason::MissingDependencyScope)
        );
        let mut interval = evidence();
        interval.interval = Some(Interval {
            start_hour: 0,
            end_hour: 719,
        });
        assert_eq!(
            assess_with(id, interval, charge(Some(100))).decision,
            Decision::Unknown(UnknownReason::InvalidObservationInterval)
        );
        let mut quantity = charge(Some(100));
        quantity.quantity_scaled = Some(HOUR_SCALE);
        assert_eq!(
            assess_with(id, evidence(), quantity).decision,
            Decision::Unknown(UnknownReason::QuantityIntervalMismatch)
        );
        let mut provenance = charge(Some(100));
        provenance.provenance_present = false;
        assert_eq!(
            assess_with(id, evidence(), provenance).decision,
            Decision::Unknown(UnknownReason::MissingPriceProvenance)
        );
        assert_eq!(
            assess_with(id, evidence(), charge(None)).decision,
            Decision::Unknown(UnknownReason::MissingPrice)
        );
    }

    #[test]
    fn contradictory_charge_evidence_fails_closed() {
        let mut conflict = charge(Some(100));
        conflict.unpriced_reason = Some(UnpricedReason::RateUnavailable);
        let result = assess_with(PolicyId::UnreferencedEndpoint, evidence(), conflict);
        assert_eq!(
            result.decision,
            Decision::Unknown(UnknownReason::ConflictingEvidence)
        );
        assert_eq!(result.savings_minor(), None);
        assert_eq!(result.observed_charge_minor(), None);
    }

    #[test]
    fn matches_are_isolated_and_unpriced_is_explicit() {
        let endpoint = PolicyId::UnreferencedEndpoint;
        let mut active = evidence();
        active.dependency_scope = Some(DependencyScope::Complete {
            active_references: 1,
        });
        assert_eq!(
            assess_with(endpoint, active, charge(Some(100))).decision,
            Decision::NoMatch
        );
        assert_eq!(
            assess(
                endpoint,
                NetworkKind::PublicIpv4,
                evidence(),
                charge(Some(100))
            )
            .decision,
            Decision::NoMatch
        );

        let address = PolicyId::DisabledRegionRetainedAddress;
        let mut enabled = evidence();
        enabled.region_enabled = Some(true);
        assert_eq!(
            assess_with(address, enabled, charge(Some(200))).decision,
            Decision::NoMatch
        );
        let mut released = evidence();
        released.address_retained = Some(false);
        assert_eq!(
            assess_with(address, released, charge(Some(200))).decision,
            Decision::NoMatch
        );

        let mut unpriced = charge(None);
        unpriced.unpriced_reason = Some(UnpricedReason::AmbiguousRate);
        unpriced.provenance_present = false;
        let result = assess_with(address, evidence(), unpriced);
        assert_eq!(
            result.decision,
            Decision::Unpriced(UnpricedReason::AmbiguousRate)
        );
        assert_eq!(result.guidance, Guidance::NeedsPricing);
        assert_eq!(result.observed_charge_minor(), None);
        assert_eq!(result.savings_minor(), None);
    }

    #[test]
    fn every_required_evidence_field_fails_closed_when_removed() {
        let endpoint = PolicyId::UnreferencedEndpoint;
        let address = PolicyId::DisabledRegionRetainedAddress;
        let mut deployed = evidence();
        deployed.deployed = None;
        assert_eq!(
            assess_with(endpoint, deployed, charge(Some(100))).decision,
            Decision::Unknown(UnknownReason::MissingDeployment)
        );
        let mut interval = evidence();
        interval.interval = None;
        assert_eq!(
            assess_with(endpoint, interval, charge(Some(100))).decision,
            Decision::Unknown(UnknownReason::MissingObservationInterval)
        );
        let mut region = evidence();
        region.region_enabled = None;
        assert_eq!(
            assess_with(address, region, charge(Some(200))).decision,
            Decision::Unknown(UnknownReason::MissingRegionStatus)
        );
        let mut retained = evidence();
        retained.address_retained = None;
        assert_eq!(
            assess_with(address, retained, charge(Some(200))).decision,
            Decision::Unknown(UnknownReason::MissingRetentionEvidence)
        );
        let mut quantity = charge(Some(100));
        quantity.quantity_scaled = None;
        assert_eq!(
            assess_with(endpoint, evidence(), quantity).decision,
            Decision::Unknown(UnknownReason::MissingQuantity)
        );
        let mut currency = charge(Some(100));
        currency.currency = None;
        assert_eq!(
            assess_with(endpoint, evidence(), currency).decision,
            Decision::Unknown(UnknownReason::MissingPriceProvenance)
        );
        let mut source = charge(Some(100));
        source.source = None;
        assert_eq!(
            assess_with(endpoint, evidence(), source).decision,
            Decision::Unknown(UnknownReason::MissingPriceProvenance)
        );
        let mut negative_quantity = charge(Some(100));
        negative_quantity.quantity_scaled = Some(-1);
        assert_eq!(
            assess_with(endpoint, evidence(), negative_quantity).decision,
            Decision::Unknown(UnknownReason::InvalidQuantity)
        );
        assert_eq!(
            assess_with(endpoint, evidence(), charge(Some(-1))).decision,
            Decision::Unknown(UnknownReason::InvalidPrice)
        );
    }

    #[test]
    fn protection_and_retention_block_cleanup_not_measurement() {
        let id = PolicyId::DisabledRegionRetainedAddress;
        let mut protected = evidence();
        protected.protected = true;
        let result = assess_with(id, protected, charge(Some(200)));
        assert_eq!(result.decision, Decision::Priced { amount_minor: 200 });
        assert_eq!(result.guidance, Guidance::BlockedByProtection);
        assert_eq!(result.savings_minor(), Some(200));

        let mut retained = evidence();
        retained.retention_required = true;
        let next_result = assess_with(id, retained, charge(Some(201)));
        assert_eq!(next_result.guidance, Guidance::BlockedByRetention);
        assert_eq!(next_result.savings_minor(), Some(201));
    }
}
