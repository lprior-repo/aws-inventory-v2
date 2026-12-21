//! Balancing waste: unattached ELB target groups and unused EC2 capacity reservations.
//!
//! The pure core binds every decision to its subject, complete seven-day observation,
//! dependency scope, AWS source, unit, provenance and evidence reference. Unknown evidence is never zero.
//! The public consumer uses the production P01 pricer only after that core has proven
//! the quantity; a hygiene signal by itself never creates a billing claim.

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wbalancing03/flux_core.rs"]
mod balancing_kernel;
use balancing_kernel::{
    capacity_quantity_within, capacity_reservation_threshold_reached, interval_matches,
    scope_matches, target_group_quantity_within, target_group_threshold_reached,
    CAPACITY_RESERVATION_THRESHOLD, TARGET_GROUP_THRESHOLD,
};
pub use balancing_kernel::{LOOKBACK_MS, LOOKBACK_SCALED_HOURS, SCALE};
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_BATCH_INPUTS: usize = 64;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckId {
    UnattachedTargetGroup,
    UnusedCapacityReservation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResourceKind {
    TargetGroup,
    CapacityReservation,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AwsSource {
    Elbv2DescribeTargetGroups,
    Ec2DescribeCapacityReservations,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    TargetGroupHours,
    InstanceHours,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Provenance {
    AwsApi(u64),
    AwsPrice(u64),
    Estimated(u64),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Protection {
    None,
    DeleteProtection,
    RetentionLock,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Subject {
    pub kind: ResourceKind,
    pub id: u64,
    pub scope: u64,
    pub account: u64,
    pub resource: u64,
    pub region: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start_ms: u64,
    pub end_ms: u64,
    pub complete: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DependencyScope {
    pub scope: u64,
    pub complete: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstanceType {
    bytes: [u8; 32],
    length: u8,
}

pub(crate) const M5_LARGE_INSTANCE_TYPE: InstanceType = InstanceType {
    bytes: [
        b'm', b'5', b'.', b'l', b'a', b'r', b'g', b'e', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    length: 8,
};

pub(crate) const M7I_LARGE_INSTANCE_TYPE: InstanceType = InstanceType {
    bytes: [
        b'm', b'7', b'i', b'.', b'l', b'a', b'r', b'g', b'e', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ],
    length: 9,
};

impl InstanceType {
    pub fn parse(value: &str) -> Option<Self> {
        let length = u8::try_from(value.len()).ok()?;
        if value.is_empty()
            || value.len() > 32
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')
        {
            return None;
        }
        let mut bytes = [0; 32];
        for (destination, source) in bytes.iter_mut().zip(value.bytes()) {
            *destination = source;
        }
        Some(Self { bytes, length })
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes)
            .unwrap_or("")
            .trim_end_matches('\0')
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstancePlatform {
    Linux,
    Windows,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceTenancy {
    Shared,
    Dedicated,
    Host,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    TargetGroup {
        max_attachments: Option<u64>,
        unattached_hours: Option<i128>,
    },
    CapacityReservation {
        total_instances: Option<u16>,
        max_available_instances: Option<u16>,
        unused_instance_hours: Option<i128>,
        instance_type: Option<InstanceType>,
        platform: Option<InstancePlatform>,
        tenancy: Option<InstanceTenancy>,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub subject: Option<Subject>,
    pub interval: Option<Interval>,
    pub source: Option<AwsSource>,
    pub unit: Option<Unit>,
    pub provenance: Option<Provenance>,
    pub evidence_reference: [u8; 32],
    pub dependency_scope: Option<DependencyScope>,
    pub signal: Option<Signal>,
    pub protection: Protection,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub check: CheckId,
    pub evidence: Evidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub subject: Subject,
    pub interval: Interval,
    pub source: AwsSource,
    pub unit: Unit,
    pub provenance: Provenance,
    pub evidence_reference: [u8; 32],
    pub instance_type: Option<InstanceType>,
    pub platform: Option<InstancePlatform>,
    pub tenancy: Option<InstanceTenancy>,
    pub price_provenance: Provenance,
    pub quantity: i128,
    /// P01 scaled USD units (SCALE per USD), retained under the legacy field name.
    pub amount_minor: i128,
    pub currency: [u8; 3],
    pub rate_date: PriceDate,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricedComponent {
    pub quantity: i128,
    /// P01 scaled USD units (SCALE per USD), retained under the legacy field name.
    pub amount_minor: i128,
    pub currency: [u8; 3],
    pub rate_date: PriceDate,
    pub price_provenance: Provenance,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingSubject,
    MissingInterval,
    MissingSource,
    MissingUnit,
    MissingProvenance,
    MissingDependencyScope,
    MissingSignal,
    UnverifiedProvenance,
    IncompleteDependencyScope,
    DependencyScopeMismatch,
    IncompleteInterval,
    InvalidInterval,
    IntervalMismatch,
    InvalidQuantity,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    NotEligible,
    ActiveCounterexample,
    BelowThreshold,
    CredibleZero,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    MissingRate,
    MissingPriceProvenance,
    PriceEvidenceMismatch,
    WrongSku,
    PriceRegionMismatch,
    PriceSkuRegionMismatch,
    PriceCurrencyMismatch,
    PriceDateMismatch,
    PriceUnitMismatch,
    PriceRejected,
    InvalidAmount,
    CredibleZeroAmount,
    ProtectionActive,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Priced(PricedComponent),
    Unpriced(UnpricedReason),
    Unknown(UnknownReason),
    NoMatch(NoMatchReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReviewDeleteUnattachedTargetGroup,
    ReviewReleaseUnusedCapacity,
    Blocked(Protection),
    None,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub id: CheckId,
    pub subject: Option<Subject>,
    pub interval: Option<Interval>,
    pub source: Option<AwsSource>,
    pub unit: Option<Unit>,
    pub provenance: Option<Provenance>,
    pub evidence_reference: [u8; 32],
    pub decision: Decision,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: CheckId,
    pub kind: ResourceKind,
    pub source: AwsSource,
    pub unit: Unit,
    pub threshold: i128,
    pub lookback_ms: u64,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICIES: [Policy; 2] = [
    Policy {
        id: CheckId::UnattachedTargetGroup,
        kind: ResourceKind::TargetGroup,
        source: AwsSource::Elbv2DescribeTargetGroups,
        unit: Unit::TargetGroupHours,
        threshold: TARGET_GROUP_THRESHOLD,
        lookback_ms: LOOKBACK_MS,
        remediation: Remediation::ReviewDeleteUnattachedTargetGroup,
    },
    Policy {
        id: CheckId::UnusedCapacityReservation,
        kind: ResourceKind::CapacityReservation,
        source: AwsSource::Ec2DescribeCapacityReservations,
        unit: Unit::InstanceHours,
        threshold: CAPACITY_RESERVATION_THRESHOLD,
        lookback_ms: LOOKBACK_MS,
        remediation: Remediation::ReviewReleaseUnusedCapacity,
    },
];

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnattachedTargetGroup => "aiwbalancing03.unattached_target_group",
            Self::UnusedCapacityReservation => "aiwbalancing03.unused_capacity_reservation",
        }
    }

    pub const fn signal(self) -> &'static str {
        match self {
            Self::UnattachedTargetGroup => {
                "zero listener/rule attachments and metered unattached hours"
            }
            Self::UnusedCapacityReservation => {
                "available instances and metered unused instance-hours"
            }
        }
    }

    pub const fn exclusions(self) -> &'static str {
        match self {
            Self::UnattachedTargetGroup => {
                "attached targets, active counterexamples, delete protection and retention locks"
            }
            Self::UnusedCapacityReservation => {
                "fully utilized reservations, active counterexamples, delete protection and retention locks"
            }
        }
    }

    pub const fn remediation(self) -> &'static str {
        match self {
            Self::UnattachedTargetGroup => {
                "confirm zero listener/rule attachments, then review target-group deletion"
            }
            Self::UnusedCapacityReservation => {
                "confirm instance matches and retention, then review releasing unused capacity"
            }
        }
    }
}

impl AwsSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Elbv2DescribeTargetGroups => {
                "AWS ElasticLoadBalancingV2 DescribeTargetGroups/DescribeListeners/DescribeRules"
            }
            Self::Ec2DescribeCapacityReservations => {
                "AWS EC2 DescribeCapacityReservations/DescribeInstances"
            }
            Self::Other => "unsupported",
        }
    }
}

impl Unit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TargetGroupHours => "target-group-hours",
            Self::InstanceHours => "instance-hours",
            Self::Other => "unsupported",
        }
    }
}

impl Signal {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == signal_kind_spec(self)))]
    pub const fn kind(self) -> ResourceKind {
        match self {
            Self::TargetGroup { .. } => ResourceKind::TargetGroup,
            Self::CapacityReservation { .. } => ResourceKind::CapacityReservation,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(check)))]
