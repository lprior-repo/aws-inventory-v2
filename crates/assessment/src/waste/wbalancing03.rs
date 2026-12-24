#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[path = "wbalancing03/flux_core.rs"]
mod balancing_kernel;
pub use balancing_kernel::{LOOKBACK_MS, LOOKBACK_SCALED_HOURS, SCALE};
use balancing_kernel::{
    availability_fully_reserved, availability_partially_reserved, inputs_admitted, interval_fresh,
    interval_matches, load_balancer_unattached, reserved_quantity_within, reserved_units_agree,
    scope_matches, target_group_unreferenced,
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
    LoadBalancer,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AwsSource {
    Elbv2DescribeTargetGroups,
    Elbv2DescribeLoadBalancers,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unit {
    TargetGroupHours,
    LoadBalancerHours,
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

/// A count of references to a load balancer target group, with whether the
/// listing that produced the count was complete.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listing {
    pub count: u64,
    pub complete: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    TargetGroup {
        listeners: Option<Listing>,
        rules: Option<Listing>,
        asgs: Option<Listing>,
    },
    LoadBalancer {
        reserved_units: Option<u16>,
        billed_reserved_hours: Option<i128>,
        attached_targets: Option<u64>,
        availability_reserve_units: Option<u16>,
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
    pub check: CheckId,
    pub subject: Subject,
    pub interval: Interval,
    pub source: AwsSource,
    pub unit: Unit,
    pub provenance: Provenance,
    pub evidence_reference: [u8; 32],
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
    IncompleteReferenceClosure,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    NotEligible,
    ActiveCounterexample,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    FreeResource,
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
        lookback_ms: LOOKBACK_MS,
        remediation: Remediation::ReviewDeleteUnattachedTargetGroup,
    },
    Policy {
        id: CheckId::UnusedCapacityReservation,
        kind: ResourceKind::LoadBalancer,
        source: AwsSource::Elbv2DescribeLoadBalancers,
        unit: Unit::LoadBalancerHours,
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
}

impl AwsSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Elbv2DescribeTargetGroups => {
                "AWS ElasticLoadBalancingV2 DescribeTargetGroups/DescribeListeners/DescribeRules"
            }
            Self::Elbv2DescribeLoadBalancers => {
                "AWS ElasticLoadBalancingV2 DescribeLoadBalancers and reserved-capacity billing"
            }
            Self::Other => "unsupported",
        }
    }
}

impl Unit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TargetGroupHours => "target-group-hours",
            Self::LoadBalancerHours => "load-balancer-hours",
            Self::Other => "unsupported",
        }
    }
}

