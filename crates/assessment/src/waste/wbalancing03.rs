#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[path = "wbalancing03/flux_core.rs"]
mod balancing_kernel;
pub use balancing_kernel::{
    CAPACITY_RESERVATION_THRESHOLD, LOOKBACK_MS, LOOKBACK_SCALED_HOURS, SCALE,
    TARGET_GROUP_THRESHOLD, capacity_maximum,
};
use balancing_kernel::{
    capacity_quantity_within, capacity_reservation_counts_agree, capacity_reservation_counts_valid,
    capacity_reservation_inputs_admitted, capacity_reservation_is_idle,
    capacity_reservation_measurements_present, capacity_reservation_threshold_reached,
    interval_fresh, interval_matches, scope_matches, target_group_inputs_admitted,
    target_group_is_unattached, target_group_measurements_present, target_group_quantity_within,
    target_group_threshold_reached,
};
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
    pub(crate) bytes: [u8; 32],
    pub(crate) length: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn m5_large_instance_type() -> InstanceType {
    InstanceType {
        bytes: [
            b'm', b'5', b'.', b'l', b'a', b'r', b'g', b'e', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        length: 8,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn m7i_large_instance_type() -> InstanceType {
    InstanceType {
        bytes: [
            b'm', b'7', b'i', b'.', b'l', b'a', b'r', b'g', b'e', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        length: 9,
    }
}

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
    pub amount_minor: i128,
    pub currency: [u8; 3],
    pub rate_date: PriceDate,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricedComponent {
    pub quantity: i128,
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
    StaleInterval,
    InvalidQuantity,
    ConflictingEvidence,
    MissingReferenceClosure,
    MissingReservationBillingEvidence,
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
            Self::UnattachedTargetGroup => "balancing.unattached_target_group",
            Self::UnusedCapacityReservation => "balancing.unused_capacity_reservation",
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
                "health-check-only listeners, shared routing, service references, active attachments, delete protection and retention locks"
            }
            Self::UnusedCapacityReservation => {
                "attached eligible targets, availability reserve, active counterexamples, delete protection and retention locks"
            }
        }
    }

    pub const fn remediation(self) -> &'static str {
        match self {
            Self::UnattachedTargetGroup => {
                "confirm listener/rule/ASG reference closure and health-check/shared-routing exclusions, then review target-group cleanup"
            }
            Self::UnusedCapacityReservation => {
                "confirm no attached eligible target and no availability-reserve role, then review ELB reservation billing and capacity release"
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
pub struct Validated {
    pub request: Request,
    pub subject: Subject,
    pub interval: Interval,
    pub source: AwsSource,
    pub unit: Unit,
    pub provenance: Provenance,
    pub evidence_reference: [u8; 32],
    pub quantity: i128,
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
    pub open spec fn remediation_spec(validated: Validated) -> Remediation {
        match validated.request.evidence.protection {
            Protection::None => policy_spec(validated.request.check).remediation,
            protection => Remediation::Blocked(protection),
        }
    }
    pub open spec fn assessed_spec(validated: Validated, decision: Decision) -> Assessment {
        Assessment {
            id: policy_spec(validated.request.check).id,
            subject: Some(validated.subject),
            interval: Some(validated.interval),
            source: Some(validated.source),
            unit: Some(validated.unit),
            provenance: Some(validated.provenance),
            evidence_reference: validated.evidence_reference,
            decision,
            remediation: remediation_spec(validated),
        }
    }
    pub open spec fn unpriced_spec(validated: Validated, reason: UnpricedReason) -> Assessment {
        assessed_spec(validated, Decision::Unpriced(reason))
    }
    pub open spec fn validate_complete_spec(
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
        } else if interval.end_ms - interval.start_ms != policy.lookback_ms {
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
                            } else if hours < policy.threshold {
                                Err(no_match_spec(request, NoMatchReason::BelowThreshold))
                            } else {
                                Ok(Validated { request, subject, interval, source, unit, provenance, evidence_reference: request.evidence.evidence_reference, quantity: hours })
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
                            let maximum = LOOKBACK_SCALED_HOURS * available as int;
                            if total == 0 || available > total {
                                Err(unknown_spec(request, UnknownReason::InvalidQuantity))
                            } else if hours < 0 {
                                Err(unknown_spec(request, UnknownReason::InvalidQuantity))
                            } else if (available == 0) != (hours == 0) {
                                Err(unknown_spec(request, UnknownReason::ConflictingEvidence))
                            } else if hours > maximum {
                                Err(unknown_spec(request, UnknownReason::InvalidQuantity))
                            } else if available == 0 {
                                Err(no_match_spec(request, NoMatchReason::ActiveCounterexample))
                            } else if hours < policy.threshold {
                                Err(no_match_spec(request, NoMatchReason::BelowThreshold))
                            } else {
                                Ok(Validated { request, subject, interval, source, unit, provenance, evidence_reference: request.evidence.evidence_reference, quantity: hours })
                            }
                        }
                    }
                }
            }
        }
    }
    pub open spec fn validate_spec(request: Request) -> Result<Validated, Assessment> {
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
    pub open spec fn quote_bindings_match_spec(validated: Validated, quote: Quote) -> bool {
        quote.subject == validated.subject && quote.interval == validated.interval
            && quote.source == validated.source && quote.unit == validated.unit
            && quote.provenance == validated.provenance
            && quote.evidence_reference == validated.evidence_reference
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
    pub open spec fn decide_spec(validated: Validated, quote: Option<Quote>) -> Assessment {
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
    pub open spec fn interval_fresh_spec(start_ms: u64, end_ms: u64, now_ms: u64) -> bool {
        end_ms >= start_ms && end_ms <= now_ms && now_ms - end_ms <= LOOKBACK_MS
    }
    pub open spec fn decide_at_spec(validated: Validated, quote: Option<Quote>, now_ms: u64) -> Assessment {
        if interval_fresh_spec(validated.interval.start_ms, validated.interval.end_ms, now_ms) {
            decide_spec(validated, quote)
        } else {
            unknown_spec(validated.request, UnknownReason::StaleInterval)
        }
    }
    pub open spec fn evaluate_at_spec(request: Request, quote: Option<Quote>, now_ms: u64) -> Assessment {
        match validate_spec(request) {
            Ok(validated) => decide_at_spec(validated, quote, now_ms),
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(assessed_spec);
        reveal(remediation_spec);
        reveal(policy_spec);
    }

    Assessment {
        id: policy(validated.request.check).id,
        subject: Some(validated.subject),
        interval: Some(validated.interval),
        source: Some(validated.source),
        unit: Some(validated.unit),
        provenance: Some(validated.provenance),
        evidence_reference: validated.evidence_reference,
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
#[cfg_attr(inventory_verus, verus_spec(result => requires
    request.evidence.subject == Some(subject),
    request.evidence.interval == Some(interval),
    request.evidence.source == Some(source),
    request.evidence.unit == Some(unit),
    request.evidence.provenance == Some(provenance),
    request.evidence.dependency_scope == Some(dependency),
    request.evidence.signal == Some(signal),
    ensures result == validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
))]
#[allow(clippy::too_many_arguments)]
#[allow(clippy::result_large_err)]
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(validate_spec);
        reveal(validate_complete_spec);
        reveal(policy_spec);
        reveal(signal_kind_spec);
        reveal(evidence_provenance_valid_spec);
        reveal(unknown_spec);
        reveal(no_match_spec);
        reveal(error_spec);
    }
    let policy = policy(request.check);
    let signal_kind = signal.kind();
    #[cfg(inventory_verus)]
    proof! {
        assert(policy == policy_spec(request.check));
        assert(signal_kind == signal_kind_spec(signal));
    }
    let kind_matches = subject.kind == policy.kind;
    let source_matches = source == policy.source;
    let unit_matches = unit == policy.unit;
    let signal_matches = signal_kind == policy.kind;
    let inputs_admitted = match request.check {
        CheckId::UnattachedTargetGroup => {
            target_group_inputs_admitted(kind_matches, source_matches, unit_matches, signal_matches)
        }
        CheckId::UnusedCapacityReservation => capacity_reservation_inputs_admitted(
            kind_matches,
            source_matches,
            unit_matches,
            signal_matches,
        ),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(inputs_admitted == (kind_matches && source_matches && unit_matches && signal_matches));
    }
    if !inputs_admitted {
        #[cfg(inventory_verus)]
        proof! {
            reveal(validate_complete_spec);
            reveal(policy_spec);
            reveal(signal_kind_spec);
            assert(!inputs_admitted);
            assert(!(kind_matches && source_matches && unit_matches && signal_matches));
            assert(kind_matches == (subject.kind == policy_spec(request.check).kind));
            assert(source_matches == (source == policy_spec(request.check).source));
            assert(unit_matches == (unit == policy_spec(request.check).unit));
            assert(signal_matches == (signal_kind_spec(signal) == policy_spec(request.check).kind));
            assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                == Err(no_match_spec(request, NoMatchReason::NotEligible)));
        }
        return Err(no_match(request, NoMatchReason::NotEligible));
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(policy_spec);
        reveal(signal_kind_spec);
        assert(kind_matches);
        assert(source_matches);
        assert(unit_matches);
        assert(signal_matches);
        assert(subject.kind == policy_spec(request.check).kind);
        assert(source == policy_spec(request.check).source);
        assert(unit == policy_spec(request.check).unit);
        assert(signal_kind_spec(signal) == policy_spec(request.check).kind);
        assert(inputs_admitted);
    }
    let provenance_valid = evidence_provenance_valid(provenance);
    #[cfg(inventory_verus)]
    proof! {
        assert(provenance_valid == evidence_provenance_valid_spec(provenance));
    }
    if !provenance_valid {
        #[cfg(inventory_verus)]
        proof! {
            reveal(validate_complete_spec);
            assert(inputs_admitted);
            assert(kind_matches && source_matches && unit_matches && signal_matches);
            assert(subject.kind == policy_spec(request.check).kind);
            assert(source == policy_spec(request.check).source);
            assert(unit == policy_spec(request.check).unit);
            assert(signal_kind_spec(signal) == policy_spec(request.check).kind);
            assert(!evidence_provenance_valid_spec(provenance));
            assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                == Err(unknown_spec(request, UnknownReason::UnverifiedProvenance)));
        }
        return Err(unknown(request, UnknownReason::UnverifiedProvenance));
    }
    #[cfg(inventory_verus)]
    proof! { reveal(evidence_provenance_valid_spec); }
    if !dependency.complete {
        #[cfg(inventory_verus)]
        proof! {
            reveal(validate_complete_spec);
            assert(inputs_admitted);
            assert(kind_matches && source_matches && unit_matches && signal_matches);
            assert(subject.kind == policy_spec(request.check).kind);
            assert(source == policy_spec(request.check).source);
            assert(unit == policy_spec(request.check).unit);
            assert(signal_kind_spec(signal) == policy_spec(request.check).kind);
            assert(evidence_provenance_valid_spec(provenance));
            assert(!dependency.complete);
            assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                == Err(unknown_spec(request, UnknownReason::IncompleteDependencyScope)));
        }
        return Err(unknown(request, UnknownReason::IncompleteDependencyScope));
    }
    let dependency_matches = scope_matches(dependency.complete, dependency.scope, subject.scope);
    #[cfg(inventory_verus)]
    proof! {
        assert(dependency_matches == (dependency.complete && dependency.scope == subject.scope));
    }
    if !dependency_matches {
        #[cfg(inventory_verus)]
        proof! {
            reveal(validate_complete_spec);
            assert(inputs_admitted);
            assert(kind_matches && source_matches && unit_matches && signal_matches);
            assert(evidence_provenance_valid_spec(provenance));
            assert(dependency.complete);
            assert(dependency.scope != subject.scope);
            assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                == Err(unknown_spec(request, UnknownReason::DependencyScopeMismatch)));
        }
        return Err(unknown(request, UnknownReason::DependencyScopeMismatch));
    }
    if !interval.complete {
        #[cfg(inventory_verus)]
        proof! {
            reveal(validate_complete_spec);
            assert(inputs_admitted);
            assert(kind_matches && source_matches && unit_matches && signal_matches);
            assert(evidence_provenance_valid_spec(provenance));
            assert(dependency.complete);
            assert(dependency.scope == subject.scope);
            assert(!interval.complete);
            assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                == Err(unknown_spec(request, UnknownReason::IncompleteInterval)));
        }
        return Err(unknown(request, UnknownReason::IncompleteInterval));
    }
    if interval.start_ms >= interval.end_ms {
        #[cfg(inventory_verus)]
        proof! {
            reveal(validate_complete_spec);
            assert(interval.start_ms >= interval.end_ms);
            assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                == Err(unknown_spec(request, UnknownReason::InvalidInterval)));
        }
        return Err(unknown(request, UnknownReason::InvalidInterval));
    }
    let interval_matches_policy = interval_matches(
        interval.complete,
        interval.start_ms,
        interval.end_ms,
        policy.lookback_ms,
    );
    #[cfg(inventory_verus)]
    proof! {
        assert(interval_matches_policy == (interval.complete
            && interval.start_ms < interval.end_ms
            && interval.end_ms - interval.start_ms == policy.lookback_ms));
    }
    if !interval_matches_policy {
        #[cfg(inventory_verus)]
        proof! {
            reveal(validate_complete_spec);
            reveal(policy_spec);
            assert(interval.end_ms - interval.start_ms != policy.lookback_ms);
            assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                == Err(unknown_spec(request, UnknownReason::IntervalMismatch)));
        }
        return Err(unknown(request, UnknownReason::IntervalMismatch));
    }
    let quantity = match signal {
        Signal::TargetGroup {
            max_attachments,
            unattached_hours,
        } => {
            let measurements_present = target_group_measurements_present(
                max_attachments.is_some(),
                unattached_hours.is_some(),
            );
            #[cfg(inventory_verus)]
            proof! {
                assert(measurements_present == (max_attachments.is_some() && unattached_hours.is_some()));
            }
            if !measurements_present {
                return Err(unknown(request, UnknownReason::MissingSignal));
            }
            let (Some(attachments), Some(hours)) = (max_attachments, unattached_hours) else {
                return Err(unknown(request, UnknownReason::MissingSignal));
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(max_attachments == Some(attachments));
                assert(unattached_hours == Some(hours));
            }
            let quantity_valid = target_group_quantity_within(hours);
            #[cfg(inventory_verus)]
            proof! { assert(quantity_valid == (hours >= 0 && hours <= LOOKBACK_SCALED_HOURS)); }
            if !quantity_valid {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(validate_complete_spec);
                    assert(hours < 0 || hours > LOOKBACK_SCALED_HOURS);
                    assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                        == Err(unknown_spec(request, UnknownReason::InvalidQuantity)));
                }
                return Err(unknown(request, UnknownReason::InvalidQuantity));
            }
            let unattached = target_group_is_unattached(attachments);
            #[cfg(inventory_verus)]
            proof! { assert(unattached == (attachments == 0)); }
            if !unattached {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(validate_complete_spec);
                    assert(attachments > 0);
                    reveal(policy_spec);
                    reveal(signal_kind_spec);
                    assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, Signal::TargetGroup { max_attachments, unattached_hours })
                        == Err(no_match_spec(request, NoMatchReason::ActiveCounterexample)));
                }
                return Err(no_match(request, NoMatchReason::ActiveCounterexample));
            }
            if hours <= 0 {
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
            let measurements_present = capacity_reservation_measurements_present(
                total_instances.is_some(),
                max_available_instances.is_some(),
                unused_instance_hours.is_some(),
                instance_type.is_some(),
                platform.is_some(),
                tenancy.is_some(),
            );
            #[cfg(inventory_verus)]
            proof! {
                assert(measurements_present == (total_instances.is_some()
                    && max_available_instances.is_some()
                    && unused_instance_hours.is_some()
                    && instance_type.is_some()
                    && platform.is_some()
                    && tenancy.is_some()));
            }
            if !measurements_present {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(validate_complete_spec);
                    assert(total_instances.is_none() || max_available_instances.is_none()
                        || unused_instance_hours.is_none() || instance_type.is_none()
                        || platform.is_none() || tenancy.is_none());
                    assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                        == Err(unknown_spec(request, UnknownReason::MissingSignal)));
                }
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
            #[cfg(inventory_verus)]
            proof! {
                assert(total_instances == Some(total));
                assert(max_available_instances == Some(available));
                assert(unused_instance_hours == Some(hours));
                assert(instance_type.is_some());
                assert(platform.is_some());
                assert(tenancy.is_some());
            }
            let counts_valid = capacity_reservation_counts_valid(total, available);
            #[cfg(inventory_verus)]
            proof! { assert(counts_valid == (total > 0 && available <= total)); }
            if !counts_valid || hours < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(validate_complete_spec);
                    assert(total == 0 || available > total || hours < 0);
                    assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                        == Err(unknown_spec(request, UnknownReason::InvalidQuantity)));
                }
                return Err(unknown(request, UnknownReason::InvalidQuantity));
            }
            let counts_agree = capacity_reservation_counts_agree(available, hours);
            #[cfg(inventory_verus)]
            proof! { assert(counts_agree == ((available == 0) == (hours == 0))); }
            if !counts_agree {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(validate_complete_spec);
                    assert((available == 0) != (hours == 0));
                    assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                        == Err(unknown_spec(request, UnknownReason::ConflictingEvidence)));
                }
                return Err(unknown(request, UnknownReason::ConflictingEvidence));
            }
            let quantity_valid = capacity_quantity_within(hours, i128::from(available));
            #[cfg(inventory_verus)]
            proof! {
                assert(quantity_valid == (hours >= 0 && hours <= LOOKBACK_SCALED_HOURS * available as int));
            }
            if !quantity_valid {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(validate_complete_spec);
                    assert(hours > LOOKBACK_SCALED_HOURS * available as int);
                    assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                        == Err(unknown_spec(request, UnknownReason::InvalidQuantity)));
                }
                return Err(unknown(request, UnknownReason::InvalidQuantity));
            }
            let idle = capacity_reservation_is_idle(available, hours);
            #[cfg(inventory_verus)]
            proof! { assert(idle == (available > 0 && hours > 0)); }
            if !idle {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(validate_complete_spec);
                    assert(available == 0 || hours == 0);
                    assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                        == Err(no_match_spec(request, NoMatchReason::ActiveCounterexample)));
                }
                return Err(no_match(request, NoMatchReason::ActiveCounterexample));
            }
            hours
        }
    };
    let threshold_reached = match request.check {
        CheckId::UnattachedTargetGroup => target_group_threshold_reached(quantity),
        CheckId::UnusedCapacityReservation => capacity_reservation_threshold_reached(quantity),
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(policy_spec);
        assert(threshold_reached == match request.check {
            CheckId::UnattachedTargetGroup => quantity >= TARGET_GROUP_THRESHOLD,
            CheckId::UnusedCapacityReservation => quantity >= CAPACITY_RESERVATION_THRESHOLD,
        });
        assert(quantity >= 0);
        assert(threshold_reached ==> quantity >= policy_spec(request.check).threshold);
    }
    if !threshold_reached {
        #[cfg(inventory_verus)]
        proof! {
            reveal(validate_complete_spec);
            assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
                == Err(no_match_spec(request, NoMatchReason::BelowThreshold)));
        }
        return Err(no_match(request, NoMatchReason::BelowThreshold));
    }
    let evidence_reference = request.evidence.evidence_reference;
    #[cfg(inventory_verus)]
    proof! {
        reveal(validate_complete_spec);
        reveal(policy_spec);
        assert(validate_complete_spec(request, subject, interval, source, unit, provenance, dependency, signal)
            == Ok(Validated {
                request,
                subject,
                interval,
                source,
                unit,
                provenance,
                evidence_reference,
                quantity,
            }));
    }
    Ok(Validated {
        request,
        subject,
        interval,
        source,
        unit,
        provenance,
        evidence_reference,
        quantity,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == validate_spec(request)))]