pub const fn policy(check: CheckId) -> Policy {
    let [target_group, capacity_reservation] = POLICIES;
    match check {
        CheckId::UnattachedTargetGroup => target_group,
        CheckId::UnusedCapacityReservation => capacity_reservation,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Validated {
    request: Request,
    subject: Subject,
    interval: Interval,
    source: AwsSource,
    unit: Unit,
    provenance: Provenance,
    quantity: i128,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn signal_kind_spec(signal: Signal) -> ResourceKind {
        match signal {
            Signal::TargetGroup { .. } => ResourceKind::TargetGroup,
            Signal::CapacityReservation { .. } => ResourceKind::CapacityReservation,
        }
    }
    pub open spec fn policy_spec(check: CheckId) -> Policy {
        let scale: i128 = SCALE;
        match check {
            CheckId::UnattachedTargetGroup => Policy {
                id: CheckId::UnattachedTargetGroup,
                kind: ResourceKind::TargetGroup,
                source: AwsSource::Elbv2DescribeTargetGroups,
                unit: Unit::TargetGroupHours,
                threshold: TARGET_GROUP_THRESHOLD,
                lookback_ms: LOOKBACK_MS,
                remediation: Remediation::ReviewDeleteUnattachedTargetGroup,
            },
            CheckId::UnusedCapacityReservation => Policy {
                id: CheckId::UnusedCapacityReservation,
                kind: ResourceKind::CapacityReservation,
                source: AwsSource::Ec2DescribeCapacityReservations,
                unit: Unit::InstanceHours,
                threshold: CAPACITY_RESERVATION_THRESHOLD,
                lookback_ms: LOOKBACK_MS,
                remediation: Remediation::ReviewReleaseUnusedCapacity,
            },
        }
    }
    pub open spec fn evidence_provenance_valid_spec(provenance: Provenance) -> bool {
        match provenance {
            Provenance::AwsApi(observation) => observation > 0,
            _ => false,
        }
    }
    pub open spec fn price_provenance_valid_spec(provenance: Provenance) -> bool {
        match provenance {
            Provenance::AwsPrice(observation) => observation > 0,
            _ => false,
        }
    }
    pub open spec fn error_spec(request: Request, decision: Decision) -> Assessment {
        Assessment {
            id: request.check,
            subject: request.evidence.subject,
            interval: request.evidence.interval,
            source: request.evidence.source,
            unit: request.evidence.unit,
            provenance: request.evidence.provenance,
            evidence_reference: request.evidence.evidence_reference,
            decision,
            remediation: Remediation::None,
        }
    }
    pub open spec fn unknown_spec(request: Request, reason: UnknownReason) -> Assessment {
        error_spec(request, Decision::Unknown(reason))
    }
    pub open spec fn no_match_spec(request: Request, reason: NoMatchReason) -> Assessment {
        error_spec(request, Decision::NoMatch(reason))
    }
    pub(crate) open spec fn remediation_spec(validated: Validated) -> Remediation {
        match validated.request.evidence.protection {
            Protection::None => policy_spec(validated.request.check).remediation,
            protection => Remediation::Blocked(protection),
        }
    }
    pub(crate) open spec fn assessed_spec(validated: Validated, decision: Decision) -> Assessment {
        Assessment {
            id: policy_spec(validated.request.check).id,
            subject: Some(validated.subject),
            interval: Some(validated.interval),
            source: Some(validated.source),
            unit: Some(validated.unit),
            provenance: Some(validated.provenance),
            evidence_reference: validated.request.evidence.evidence_reference,
            decision,
            remediation: remediation_spec(validated),
        }
    }
    pub(crate) open spec fn unpriced_spec(validated: Validated, reason: UnpricedReason) -> Assessment {
        assessed_spec(validated, Decision::Unpriced(reason))
    }
    pub(crate) open spec fn validate_complete_spec(
        request: Request,
        subject: Subject,
        interval: Interval,
        source: AwsSource,
        unit: Unit,
        provenance: Provenance,
        dependency: DependencyScope,
        signal: Signal,
    ) -> Result<Validated, Assessment> {
        let policy = policy_spec(request.check);
        if subject.kind != policy.kind || source != policy.source || unit != policy.unit
            || signal_kind_spec(signal) != policy.kind {
            Err(no_match_spec(request, NoMatchReason::NotEligible))
        } else if !evidence_provenance_valid_spec(provenance) {
            Err(unknown_spec(request, UnknownReason::UnverifiedProvenance))
        } else if !dependency.complete {
            Err(unknown_spec(request, UnknownReason::IncompleteDependencyScope))
        } else if dependency.scope != subject.scope {
            Err(unknown_spec(request, UnknownReason::DependencyScopeMismatch))
        } else if !interval.complete {
            Err(unknown_spec(request, UnknownReason::IncompleteInterval))
        } else if interval.start_ms >= interval.end_ms {
            Err(unknown_spec(request, UnknownReason::InvalidInterval))
        } else if (interval.end_ms as int) - (interval.start_ms as int) != policy.lookback_ms as int {
            Err(unknown_spec(request, UnknownReason::IntervalMismatch))
        } else {
            match signal {
                Signal::TargetGroup { max_attachments, unattached_hours } => {
                    match (max_attachments, unattached_hours) {
                        (None, _) | (_, None) => Err(unknown_spec(request, UnknownReason::MissingSignal)),
                        (Some(attachments), Some(hours)) => {
                            if hours < 0 || hours > LOOKBACK_SCALED_HOURS {
                                Err(unknown_spec(request, UnknownReason::InvalidQuantity))
                            } else if attachments > 0 {
                                Err(no_match_spec(request, NoMatchReason::ActiveCounterexample))
                            } else if hours == 0 {
                                Err(no_match_spec(request, NoMatchReason::CredibleZero))
                            } else if hours <= 0 || hours < policy.threshold {
                                Err(no_match_spec(request, NoMatchReason::BelowThreshold))
                            } else {
                                Ok(Validated { request, subject, interval, source, unit, provenance, quantity: hours })
                            }
                        }
                    }
                }
                Signal::CapacityReservation {
                    total_instances,
                    max_available_instances,
                    unused_instance_hours,
                    instance_type,
                    platform,
                    tenancy,
                } => {
                    match (
                        total_instances,
                        max_available_instances,
                        unused_instance_hours,
                        instance_type,
                        platform,
                        tenancy,
                    ) {
                        (None, ..) | (_, None, ..) | (_, _, None, ..)
                        | (_, _, _, None, ..) | (_, _, _, _, None, _)
                        | (_, _, _, _, _, None) => {
                            Err(unknown_spec(request, UnknownReason::MissingSignal))
                        }
                        (Some(total), Some(available), Some(hours), Some(_), Some(_), Some(_)) => {
                            let maximum = (available as i128) * LOOKBACK_SCALED_HOURS;
                            if total == 0 || available > total || hours < 0 {
                                Err(unknown_spec(request, UnknownReason::InvalidQuantity))
                            } else if (available == 0) != (hours == 0) {
                                Err(unknown_spec(request, UnknownReason::ConflictingEvidence))
                            } else if hours > maximum {
                                Err(unknown_spec(request, UnknownReason::InvalidQuantity))
                            } else if available == 0 {
                                Err(no_match_spec(request, NoMatchReason::ActiveCounterexample))
                            } else if hours <= 0 || hours < policy.threshold {
                                Err(no_match_spec(request, NoMatchReason::BelowThreshold))
                            } else {
                                Ok(Validated { request, subject, interval, source, unit, provenance, quantity: hours })
                            }
                        }
                    }
                }
            }
        }
    }
    pub(crate) open spec fn validate_spec(request: Request) -> Result<Validated, Assessment> {
        let evidence = request.evidence;
        match (evidence.subject, evidence.interval, evidence.source, evidence.unit,
            evidence.provenance, evidence.dependency_scope, evidence.signal) {
            (None, ..) => Err(unknown_spec(request, UnknownReason::MissingSubject)),
            (Some(_), None, ..) => Err(unknown_spec(request, UnknownReason::MissingInterval)),
            (Some(_), Some(_), None, ..) => Err(unknown_spec(request, UnknownReason::MissingSource)),
            (Some(_), Some(_), Some(_), None, ..) => Err(unknown_spec(request, UnknownReason::MissingUnit)),
            (Some(_), Some(_), Some(_), Some(_), None, ..) => Err(unknown_spec(request, UnknownReason::MissingProvenance)),
            (Some(_), Some(_), Some(_), Some(_), Some(_), None, ..) => Err(unknown_spec(request, UnknownReason::MissingDependencyScope)),
            (Some(_), Some(_), Some(_), Some(_), Some(_), Some(_), None) => Err(unknown_spec(request, UnknownReason::MissingSignal)),
            (Some(subject), Some(interval), Some(source), Some(unit), Some(provenance), Some(dependency), Some(signal)) =>
                validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal),
        }
    }
    pub(crate) open spec fn quote_bindings_match_spec(validated: Validated, quote: Quote) -> bool {
        quote.subject == validated.subject && quote.interval == validated.interval
            && quote.source == validated.source && quote.unit == validated.unit
            && quote.provenance == validated.provenance
            && quote.evidence_reference == validated.request.evidence.evidence_reference
            && quote.instance_type == match validated.request.evidence.signal {
                Some(Signal::CapacityReservation { instance_type, .. }) => instance_type,
                _ => None,
            }
            && quote.platform == match validated.request.evidence.signal {
                Some(Signal::CapacityReservation { platform, .. }) => platform,
                _ => None,
            }
            && quote.tenancy == match validated.request.evidence.signal {
                Some(Signal::CapacityReservation { tenancy, .. }) => tenancy,
                _ => None,
            }
            && quote.quantity == validated.quantity
    }
    pub(crate) open spec fn decide_spec(validated: Validated, quote: Option<Quote>) -> Assessment {
        if validated.request.evidence.protection != Protection::None {
            unpriced_spec(validated, UnpricedReason::ProtectionActive)
        } else {
            match quote {
                None => unpriced_spec(validated, UnpricedReason::MissingRate),
                Some(quote) => {
                    if !price_provenance_valid_spec(quote.price_provenance) {
                        unpriced_spec(validated, UnpricedReason::MissingPriceProvenance)
                    } else if !quote_bindings_match_spec(validated, quote) {
                        unpriced_spec(validated, UnpricedReason::PriceEvidenceMismatch)
                    } else if quote.amount_minor < 0 {
                        unpriced_spec(validated, UnpricedReason::InvalidAmount)
                    } else if quote.amount_minor == 0 {
                        unpriced_spec(validated, UnpricedReason::CredibleZeroAmount)
                    } else {
                        assessed_spec(validated, Decision::Priced(PricedComponent {
                            quantity: quote.quantity,
                            amount_minor: quote.amount_minor,
                            currency: quote.currency,
                            rate_date: quote.rate_date,
                            price_provenance: quote.price_provenance,
                        }))
                    }
                }
            }
        }
    }
    pub open spec fn evaluate_spec(request: Request, quote: Option<Quote>) -> Assessment {
        match validate_spec(request) {
            Ok(validated) => decide_spec(validated, quote),
            Err(assessment) => assessment,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evidence_provenance_valid_spec(provenance)))]
fn evidence_provenance_valid(provenance: Provenance) -> bool {
    match provenance {
        Provenance::AwsApi(observation) => observation > 0,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_provenance_valid_spec(provenance)))]