impl Signal {
    pub const fn kind(self) -> ResourceKind {
        match self {
            Self::TargetGroup { .. } => ResourceKind::TargetGroup,
            Self::LoadBalancer { .. } => ResourceKind::LoadBalancer,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const fn policy(check: CheckId) -> Policy {
    let [target_group, load_balancer] = POLICIES;
    match check {
        CheckId::UnattachedTargetGroup => target_group,
        CheckId::UnusedCapacityReservation => load_balancer,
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
    /// Billed reserved hours for a load balancer; `None` for a target group,
    /// which has no quantity to price.
    pub quantity: Option<i128>,
}

fn evidence_provenance_valid(provenance: Provenance) -> bool {
    matches!(provenance, Provenance::AwsApi(observation) if observation > 0)
}

fn price_provenance_valid(provenance: Provenance) -> bool {
    matches!(provenance, Provenance::AwsPrice(observation) if observation > 0)
}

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

fn unknown(request: Request, reason: UnknownReason) -> Assessment {
    error_assessment(request, Decision::Unknown(reason))
}

fn no_match(request: Request, reason: NoMatchReason) -> Assessment {
    error_assessment(request, Decision::NoMatch(reason))
}

fn remediation_for(validated: &Validated) -> Remediation {
    match validated.request.evidence.protection {
        Protection::None => policy(validated.request.check).remediation,
        protection => Remediation::Blocked(protection),
    }
}

fn assessed(validated: &Validated, decision: Decision) -> Assessment {
    Assessment {
        id: validated.request.check,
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

fn unpriced(validated: &Validated, reason: UnpricedReason) -> Assessment {
    assessed(validated, Decision::Unpriced(reason))
}

/// Checks the signal-specific evidence. Target groups must have complete,
/// empty listener, rule and ASG reference listings; load balancers must have
/// exact billed reserved hours that agree with a positive reserved unit count,
/// no attached eligible targets, and no units held only for availability. A
/// reservation entirely held for availability is excluded; a partial split
/// between availability and unused units cannot be priced from billed hours.
#[allow(clippy::result_large_err)]
fn admitted_quantity(request: Request, signal: Signal) -> Result<Option<i128>, Assessment> {
    match signal {
        Signal::TargetGroup {
            listeners,
            rules,
            asgs,
        } => {
            let (Some(listeners), Some(rules), Some(asgs)) = (listeners, rules, asgs) else {
                return Err(unknown(request, UnknownReason::MissingSignal));
            };
            if !listeners.complete || !rules.complete || !asgs.complete {
                return Err(unknown(request, UnknownReason::IncompleteReferenceClosure));
            }
            if !target_group_unreferenced(listeners.count, rules.count, asgs.count) {
                return Err(no_match(request, NoMatchReason::ActiveCounterexample));
            }
            Ok(None)
        }
        Signal::LoadBalancer {
            reserved_units,
            billed_reserved_hours,
            attached_targets,
            availability_reserve_units,
        } => {
            let (Some(units), Some(hours), Some(attached), Some(availability)) = (
                reserved_units,
                billed_reserved_hours,
                attached_targets,
                availability_reserve_units,
            ) else {
                return Err(unknown(request, UnknownReason::MissingSignal));
            };
            if units == 0 || !reserved_quantity_within(hours, i128::from(units)) {
                return Err(unknown(request, UnknownReason::InvalidQuantity));
            }
            if !reserved_units_agree(units, hours) {
                return Err(unknown(request, UnknownReason::ConflictingEvidence));
            }
            if availability_fully_reserved(units, availability) {
                return Err(no_match(request, NoMatchReason::NotEligible));
            }
            if availability_partially_reserved(units, availability) {
                return Err(unknown(request, UnknownReason::ConflictingEvidence));
            }
            if !load_balancer_unattached(attached) {
                return Err(no_match(request, NoMatchReason::ActiveCounterexample));
            }
            Ok(Some(hours))
        }
    }
}

#[allow(clippy::result_large_err)]
fn validate(request: Request) -> Result<Validated, Assessment> {
    let evidence = request.evidence;
    let Some(subject) = evidence.subject else {
        return Err(unknown(request, UnknownReason::MissingSubject));
    };
    let Some(interval) = evidence.interval else {
        return Err(unknown(request, UnknownReason::MissingInterval));
    };
    let Some(source) = evidence.source else {
        return Err(unknown(request, UnknownReason::MissingSource));
    };
    let Some(unit) = evidence.unit else {
        return Err(unknown(request, UnknownReason::MissingUnit));
    };
    let Some(provenance) = evidence.provenance else {
        return Err(unknown(request, UnknownReason::MissingProvenance));
    };
    let Some(dependency) = evidence.dependency_scope else {
        return Err(unknown(request, UnknownReason::MissingDependencyScope));
    };
    let Some(signal) = evidence.signal else {
        return Err(unknown(request, UnknownReason::MissingSignal));
    };
    let policy = policy(request.check);
    if !inputs_admitted(
        subject.kind == policy.kind,
        source == policy.source,
        unit == policy.unit,
        signal.kind() == policy.kind,
    ) {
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
    let quantity = admitted_quantity(request, signal)?;
    Ok(Validated {
        request,
        subject,
        interval,
        source,
        unit,
        provenance,
        evidence_reference: evidence.evidence_reference,
        quantity,
    })
}

fn quote_bindings_match(validated: &Validated, quote: Quote) -> bool {
    quote.check == validated.request.check
        && quote.subject == validated.subject
        && quote.interval == validated.interval
        && quote.source == validated.source
        && quote.unit == validated.unit
        && quote.provenance == validated.provenance
        && quote.evidence_reference == validated.evidence_reference
        && validated.quantity == Some(quote.quantity)
}

fn decide(validated: Validated, quote: Result<Quote, UnpricedReason>) -> Assessment {
    if validated.request.evidence.protection != Protection::None {
        return unpriced(&validated, UnpricedReason::ProtectionActive);
    }
    if validated.request.check == CheckId::UnattachedTargetGroup {
        return unpriced(&validated, UnpricedReason::FreeResource);
    }
    let quote = match quote {
        Ok(quote) => quote,
        Err(reason) => return unpriced(&validated, reason),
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

/// Without a clock, freshness cannot be established, so the interval is
/// treated as not provably recent. A price that failed resolution carries its
/// reason into the assessment rather than collapsing into a missing rate.
fn evaluate_at(
    request: Request,
    quote: Result<Quote, UnpricedReason>,
    now_ms: Option<u64>,
) -> Assessment {
    match validate(request) {
        Ok(validated) => match now_ms {
            Some(now)
                if interval_fresh(validated.interval.start_ms, validated.interval.end_ms, now) =>
            {
                decide(validated, quote)
            }
            _ => unknown(request, UnknownReason::StaleInterval),
        },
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

#[cfg(not(inventory_verus))]
#[allow(
    clippy::result_large_err,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
pub fn consume_batch(
    requests: &[Request],
    prices: &[Result<ProductionPrice, UnpricedReason>],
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