#[allow(clippy::result_large_err)]
fn validate(request: Request) -> Result<Validated, Assessment> {
    let Some(subject) = request.evidence.subject else {
        return Err(unknown(request, UnknownReason::MissingSubject));
    };
    let Some(interval) = request.evidence.interval else {
        return Err(unknown(request, UnknownReason::MissingInterval));
    };
    let Some(source) = request.evidence.source else {
        return Err(unknown(request, UnknownReason::MissingSource));
    };
    let Some(unit) = request.evidence.unit else {
        return Err(unknown(request, UnknownReason::MissingUnit));
    };
    let Some(provenance) = request.evidence.provenance else {
        return Err(unknown(request, UnknownReason::MissingProvenance));
    };
    let Some(dependency) = request.evidence.dependency_scope else {
        return Err(unknown(request, UnknownReason::MissingDependencyScope));
    };
    let Some(signal) = request.evidence.signal else {
        return Err(unknown(request, UnknownReason::MissingSignal));
    };
    validate_complete(
        request, subject, interval, source, unit, provenance, dependency, signal,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_bindings_match_spec(*validated, quote)))]
fn quote_bindings_match(validated: &Validated, quote: Quote) -> bool {
    #[cfg(inventory_verus)]
    proof! {
        reveal(quote_bindings_match_spec);
    }

    quote.subject == validated.subject
        && quote.interval == validated.interval
        && quote.source == validated.source
        && quote.unit == validated.unit
        && quote.provenance == validated.provenance
        && quote.evidence_reference == validated.evidence_reference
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(decide_spec);
        reveal(price_provenance_valid_spec);
        reveal(quote_bindings_match_spec);
        reveal(unpriced_spec);
        reveal(assessed_spec);
        reveal(remediation_spec);
        reveal(policy_spec);
    }
    if validated.request.evidence.protection != Protection::None {
        #[cfg(inventory_verus)]
        proof! {
            reveal(decide_spec);
            reveal(unpriced_spec);
            reveal(assessed_spec);
            reveal(remediation_spec);
            reveal(policy_spec);
            assert(validated.request.evidence.protection != Protection::None);
        }
        return unpriced(&validated, UnpricedReason::ProtectionActive);
    }
    let Some(quote) = quote else {
        #[cfg(inventory_verus)]
        proof! {
            reveal(decide_spec);
            reveal(unpriced_spec);
            reveal(assessed_spec);
            reveal(remediation_spec);
            reveal(policy_spec);
            assert(validated.request.evidence.protection == Protection::None);
        }
        return unpriced(&validated, UnpricedReason::MissingRate);
    };
    if !price_provenance_valid(quote.price_provenance) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(decide_spec);
            reveal(unpriced_spec);
            reveal(assessed_spec);
            reveal(remediation_spec);
            reveal(policy_spec);
            assert(validated.request.evidence.protection == Protection::None);
            assert(!price_provenance_valid_spec(quote.price_provenance));
        }
        return unpriced(&validated, UnpricedReason::MissingPriceProvenance);
    }
    if !quote_bindings_match(&validated, quote) {
        #[cfg(inventory_verus)]
        proof! {
            assert(validated.request.evidence.protection == Protection::None);
            assert(price_provenance_valid_spec(quote.price_provenance));
            assert(!quote_bindings_match_spec(validated, quote));
        }
        return unpriced(&validated, UnpricedReason::PriceEvidenceMismatch);
    }
    if quote.amount_minor < 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(validated.request.evidence.protection == Protection::None);
            assert(price_provenance_valid_spec(quote.price_provenance));
            assert(quote_bindings_match_spec(validated, quote));
            assert(quote.amount_minor < 0);
        }
        return unpriced(&validated, UnpricedReason::InvalidAmount);
    }
    if quote.amount_minor == 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(validated.request.evidence.protection == Protection::None);
            assert(price_provenance_valid_spec(quote.price_provenance));
            assert(quote_bindings_match_spec(validated, quote));
            assert(quote.amount_minor >= 0);
            assert(quote.amount_minor == 0);
        }
        return unpriced(&validated, UnpricedReason::CredibleZeroAmount);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(validated.request.evidence.protection == Protection::None);
        assert(price_provenance_valid_spec(quote.price_provenance));
        assert(quote_bindings_match_spec(validated, quote));
        assert(quote.amount_minor > 0);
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evaluate_spec(request, quote)))]
pub fn evaluate(request: Request, quote: Option<Quote>) -> Assessment {
    #[cfg(inventory_verus)]
    proof! { reveal(evaluate_spec); }

    match validate(request) {
        Ok(validated) => decide(validated, quote),
        Err(assessment) => assessment,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evaluate_at_spec(request, quote, now_ms)))]
pub fn evaluate_at(request: Request, quote: Option<Quote>, now_ms: u64) -> Assessment {
    #[cfg(inventory_verus)]
    proof! { reveal(evaluate_at_spec); }
    match validate(request) {
        Ok(validated) => decide_at(validated, quote, now_ms),
        Err(assessment) => assessment,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decide_at_spec(validated, quote, now_ms)))]
#[allow(clippy::result_large_err)]
fn decide_at(validated: Validated, quote: Option<Quote>, now_ms: u64) -> Assessment {
    if interval_fresh(
        validated.interval.start_ms,
        validated.interval.end_ms,
        now_ms,
    ) {
        decide(validated, quote)
    } else {
        unknown(validated.request, UnknownReason::StaleInterval)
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

#[cfg(not(inventory_verus))]
#[allow(
    clippy::result_large_err,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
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