fn price_provenance_valid(provenance: Provenance) -> bool {
    match provenance {
        Provenance::AwsPrice(observation) => observation > 0,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == error_spec(request, decision)))]
fn error_assessment(request: Request, decision: Decision) -> Assessment {
    Assessment {
        id: request.check,
        subject: request.evidence.subject,
        interval: request.evidence.interval,
        source: request.evidence.source,
        unit: request.evidence.unit,
        provenance: request.evidence.provenance,
        evidence_reference: request.evidence.evidence_reference,
        decision,
        remediation: Remediation::None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == unknown_spec(request, reason)))]
fn unknown(request: Request, reason: UnknownReason) -> Assessment {
    error_assessment(request, Decision::Unknown(reason))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == no_match_spec(request, reason)))]
fn no_match(request: Request, reason: NoMatchReason) -> Assessment {
    error_assessment(request, Decision::NoMatch(reason))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == remediation_spec(*validated)))]
fn remediation_for(validated: &Validated) -> Remediation {
    match validated.request.evidence.protection {
        Protection::None => policy(validated.request.check).remediation,
        protection => Remediation::Blocked(protection),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == assessed_spec(*validated, decision)))]
fn assessed(validated: &Validated, decision: Decision) -> Assessment {
    Assessment {
        id: policy(validated.request.check).id,
        subject: Some(validated.subject),
        interval: Some(validated.interval),
        source: Some(validated.source),
        unit: Some(validated.unit),
        provenance: Some(validated.provenance),
        evidence_reference: validated.request.evidence.evidence_reference,
        decision,
        remediation: remediation_for(validated),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == unpriced_spec(*validated, reason)))]
