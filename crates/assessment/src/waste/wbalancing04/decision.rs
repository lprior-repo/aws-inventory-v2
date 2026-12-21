//! Verified pure decision core for the two Balancing waste policies.
//! The public adapter in `wbalancing04.rs` calls these exact exec functions.

#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const DECIMAL_SCALE: i128 = 10_000_000_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckId {
    OrphanedClassicBalancer,
    NonproductionOffHoursLb,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OrphanedClassicBalancer => "orphaned-classic-balancer",
            Self::NonproductionOffHoursLb => "nonproduction-off-hours-lb",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Classic,
    Application,
    Network,
    Gateway,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Environment {
    Production,
    Nonproduction,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    ClassicElbAndCloudWatch,
    AppOrNetworkElbAndCloudWatch,
    ElbOnly,
    CloudWatchOnly,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Provenance {
    ClassicElbAndCloudWatch,
    LoadBalancerAndCloudWatch,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    Complete,
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    None,
    Enabled,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retention {
    None,
    Enabled,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start_ms: i64,
    pub end_ms: i64,
    pub buckets: u32,
    pub complete: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub subject_present: bool,
    pub evidence_id_present: bool,
    pub provenance: Option<Provenance>,
    pub kind: Kind,
    pub environment: Option<Environment>,
    pub source: Option<AwsSource>,
    pub interval: Option<Interval>,
    /// Requests/hour at scale 10^10. Absent is unknown, never zero.
    pub requests_per_hour: Option<i128>,
    pub healthy_targets: Option<u64>,
    pub dependency_scope: Option<DependencyScope>,
    pub protection: Protection,
    pub retention: Retention,
    /// Whether the observed buckets belong to the approved off-hours schedule.
    /// Absent is unknown; it is never interpreted as either true or false.
    pub off_hours: Option<bool>,
    /// Requests measured in those off-hours buckets; absent is unknown, never zero.
    pub off_hours_requests: Option<i128>,
    pub active_counterexample: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EligibleKind {
    Classic,
    ApplicationOrNetwork,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalKind {
    ZeroRequestsAndNoHealthyTargets,
    NonproductionOffHoursAtOrBelowThreshold,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub check: CheckId,
    pub eligible_kind: EligibleKind,
    pub source: AwsSource,
    pub signal: SignalKind,
    pub unit: SignalUnit,
    pub threshold_requests_per_hour: i128,
    pub lookback_ms: i64,
    pub expected_buckets: u32,
    pub exclusions: Exclusions,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalUnit {
    RequestsPerHour,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusions {
    ActiveTargetsProtectionAndRetention,
    ProductionBusyHoursProtectionAndRetention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    RemoveOrphanedClassicAfterOwnershipConfirmation,
    StopNonproductionOffHoursAfterScheduleConfirmation,
}

pub const POLICIES: [Policy; 2] = [
    Policy {
        check: CheckId::OrphanedClassicBalancer,
        eligible_kind: EligibleKind::Classic,
        source: AwsSource::ClassicElbAndCloudWatch,
        signal: SignalKind::ZeroRequestsAndNoHealthyTargets,
        unit: SignalUnit::RequestsPerHour,
        threshold_requests_per_hour: 0,
        lookback_ms: 14 * 24 * 60 * 60 * 1000,
        expected_buckets: 14 * 24,
        exclusions: Exclusions::ActiveTargetsProtectionAndRetention,
        remediation: Remediation::RemoveOrphanedClassicAfterOwnershipConfirmation,
    },
    Policy {
        check: CheckId::NonproductionOffHoursLb,
        eligible_kind: EligibleKind::ApplicationOrNetwork,
        source: AwsSource::AppOrNetworkElbAndCloudWatch,
        signal: SignalKind::NonproductionOffHoursAtOrBelowThreshold,
        unit: SignalUnit::RequestsPerHour,
        threshold_requests_per_hour: 10 * DECIMAL_SCALE,
        lookback_ms: 30 * 24 * 60 * 60 * 1000,
        expected_buckets: 30 * 8,
        exclusions: Exclusions::ProductionBusyHoursProtectionAndRetention,
        remediation: Remediation::StopNonproductionOffHoursAfterScheduleConfirmation,
    },
];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(check)))]
pub const fn policy(check: CheckId) -> Policy {
    match check {
        CheckId::OrphanedClassicBalancer => POLICIES[0],
        CheckId::NonproductionOffHoursLb => POLICIES[1],
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingSubject,
    MissingKind,
    MissingEvidenceId,
    MissingProvenance,
    MissingSource,
    MissingInterval,
    InvalidInterval,
    IncompleteInterval,
    MissingRequests,
    InvalidRequests,
    MissingDependencyScope,
    IncompleteDependencyScope,
    UnknownProtection,
    UnknownRetention,
    MissingEnvironment,
    MissingOffHours,
    MissingHealthyTargets,
    MissingPrice,
    MissingPriceQuantity,
    InvalidPriceQuantity,
    InvalidPrice,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    WrongKind,
    WrongSource,
    WrongEnvironment,
    WrongLookback,
    ActiveCounterexample,
    NotOffHours,
    AboveThreshold,
    ActiveTargets,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockedReason {
    Protection,
    Retention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Match,
    NoMatch(NoMatchReason),
    Unknown(UnknownReason),
    Blocked(BlockedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceUnit {
    Hours,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateIdentity {
    /// Scaled minor units per hour, exactly as resolved by the production price index.
    pub minor_units_per_hour: i128,
    pub currency: [u8; 3],
    pub unit: PriceUnit,
    pub rate_date: (u16, u8, u8),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundPrice {
    /// The exact meter interval from which the hourly quantity is derived.
    pub interval: Interval,
    /// The resolved rate identity; no caller-supplied priced amount is accepted.
    pub rate: RateIdentity,
    /// Computed by the production p01 pricing function and checked against the
    /// bound rate and interval by this core before it can become savings.
    pub amount: PriceAmount,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceAmount {
    pub minor_units: i128,
    pub currency: [u8; 3],
    pub unit: PriceUnit,
    pub rate_date: (u16, u8, u8),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    RateNotResolved,
    InvalidRate,
    QuantityRejected,
    AmountOverflow,
    InexactAmount,
    CurrencyMismatch,
    UnitMismatch,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceQuote {
    NotRequested,
    Bound(BoundPrice),
    Unpriced(UnpricedReason),
    Unknown(UnknownReason),
}

/// Fail closed for rates supplied by a caller rather than resolved against the
/// authoritative regional offer index. The production adapter routes all
/// `PriceRequest::Rate` variants through this function.
#[cfg_attr(inventory_verus, verus_verify)]
pub fn unverified_rate_quote() -> PriceQuote {
    PriceQuote::Unpriced(UnpricedReason::RateNotResolved)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricedComponent {
    Priced(PriceAmount),
    Unpriced(UnpricedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Match(PricedComponent),
    NoMatch(NoMatchReason),
    Unknown(UnknownReason),
    Blocked(BlockedReason),
}

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i128, lookback_ms: i64, buckets: u32, expected_buckets: u32, complete: bool) -> bool{v: v == (complete && elapsed_ms == lookback_ms as int && buckets == expected_buckets && lookback_ms > 0)}))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(duration_matches_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == duration_matches_spec(elapsed_ms, lookback_ms, buckets, expected_buckets, complete)))]
pub fn duration_matches(
    elapsed_ms: i128,
    lookback_ms: i64,
    buckets: u32,
    expected_buckets: u32,
    complete: bool,
) -> bool {
    complete
        && lookback_ms > 0
        && elapsed_ms == i128::from(lookback_ms)
        && buckets == expected_buckets
}

#[cfg_attr(flux, flux::sig(fn(requests: i128, threshold: i128) -> bool{v: v == (requests >= 0 && requests <= threshold)}))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(within_threshold_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == within_threshold_spec(requests, threshold)))]
pub fn within_threshold(requests: i128, threshold: i128) -> bool {
    requests >= 0 && requests <= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == kind_matches_spec(policy, kind)))]
fn kind_matches(policy: Policy, kind: Kind) -> bool {
    match policy.eligible_kind {
        EligibleKind::Classic => kind == Kind::Classic,
        EligibleKind::ApplicationOrNetwork => kind == Kind::Application || kind == Kind::Network,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_signal_spec(policy, interval)))]
fn interval_signal(policy: Policy, interval: Interval) -> Signal {
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        return Signal::Unknown(UnknownReason::InvalidInterval);
    }
    if !interval.complete {
        return Signal::Unknown(UnknownReason::IncompleteInterval);
    }
    let elapsed = i128::from(interval.end_ms) - i128::from(interval.start_ms);
    if !duration_matches(
        elapsed,
        policy.lookback_ms,
        interval.buckets,
        policy.expected_buckets,
        interval.complete,
    ) {
        return Signal::NoMatch(NoMatchReason::WrongLookback);
    }
    Signal::Match
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == common_signal_spec(*evidence)))]
fn common_signal(evidence: &Evidence) -> Signal {
    if !evidence.subject_present {
        return Signal::Unknown(UnknownReason::MissingSubject);
    }
    if evidence.kind == Kind::Unknown {
        return Signal::Unknown(UnknownReason::MissingKind);
    }
    if !evidence.evidence_id_present {
        return Signal::Unknown(UnknownReason::MissingEvidenceId);
    }
    if evidence.provenance.is_none() {
        return Signal::Unknown(UnknownReason::MissingProvenance);
    }
    match evidence.source {
        None | Some(AwsSource::Unknown) => {
            return Signal::Unknown(UnknownReason::MissingSource);
        }
        Some(_) => {}
    }
    let Some(_) = evidence.interval else {
        return Signal::Unknown(UnknownReason::MissingInterval);
    };
    let Some(requests) = evidence.requests_per_hour else {
        return Signal::Unknown(UnknownReason::MissingRequests);
    };
    if requests < 0 {
        return Signal::Unknown(UnknownReason::InvalidRequests);
    }
    match evidence.dependency_scope {
        None => return Signal::Unknown(UnknownReason::MissingDependencyScope),
        Some(DependencyScope::Partial) => {
            return Signal::Unknown(UnknownReason::IncompleteDependencyScope);
        }
        Some(DependencyScope::Complete) => {}
    }
    if evidence.protection == Protection::Unknown {
        return Signal::Unknown(UnknownReason::UnknownProtection);
    }
    if evidence.retention == Retention::Unknown {
        return Signal::Unknown(UnknownReason::UnknownRetention);
    }
    Signal::Match
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == provenance_matches_spec(source, provenance)))]
fn provenance_matches(source: AwsSource, provenance: Option<Provenance>) -> bool {
    match (source, provenance) {
        (AwsSource::ClassicElbAndCloudWatch, Some(Provenance::ClassicElbAndCloudWatch)) => true,
        (AwsSource::AppOrNetworkElbAndCloudWatch, Some(Provenance::LoadBalancerAndCloudWatch)) => {
            true
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == required_signal_spec(check, *evidence)))]
fn required_signal(check: CheckId, evidence: &Evidence) -> Signal {
    let common = common_signal(evidence);
    if common != Signal::Match {
        return common;
    }
    let policy = policy(check);
    let Some(source) = evidence.source else {
        return Signal::Unknown(UnknownReason::MissingSource);
    };
    if source != policy.source {
        return Signal::NoMatch(NoMatchReason::WrongSource);
    }
    if !provenance_matches(source, evidence.provenance) {
        return Signal::Unknown(UnknownReason::ConflictingEvidence);
    }
    if !kind_matches(policy, evidence.kind) {
        return Signal::NoMatch(NoMatchReason::WrongKind);
    }
    let Some(interval) = evidence.interval else {
        return Signal::Unknown(UnknownReason::MissingInterval);
    };
    let interval_result = interval_signal(policy, interval);
    if interval_result != Signal::Match {
        return interval_result;
    }
    if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold {
        let Some(environment) = evidence.environment else {
            return Signal::Unknown(UnknownReason::MissingEnvironment);
        };
        if environment != Environment::Nonproduction {
            return Signal::NoMatch(NoMatchReason::WrongEnvironment);
        }
    } else if evidence.healthy_targets.is_none() {
        return Signal::Unknown(UnknownReason::MissingHealthyTargets);
    }
    if evidence.active_counterexample {
        return Signal::NoMatch(NoMatchReason::ActiveCounterexample);
    }
    Signal::Match
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn duration_matches_spec(
        elapsed_ms: i128,
        lookback_ms: i64,
        buckets: u32,
        expected_buckets: u32,
        complete: bool,
    ) -> bool {
        complete
            && lookback_ms > 0
            && elapsed_ms == lookback_ms as int
            && buckets == expected_buckets
    }

    pub open spec fn within_threshold_spec(requests: i128, threshold: i128) -> bool {
        requests >= 0 && requests <= threshold
    }

    pub open spec fn policy_spec(check: CheckId) -> Policy {
        match check {
            CheckId::OrphanedClassicBalancer => POLICIES[0],
            CheckId::NonproductionOffHoursLb => POLICIES[1],
        }
    }

    /// Mathematical contract for the real exec `required_signal` below.
    pub open spec fn required_signal_spec(check: CheckId, evidence: Evidence) -> Signal {
        let common = common_signal_spec(evidence);
        if common != Signal::Match {
            common
        } else {
            let policy = policy_spec(check);
            if evidence.source != Some(policy.source) {
                Signal::NoMatch(NoMatchReason::WrongSource)
            } else if !provenance_matches_spec(policy.source, evidence.provenance) {
                Signal::Unknown(UnknownReason::ConflictingEvidence)
            } else if !kind_matches_spec(policy, evidence.kind) {
                Signal::NoMatch(NoMatchReason::WrongKind)
            } else {
                let interval_result = match evidence.interval {
                    None => Signal::Unknown(UnknownReason::MissingInterval),
                    Some(interval) => interval_signal_spec(policy, interval),
                };
                if interval_result != Signal::Match {
                    interval_result
                } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                    && evidence.environment.is_none()
                {
                    Signal::Unknown(UnknownReason::MissingEnvironment)
                } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                    && evidence.environment != Some(Environment::Nonproduction)
                {
                    Signal::NoMatch(NoMatchReason::WrongEnvironment)
                } else if policy.signal == SignalKind::ZeroRequestsAndNoHealthyTargets
                    && evidence.healthy_targets.is_none()
                {
                    Signal::Unknown(UnknownReason::MissingHealthyTargets)
                } else if evidence.active_counterexample {
                    Signal::NoMatch(NoMatchReason::ActiveCounterexample)
                } else {
                    Signal::Match
                }
            }
        }
    }

    /// Mathematical contract for the real exec `signal` below.
    pub open spec fn signal_spec(check: CheckId, evidence: Evidence) -> Signal {
        let required = required_signal_spec(check, evidence);
        if required != Signal::Match {
            required
        } else {
            signal_measurement_spec(policy_spec(check), evidence)
        }
    }

    pub open spec fn provenance_matches_spec(
        source: AwsSource,
        provenance: Option<Provenance>,
    ) -> bool {
        match (source, provenance) {
            (
                AwsSource::ClassicElbAndCloudWatch,
                Some(Provenance::ClassicElbAndCloudWatch),
            ) => true,
            (
                AwsSource::AppOrNetworkElbAndCloudWatch,
                Some(Provenance::LoadBalancerAndCloudWatch),
            ) => true,
            _ => false,
        }
    }

    pub open spec fn kind_matches_spec(policy: Policy, kind: Kind) -> bool {
        match policy.eligible_kind {
            EligibleKind::Classic => kind == Kind::Classic,
            EligibleKind::ApplicationOrNetwork => kind == Kind::Application || kind == Kind::Network,
        }
    }

    pub open spec fn interval_signal_spec(policy: Policy, interval: Interval) -> Signal {
        if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
            Signal::Unknown(UnknownReason::InvalidInterval)
        } else if !interval.complete {
            Signal::Unknown(UnknownReason::IncompleteInterval)
        } else if interval.end_ms as int - interval.start_ms as int != policy.lookback_ms as int
            || interval.buckets != policy.expected_buckets
        {
            Signal::NoMatch(NoMatchReason::WrongLookback)
        } else {
            Signal::Match
        }
    }

    pub open spec fn common_signal_spec(evidence: Evidence) -> Signal {
        if !evidence.subject_present {
            Signal::Unknown(UnknownReason::MissingSubject)
        } else if evidence.kind == Kind::Unknown {
            Signal::Unknown(UnknownReason::MissingKind)
        } else if !evidence.evidence_id_present {
            Signal::Unknown(UnknownReason::MissingEvidenceId)
        } else if evidence.provenance.is_none() {
            Signal::Unknown(UnknownReason::MissingProvenance)
        } else if evidence.source.is_none()
            || evidence.source == Some(AwsSource::Unknown)
        {
            Signal::Unknown(UnknownReason::MissingSource)
        } else if evidence.interval.is_none() {
            Signal::Unknown(UnknownReason::MissingInterval)
        } else if evidence.requests_per_hour.is_none() {
            Signal::Unknown(UnknownReason::MissingRequests)
        } else if evidence.requests_per_hour.unwrap() < 0 {
            Signal::Unknown(UnknownReason::InvalidRequests)
        } else if evidence.dependency_scope.is_none() {
            Signal::Unknown(UnknownReason::MissingDependencyScope)
        } else if evidence.dependency_scope != Some(DependencyScope::Complete) {
            Signal::Unknown(UnknownReason::IncompleteDependencyScope)
        } else if evidence.protection == Protection::Unknown {
            Signal::Unknown(UnknownReason::UnknownProtection)
        } else if evidence.retention == Retention::Unknown {
            Signal::Unknown(UnknownReason::UnknownRetention)
        } else {
            Signal::Match
        }
    }

    pub open spec fn signal_measurement_spec(policy: Policy, evidence: Evidence) -> Signal {
        let requests = evidence.requests_per_hour.unwrap();
        let measured = match policy.signal {
            SignalKind::ZeroRequestsAndNoHealthyTargets => {
                if evidence.healthy_targets.unwrap() > 0 {
                    Signal::NoMatch(NoMatchReason::ActiveTargets)
                } else if requests > 0 {
                    Signal::NoMatch(NoMatchReason::AboveThreshold)
                } else {
                    Signal::Match
                }
            }
            SignalKind::NonproductionOffHoursAtOrBelowThreshold => {
                match evidence.off_hours {
                    None => Signal::Unknown(UnknownReason::MissingOffHours),
                    Some(false) => Signal::NoMatch(NoMatchReason::NotOffHours),
                    Some(true) if evidence.off_hours_requests.is_none() => {
                        Signal::Unknown(UnknownReason::MissingRequests)
                    }
                    Some(true) if evidence.off_hours_requests.unwrap() < 0 => {
                        Signal::Unknown(UnknownReason::InvalidRequests)
                    }
                    Some(true)
                        if evidence.off_hours_requests.unwrap()
                            > policy.threshold_requests_per_hour =>
                    {
                        Signal::NoMatch(NoMatchReason::AboveThreshold)
                    }
                    Some(true) => Signal::Match,
                }
            }
        };
        if measured != Signal::Match {
            measured
        } else if evidence.protection == Protection::Enabled {
            Signal::Blocked(BlockedReason::Protection)
        } else if evidence.retention == Retention::Enabled {
            Signal::Blocked(BlockedReason::Retention)
        } else {
            Signal::Match
        }
    }

    pub open spec fn decision_spec(check: CheckId, evidence: Evidence, quote: PriceQuote) -> Decision {
        decision_from_signal_spec(signal_spec(check, evidence), evidence.interval, quote)
    }

    pub open spec fn decision_from_signal_spec(
        signal: Signal,
        interval: Option<Interval>,
        quote: PriceQuote,
    ) -> Decision {
        match signal {
            Signal::NoMatch(reason) => Decision::NoMatch(reason),
            Signal::Unknown(reason) => Decision::Unknown(reason),
            Signal::Blocked(reason) => Decision::Blocked(reason),
            Signal::Match => match quote {
                PriceQuote::NotRequested => Decision::Unknown(UnknownReason::MissingPrice),
                PriceQuote::Unknown(reason) => Decision::Unknown(reason),
                PriceQuote::Unpriced(reason) => Decision::Match(PricedComponent::Unpriced(reason)),
                PriceQuote::Bound(bound) => match interval {
                    None => Decision::Unknown(UnknownReason::MissingPriceQuantity),
                    Some(actual) if actual != bound.interval => {
                        Decision::Unknown(UnknownReason::InvalidPrice)
                    }
                    Some(actual) => {
                        let rate = bound.rate;
                        let product = rate.minor_units_per_hour as int * actual.buckets as int;
                        if rate.minor_units_per_hour < 0 {
                            Decision::Match(PricedComponent::Unpriced(UnpricedReason::InvalidRate))
                        } else if rate.unit != PriceUnit::Hours {
                            Decision::Match(PricedComponent::Unpriced(UnpricedReason::UnitMismatch))
                        } else if product > i128::MAX as int {
                            Decision::Match(PricedComponent::Unpriced(UnpricedReason::AmountOverflow))
                        } else {
                            let expected = PriceAmount {
                                minor_units: product as i128,
                                currency: rate.currency,
                                unit: rate.unit,
                                rate_date: rate.rate_date,
                            };
                            if bound.amount != expected {
                                Decision::Unknown(UnknownReason::InvalidPrice)
                            } else {
                                Decision::Match(PricedComponent::Priced(bound.amount))
                            }
                        }
                    }
                },
            },
        }
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(signal_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == signal_spec(check, *evidence),))]
pub fn signal(check: CheckId, evidence: &Evidence) -> Signal {
    let required = required_signal(check, evidence);
    if required != Signal::Match {
        return required;
    }
    let policy = policy(check);
    let requests = match evidence.requests_per_hour {
        Some(requests) => requests,
        None => return Signal::Unknown(UnknownReason::MissingRequests),
    };
    let measured = match policy.signal {
        SignalKind::ZeroRequestsAndNoHealthyTargets => match evidence.healthy_targets {
            Some(targets) if targets > 0 => {
                return Signal::NoMatch(NoMatchReason::ActiveTargets);
            }
            Some(_) if requests > 0 => {
                return Signal::NoMatch(NoMatchReason::AboveThreshold);
            }
            Some(_) => Signal::Match,
            None => return Signal::Unknown(UnknownReason::MissingHealthyTargets),
        },
        SignalKind::NonproductionOffHoursAtOrBelowThreshold => {
            match evidence.off_hours {
                None => return Signal::Unknown(UnknownReason::MissingOffHours),
                Some(false) => return Signal::NoMatch(NoMatchReason::NotOffHours),
                Some(true) => {}
            }
            let Some(off_hours_requests) = evidence.off_hours_requests else {
                return Signal::Unknown(UnknownReason::MissingRequests);
            };
            if !within_threshold(off_hours_requests, policy.threshold_requests_per_hour) {
                if off_hours_requests < 0 {
                    return Signal::Unknown(UnknownReason::InvalidRequests);
                }
                return Signal::NoMatch(NoMatchReason::AboveThreshold);
            }
            Signal::Match
        }
    };
    if measured != Signal::Match {
        return measured;
    }
    if evidence.protection == Protection::Enabled {
        Signal::Blocked(BlockedReason::Protection)
    } else if evidence.retention == Retention::Enabled {
        Signal::Blocked(BlockedReason::Retention)
    } else {
        Signal::Match
    }
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(decision_from_signal_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_from_signal_spec(signal_value, interval, quote),))]
pub fn decide_from_signal(
    signal_value: Signal,
    interval: Option<Interval>,
    quote: PriceQuote,
) -> Decision {
    match signal_value {
        Signal::NoMatch(reason) => Decision::NoMatch(reason),
        Signal::Unknown(reason) => Decision::Unknown(reason),
        Signal::Blocked(reason) => Decision::Blocked(reason),
        Signal::Match => match quote {
            PriceQuote::NotRequested => Decision::Unknown(UnknownReason::MissingPrice),
            PriceQuote::Unknown(reason) => Decision::Unknown(reason),
            PriceQuote::Unpriced(reason) => Decision::Match(PricedComponent::Unpriced(reason)),
            PriceQuote::Bound(bound) => {
                let Some(actual) = interval else {
                    return Decision::Unknown(UnknownReason::MissingPriceQuantity);
                };
                if actual != bound.interval {
                    return Decision::Unknown(UnknownReason::InvalidPrice);
                }
                let rate = bound.rate;
                if rate.minor_units_per_hour < 0 {
                    return Decision::Match(PricedComponent::Unpriced(UnpricedReason::InvalidRate));
                }
                if rate.unit != PriceUnit::Hours {
                    return Decision::Match(PricedComponent::Unpriced(
                        UnpricedReason::UnitMismatch,
                    ));
                }
                let Some(minor_units) = rate
                    .minor_units_per_hour
                    .checked_mul(i128::from(actual.buckets))
                else {
                    return Decision::Match(PricedComponent::Unpriced(
                        UnpricedReason::AmountOverflow,
                    ));
                };
                let expected = PriceAmount {
                    minor_units,
                    currency: rate.currency,
                    unit: rate.unit,
                    rate_date: rate.rate_date,
                };
                if bound.amount != expected {
                    return Decision::Unknown(UnknownReason::InvalidPrice);
                }
                Decision::Match(PricedComponent::Priced(bound.amount))
            }
        },
    }
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(decision_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_spec(check, evidence, quote),))]
pub fn decide(check: CheckId, evidence: Evidence, quote: PriceQuote) -> Decision {
    let signal_value = signal(check, &evidence);
    decide_from_signal(signal_value, evidence.interval, quote)
}

#[cfg(inventory_verus)]
verus! {
    impl Decision {
        pub open spec fn priced_amount_spec(&self) -> Option<PriceAmount> {
            match *self {
                Decision::Match(PricedComponent::Priced(amount)) => Some(amount),
                _ => None,
            }
        }
    }
}

impl Decision {
    /// Only a matched, explicitly priced component carries an amount. Unknown,
    /// no-match, blocked and unpriced outcomes never fabricate savings.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verifier::when_used_as_spec(Decision::priced_amount_spec))]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.priced_amount_spec()))]
    pub const fn priced_amount(self) -> Option<PriceAmount> {
        match self {
            Decision::Match(PricedComponent::Priced(amount)) => Some(amount),
            _ => None,
        }
    }
}