fn unpriced(validated: &Validated, reason: UnpricedReason) -> Assessment {
    assessed(validated, Decision::Unpriced(reason))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)))]
#[allow(clippy::too_many_arguments)]
fn validate_complete(
    request: Request,
    subject: Subject,
    interval: Interval,
    source: AwsSource,
    unit: Unit,
    provenance: Provenance,
    dependency: DependencyScope,
    signal: Signal,
) -> Result<Validated, Assessment> {
    let policy = policy(request.check);
    // Required signal measurements are handled below as Unknown::MissingSignal, not as a policy mismatch.
    let inputs_admitted = match request.check {
        CheckId::UnattachedTargetGroup => balancing_kernel::target_group_inputs_admitted(
            subject.kind == policy.kind,
            source == policy.source,
            unit == policy.unit,
            signal.kind() == policy.kind,
        ),
        CheckId::UnusedCapacityReservation => {
            balancing_kernel::capacity_reservation_inputs_admitted(
                subject.kind == policy.kind,
                source == policy.source,
                unit == policy.unit,
                signal.kind() == policy.kind,
            )
        }
    };
    if !inputs_admitted {
        return Err(no_match(request, NoMatchReason::NotEligible));
    }
    if !evidence_provenance_valid(provenance) {
        return Err(unknown(request, UnknownReason::UnverifiedProvenance));
    }
    if !dependency.complete {
        return Err(unknown(request, UnknownReason::IncompleteDependencyScope));
    }
    if !scope_matches(dependency.complete, dependency.scope, subject.scope) {
        return Err(unknown(request, UnknownReason::DependencyScopeMismatch));
    }
    if !interval.complete {
        return Err(unknown(request, UnknownReason::IncompleteInterval));
    }
    if interval.start_ms >= interval.end_ms {
        return Err(unknown(request, UnknownReason::InvalidInterval));
    }
    if !interval_matches(
        interval.complete,
        interval.start_ms,
        interval.end_ms,
        policy.lookback_ms,
    ) {
        return Err(unknown(request, UnknownReason::IntervalMismatch));
    }
    let quantity = match signal {
        Signal::TargetGroup {
            max_attachments,
            unattached_hours,
        } => {
            if !balancing_kernel::target_group_measurements_present(
                max_attachments.is_some(),
                unattached_hours.is_some(),
            ) {
                return Err(unknown(request, UnknownReason::MissingSignal));
            }
            let (Some(attachments), Some(hours)) = (max_attachments, unattached_hours) else {
                return Err(unknown(request, UnknownReason::MissingSignal));
            };
            if !target_group_quantity_within(hours) {
                return Err(unknown(request, UnknownReason::InvalidQuantity));
            }
            if !balancing_kernel::target_group_is_unattached(attachments) {
                return Err(no_match(request, NoMatchReason::ActiveCounterexample));
            }
            if hours == 0 {
                return Err(no_match(request, NoMatchReason::CredibleZero));
            }
            hours
        }
        Signal::CapacityReservation {
            total_instances,
            max_available_instances,
            unused_instance_hours,
            instance_type,
            platform,
            tenancy,
        } => {
            if !balancing_kernel::capacity_reservation_measurements_present(
                total_instances.is_some(),
                max_available_instances.is_some(),
                unused_instance_hours.is_some(),
                instance_type.is_some(),
                platform.is_some(),
                tenancy.is_some(),
            ) {
                return Err(unknown(request, UnknownReason::MissingSignal));
            }
            let (Some(total), Some(available), Some(hours), Some(_), Some(_), Some(_)) = (
                total_instances,
                max_available_instances,
                unused_instance_hours,
                instance_type,
                platform,
                tenancy,
            ) else {
                return Err(unknown(request, UnknownReason::MissingSignal));
            };
            if !balancing_kernel::capacity_reservation_counts_valid(total, available) || hours < 0 {
                return Err(unknown(request, UnknownReason::InvalidQuantity));
            }
            if !balancing_kernel::capacity_reservation_counts_agree(available, hours) {
                return Err(unknown(request, UnknownReason::ConflictingEvidence));
            }
            if !capacity_quantity_within(hours, available) {
                return Err(unknown(request, UnknownReason::InvalidQuantity));
            }
            if !balancing_kernel::capacity_reservation_is_idle(available, hours) {
                return Err(no_match(request, NoMatchReason::ActiveCounterexample));
            }
            hours
        }
    };
    let threshold_reached = match request.check {
        CheckId::UnattachedTargetGroup => target_group_threshold_reached(quantity),
        CheckId::UnusedCapacityReservation => capacity_reservation_threshold_reached(quantity),
    };
    if !threshold_reached {
        return Err(no_match(request, NoMatchReason::BelowThreshold));
    }
    Ok(Validated {
        request,
        subject,
        interval,
        source,
        unit,
        provenance,
        quantity,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == validate_spec(request)))]
fn validate(request: Request) -> Result<Validated, Assessment> {
    let evidence = request.evidence;
    match (
        evidence.subject,
        evidence.interval,
        evidence.source,
        evidence.unit,
        evidence.provenance,
        evidence.dependency_scope,
        evidence.signal,
    ) {
        (None, ..) => Err(unknown(request, UnknownReason::MissingSubject)),
        (Some(_), None, ..) => Err(unknown(request, UnknownReason::MissingInterval)),
        (Some(_), Some(_), None, ..) => Err(unknown(request, UnknownReason::MissingSource)),
        (Some(_), Some(_), Some(_), None, ..) => Err(unknown(request, UnknownReason::MissingUnit)),
        (Some(_), Some(_), Some(_), Some(_), None, ..) => {
            Err(unknown(request, UnknownReason::MissingProvenance))
        }
        (Some(_), Some(_), Some(_), Some(_), Some(_), None, ..) => {
            Err(unknown(request, UnknownReason::MissingDependencyScope))
        }
        (Some(_), Some(_), Some(_), Some(_), Some(_), Some(_), None) => {
            Err(unknown(request, UnknownReason::MissingSignal))
        }
        (
            Some(subject),
            Some(interval),
            Some(source),
            Some(unit),
            Some(provenance),
            Some(dependency),
            Some(signal),
        ) => validate_complete(
            request, subject, interval, source, unit, provenance, dependency, signal,
        ),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_bindings_match_spec(*validated, quote)))]
fn quote_bindings_match(validated: &Validated, quote: Quote) -> bool {
    quote.subject == validated.subject
        && quote.interval == validated.interval
        && quote.source == validated.source
        && quote.unit == validated.unit
        && quote.provenance == validated.provenance
        && quote.evidence_reference == validated.request.evidence.evidence_reference
        && quote.instance_type
            == match validated.request.evidence.signal {
                Some(Signal::CapacityReservation { instance_type, .. }) => instance_type,
                _ => None,
            }
        && quote.platform
            == match validated.request.evidence.signal {
                Some(Signal::CapacityReservation { platform, .. }) => platform,
                _ => None,
            }
        && quote.tenancy
            == match validated.request.evidence.signal {
                Some(Signal::CapacityReservation { tenancy, .. }) => tenancy,
                _ => None,
            }
        && quote.quantity == validated.quantity
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decide_spec(validated, quote)))]
fn decide(validated: Validated, quote: Option<Quote>) -> Assessment {
    if validated.request.evidence.protection != Protection::None {
        return unpriced(&validated, UnpricedReason::ProtectionActive);
    }
    let Some(quote) = quote else {
        return unpriced(&validated, UnpricedReason::MissingRate);
    };
    if !price_provenance_valid(quote.price_provenance) {
        return unpriced(&validated, UnpricedReason::MissingPriceProvenance);
    }
    if !quote_bindings_match(&validated, quote) {
        return unpriced(&validated, UnpricedReason::PriceEvidenceMismatch);
    }
    if quote.amount_minor < 0 {
        return unpriced(&validated, UnpricedReason::InvalidAmount);
    }
    if quote.amount_minor == 0 {
        return unpriced(&validated, UnpricedReason::CredibleZeroAmount);
    }
    assessed(
        &validated,
        Decision::Priced(PricedComponent {
            quantity: quote.quantity,
            amount_minor: quote.amount_minor,
            currency: quote.currency,
            rate_date: quote.rate_date,
            price_provenance: quote.price_provenance,
        }),
    )
}

/// Evaluate one request without I/O. The same exec core is used by Rust and Verus.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evaluate_spec(request, quote)))]
pub fn evaluate(request: Request, quote: Option<Quote>) -> Assessment {
    match validate(request) {
        Ok(validated) => decide(validated, quote),
        Err(assessment) => assessment,
    }
}

#[cfg(not(inventory_verus))]
mod production;
#[cfg(not(inventory_verus))]
pub use production::*;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BatchError {
    #[error("request and price counts differ")]
    LengthMismatch,
    #[error("batch exceeds {MAX_BATCH_INPUTS} inputs")]
    TooManyInputs,
    #[error("conflicting evidence for {check:?} subject {subject:?}")]
    ConflictingEvidence {
        check: CheckId,
        subject: Option<Subject>,
    },
    #[error("assessment batch allocation failed")]
    AllocationFailed,
}

/// Canonical public batch consumer: exact duplicates collapse, distinct subjects are
/// sorted, and any conflict rejects the whole batch rather than publishing a prefix.
#[cfg(not(inventory_verus))]
pub fn consume_batch(
    requests: &[Request],
    prices: &[Option<ProductionPrice>],
) -> Result<Vec<Assessment>, BatchError> {
    if requests.len() != prices.len() {
        return Err(BatchError::LengthMismatch);
    }
    if requests.len() > MAX_BATCH_INPUTS {
        return Err(BatchError::TooManyInputs);
    }
    let mut rows = Vec::new();
    rows.try_reserve_exact(requests.len())
        .map_err(|_| BatchError::AllocationFailed)?;
    for (request, price) in requests.iter().zip(prices) {
        rows.push(consume(*request, *price));
    }
    rows.sort_by_key(|row| {
        (
            row.id,
            row.subject.map(|subject| subject.kind),
            row.subject.map(|subject| subject.scope),
            row.subject.map(|subject| subject.id),
            row.subject.map(|subject| subject.account),
            row.subject.map(|subject| subject.resource),
            row.subject.map(|subject| subject.region),
        )
    });
    let mut write = 0;
    for read in 0..rows.len() {
        let current = rows[read];
        if write > 0 {
            let previous = rows[write - 1];
            if previous.id == current.id && previous.subject == current.subject {
                if previous != current {
                    return Err(BatchError::ConflictingEvidence {
                        check: current.id,
                        subject: current.subject,
                    });
                }
                continue;
            }
        }
        rows[write] = current;
        write += 1;
    }
    rows.truncate(write);
    Ok(rows)
}

#[cfg(test)]
mod tests;
