#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(not(inventory_verus))]
macro_rules! proof {
    ($($proof:tt)*) => {};
}

#[cfg_attr(inventory_verus, verus_verify)]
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
    pub requests_per_hour: Option<i128>,
    pub healthy_targets: Option<u64>,
    pub dependency_scope: Option<DependencyScope>,
    pub protection: Protection,
    pub retention: Retention,

    pub off_hours: Option<bool>,
    pub off_hours_total_requests_across_hourly_buckets_scaled_1e10: Option<i128>,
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

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICY_ORPHAN: Policy = Policy {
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
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICY_OFFHOURS: Policy = Policy {
    check: CheckId::NonproductionOffHoursLb,
    eligible_kind: EligibleKind::ApplicationOrNetwork,
    source: AwsSource::AppOrNetworkElbAndCloudWatch,
    signal: SignalKind::NonproductionOffHoursAtOrBelowThreshold,
    unit: SignalUnit::RequestsPerHour,
    threshold_requests_per_hour: 10i128 * DECIMAL_SCALE,
    lookback_ms: 30 * 24 * 60 * 60 * 1000,
    expected_buckets: 30 * 8,
    exclusions: Exclusions::ProductionBusyHoursProtectionAndRetention,
    remediation: Remediation::StopNonproductionOffHoursAfterScheduleConfirmation,
};

pub const POLICIES: [Policy; 2] = [POLICY_ORPHAN, POLICY_OFFHOURS];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(check)))]
pub const fn policy(check: CheckId) -> Policy {
    match check {
        CheckId::OrphanedClassicBalancer => POLICY_ORPHAN,
        CheckId::NonproductionOffHoursLb => POLICY_OFFHOURS,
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
    pub minor_units_per_hour: i128,
    pub currency: [u8; 3],
    pub unit: PriceUnit,
    pub rate_date: (u16, u8, u8),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundPrice {
    pub interval: Interval,

    pub rate: RateIdentity,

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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == PriceQuote::Unpriced(UnpricedReason::RateNotResolved)))]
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

#[cfg_attr(flux, flux::sig(fn(elapsed_ms: i64, lookback_ms: i64, buckets: u32, expected_buckets: u32, complete: bool) -> bool{v: v == (complete && elapsed_ms == lookback_ms && buckets == expected_buckets && lookback_ms > 0)}))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(duration_matches_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == duration_matches_spec(elapsed_ms, lookback_ms, buckets, expected_buckets, complete)))]
pub fn duration_matches(
    elapsed_ms: i64,
    lookback_ms: i64,
    buckets: u32,
    expected_buckets: u32,
    complete: bool,
) -> bool {
    let result =
        complete && lookback_ms > 0 && elapsed_ms == lookback_ms && buckets == expected_buckets;
    result
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(within_threshold_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == within_threshold_spec(requests, threshold)))]
#[cfg_attr(flux, flux::sig(fn(requests: i128, threshold: i128) -> bool{v: v == (requests >= 0 && requests <= threshold)}))]
pub fn within_threshold(requests: i128, threshold: i128) -> bool {
    let result = requests >= 0 && requests <= threshold;
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(kind_matches_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == kind_matches_spec(policy, kind)))]
fn kind_matches(policy: Policy, kind: Kind) -> bool {
    let result = match (policy.eligible_kind, kind) {
        (EligibleKind::Classic, Kind::Classic) => true,
        (EligibleKind::ApplicationOrNetwork, Kind::Application) => true,
        (EligibleKind::ApplicationOrNetwork, Kind::Network) => true,
        _ => false,
    };
    proof! {
        reveal(kind_matches_spec);
        assert(result == kind_matches_spec(policy, kind)) by (compute);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(interval_signal_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_signal_spec(policy, interval)))]
fn interval_signal(policy: Policy, interval: Interval) -> Signal {
    proof! {
        reveal(interval_signal_spec);
        reveal(duration_matches_spec);
    }
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        return Signal::Unknown(UnknownReason::InvalidInterval);
    }
    if !interval.complete {
        return Signal::Unknown(UnknownReason::IncompleteInterval);
    }
    let Some(elapsed) = interval.end_ms.checked_sub(interval.start_ms) else {
        return Signal::Unknown(UnknownReason::InvalidInterval);
    };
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
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(common_signal_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == common_signal_spec(evidence)))]
fn common_signal(evidence: Evidence) -> Signal {
    if !evidence.subject_present {
        proof! {
            reveal(common_signal_spec);
            assert(evidence.subject_present == false);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::MissingSubject));
        }
        return Signal::Unknown(UnknownReason::MissingSubject);
    }
    match evidence.kind {
        Kind::Unknown => {
            proof! {
                reveal(common_signal_spec);
                assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::MissingKind));
            }
            return Signal::Unknown(UnknownReason::MissingKind);
        }
        Kind::Classic | Kind::Application | Kind::Network | Kind::Gateway => {}
    }
    if !evidence.evidence_id_present {
        proof! {
            reveal(common_signal_spec);
            assert(evidence.subject_present);
            assert(evidence.evidence_id_present == false);
            assert(evidence.kind != Kind::Unknown);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::MissingEvidenceId));
        }
        return Signal::Unknown(UnknownReason::MissingEvidenceId);
    }
    let Some(_) = evidence.provenance else {
        proof! {
            reveal(common_signal_spec);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::MissingProvenance));
        }
        return Signal::Unknown(UnknownReason::MissingProvenance);
    };
    if evidence.source == None || evidence.source == Some(AwsSource::Unknown) {
        proof! {
            reveal(common_signal_spec);
            assert(evidence.source == None || evidence.source == Some(AwsSource::Unknown));
            assert(evidence.subject_present);
            assert(evidence.kind != Kind::Unknown);
            assert(evidence.evidence_id_present);
            assert(evidence.provenance != None);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::MissingSource));
        }
        return Signal::Unknown(UnknownReason::MissingSource);
    }
    if evidence.interval == None {
        proof! {
            reveal(common_signal_spec);
            assert(evidence.interval == None);
            assert(evidence.subject_present);
            assert(evidence.kind != Kind::Unknown);
            assert(evidence.evidence_id_present);
            assert(evidence.provenance != None);
            assert(evidence.source != None);
            assert(evidence.source != Some(AwsSource::Unknown));
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::MissingInterval));
        }
        return Signal::Unknown(UnknownReason::MissingInterval);
    }
    let Some(requests) = evidence.requests_per_hour else {
        proof! {
            reveal(common_signal_spec);
            assert(evidence.requests_per_hour == None);
            assert(evidence.subject_present);
            assert(evidence.kind != Kind::Unknown);
            assert(evidence.evidence_id_present);
            assert(evidence.provenance != None);
            assert(evidence.source != None);
            assert(evidence.source != Some(AwsSource::Unknown));
            assert(evidence.interval != None);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::MissingRequests));
        }
        return Signal::Unknown(UnknownReason::MissingRequests);
    };
    if requests < 0 {
        proof! {
            reveal(common_signal_spec);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::InvalidRequests));
        }
        return Signal::Unknown(UnknownReason::InvalidRequests);
    }
    if evidence.dependency_scope == None {
        proof! {
            reveal(common_signal_spec);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::MissingDependencyScope));
        }
        return Signal::Unknown(UnknownReason::MissingDependencyScope);
    }
    if evidence.dependency_scope != Some(DependencyScope::Complete) {
        proof! {
            reveal(common_signal_spec);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::IncompleteDependencyScope));
        }
        return Signal::Unknown(UnknownReason::IncompleteDependencyScope);
    }
    if evidence.protection == Protection::Unknown {
        proof! {
            reveal(common_signal_spec);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::UnknownProtection));
        }
        return Signal::Unknown(UnknownReason::UnknownProtection);
    }
    if evidence.retention == Retention::Unknown {
        proof! {
            reveal(common_signal_spec);
            assert(common_signal_spec(evidence) == Signal::Unknown(UnknownReason::UnknownRetention));
        }
        return Signal::Unknown(UnknownReason::UnknownRetention);
    }
    proof! {
        reveal(common_signal_spec);
        assert(common_signal_spec(evidence) == Signal::Match);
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
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(required_signal_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == required_signal_spec(check, evidence)))]
fn required_signal(check: CheckId, evidence: Evidence) -> Signal {
    proof! {
        assert(evidence.environment.is_none() || evidence.environment == Some(Environment::Production) || evidence.environment == Some(Environment::Nonproduction));
    }
    let common = common_signal(evidence);
    let policy = policy(check);
    proof! {
        reveal(policy_spec);
        assert(policy == policy_spec(check));
        assert(policy.check == check);
        assert(policy.eligible_kind == EligibleKind::Classic || policy.eligible_kind == EligibleKind::ApplicationOrNetwork);
        assert(policy.signal == SignalKind::ZeroRequestsAndNoHealthyTargets || policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold);
        assert(policy_spec(check) == POLICY_ORPHAN || policy_spec(check) == POLICY_OFFHOURS);
        reveal(required_signal_spec);
        reveal(signal_measurement_spec);
        reveal(common_signal_spec);
        reveal(signal_spec);
        reveal(decision_spec);
        reveal(decision_from_signal_spec);
        reveal(policy_spec);
        reveal(provenance_matches_spec);
        reveal(kind_matches_spec);
        reveal(interval_signal_spec);
        reveal(duration_matches_spec);
        assert(policy.eligible_kind == EligibleKind::Classic || policy.eligible_kind == EligibleKind::ApplicationOrNetwork);
        assert(policy.signal == SignalKind::ZeroRequestsAndNoHealthyTargets || policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold);
    }
    let result = if common != Signal::Match {
        common
    } else {
        proof! {
            reveal(required_signal_spec);
            reveal(common_signal_spec);
            assert(common == Signal::Match);
            assert(common == common_signal_spec(evidence));
            assert(match evidence.requests_per_hour {
                None => false,
                Some(requests) => requests >= 0,
            });
        }
        if evidence.source == None {
            Signal::Unknown(UnknownReason::MissingSource)
        } else if evidence.source != Some(policy.source) {
            Signal::NoMatch(NoMatchReason::WrongSource)
        } else if !provenance_matches(policy.source, evidence.provenance) {
            Signal::Unknown(UnknownReason::ConflictingEvidence)
        } else if !kind_matches(policy, evidence.kind) {
            Signal::NoMatch(NoMatchReason::WrongKind)
        } else if evidence.interval == None {
            Signal::Unknown(UnknownReason::MissingInterval)
        } else {
            let interval_result = interval_signal(policy, evidence.interval.unwrap());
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
            } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                && evidence.off_hours == None
            {
                Signal::Unknown(UnknownReason::MissingOffHours)
            } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                && evidence.off_hours == Some(true)
                && evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10 == None
            {
                Signal::Unknown(UnknownReason::MissingRequests)
            } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                && evidence.off_hours == Some(true)
                && evidence
                    .off_hours_total_requests_across_hourly_buckets_scaled_1e10
                    .unwrap()
                    < 0
            {
                Signal::Unknown(UnknownReason::InvalidRequests)
            } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                && evidence.off_hours == Some(true)
                && evidence
                    .off_hours_total_requests_across_hourly_buckets_scaled_1e10
                    .unwrap()
                    > policy.threshold_requests_per_hour
                        * evidence.interval.unwrap().buckets as i128
            {
                Signal::NoMatch(NoMatchReason::AboveThreshold)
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
    };
    proof! {
        reveal(required_signal_spec);
        reveal(common_signal_spec);
        reveal(signal_measurement_spec);
        assert(policy_spec(check) == POLICY_ORPHAN || policy_spec(check) == POLICY_OFFHOURS);
        reveal(policy_spec);
        assert(policy == POLICY_ORPHAN || policy == POLICY_OFFHOURS);
        assert(policy.threshold_requests_per_hour == POLICY_ORPHAN.threshold_requests_per_hour || policy.threshold_requests_per_hour == POLICY_OFFHOURS.threshold_requests_per_hour);
        assert(policy.lookback_ms == POLICY_ORPHAN.lookback_ms || policy.lookback_ms == POLICY_OFFHOURS.lookback_ms);
        assert(policy.expected_buckets == POLICY_ORPHAN.expected_buckets || policy.expected_buckets == POLICY_OFFHOURS.expected_buckets);
        reveal(provenance_matches_spec);
        reveal(kind_matches_spec);
        reveal(interval_signal_spec);
        reveal(duration_matches_spec);
        reveal(signal_measurement_spec);
        assert(evidence.environment.is_none() || evidence.environment == Some(Environment::Production) || evidence.environment == Some(Environment::Nonproduction));
        assert(result == required_signal_spec(check, evidence));
    }
    result
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn duration_matches_spec(
        elapsed_ms: i64,
        lookback_ms: i64,
        buckets: u32,
        expected_buckets: u32,
        complete: bool,
    ) -> bool {
        complete
            && lookback_ms > 0
            && elapsed_ms == lookback_ms
            && buckets == expected_buckets
    }

    pub open spec fn within_threshold_spec(requests: i128, threshold: i128) -> bool {
        requests >= 0 && requests <= threshold
    }

    pub open spec fn policy_spec(check: CheckId) -> Policy {
        match check {
            CheckId::OrphanedClassicBalancer => POLICY_ORPHAN,
            CheckId::NonproductionOffHoursLb => POLICY_OFFHOURS,
        }
    }

    pub open spec fn required_signal_spec(check: CheckId, evidence: Evidence) -> Signal {
        let common = common_signal_spec(evidence);
        if common != Signal::Match {
            common
        } else {
            let policy = policy_spec(check);
            if         evidence.source == None {
                Signal::Unknown(UnknownReason::MissingSource)
            } else if evidence.source != Some(policy.source) {
                Signal::NoMatch(NoMatchReason::WrongSource)
            } else if !provenance_matches_spec(policy.source, evidence.provenance) {
                Signal::Unknown(UnknownReason::ConflictingEvidence)
            } else if !kind_matches_spec(policy, evidence.kind) {
                Signal::NoMatch(NoMatchReason::WrongKind)
            } else if         evidence.interval == None {
                Signal::Unknown(UnknownReason::MissingInterval)
            } else {
                let interval_result = interval_signal_spec(policy, evidence.interval.unwrap());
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
                } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                    &&         evidence.off_hours == None
                {
                    Signal::Unknown(UnknownReason::MissingOffHours)
                } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                    && evidence.off_hours == Some(true)
                    &&         evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10 == None
                {
                    Signal::Unknown(UnknownReason::MissingRequests)
                } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                    && evidence.off_hours == Some(true)
                    && evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.unwrap() < 0
                {
                    Signal::Unknown(UnknownReason::InvalidRequests)
                } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                    && evidence.off_hours == Some(true)
                    && evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.unwrap()
                        > policy.threshold_requests_per_hour * evidence.interval.unwrap().buckets as i128
                {
                    Signal::NoMatch(NoMatchReason::AboveThreshold)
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
        let eligible_kind = policy.eligible_kind;
        match eligible_kind {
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
        } else if evidence.provenance == None {
            Signal::Unknown(UnknownReason::MissingProvenance)
        } else if evidence.source == None || evidence.source == Some(AwsSource::Unknown) {
            Signal::Unknown(UnknownReason::MissingSource)
        } else if evidence.interval == None {
            Signal::Unknown(UnknownReason::MissingInterval)
        } else if evidence.requests_per_hour == None {
            Signal::Unknown(UnknownReason::MissingRequests)
        } else if evidence.requests_per_hour.unwrap() < 0 {
            Signal::Unknown(UnknownReason::InvalidRequests)
        } else if evidence.dependency_scope == None {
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
        let common = common_signal_spec(evidence);
        if common != Signal::Match {
            common
        } else {
            let required = required_signal_spec(policy.check, evidence);
            if required != Signal::Match {
                required
            } else if         evidence.requests_per_hour == None {
                Signal::Unknown(UnknownReason::MissingRequests)
            } else if         evidence.interval == None {
                Signal::Unknown(UnknownReason::MissingInterval)
            } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                &&         evidence.off_hours == None
            {
                Signal::Unknown(UnknownReason::MissingOffHours)
            } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                && evidence.off_hours == Some(true)
                &&         evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10 == None
            {
                Signal::Unknown(UnknownReason::MissingRequests)
            } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                && evidence.off_hours == Some(true)
                && evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.unwrap() < 0
            {
                Signal::Unknown(UnknownReason::InvalidRequests)
            } else if policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold
                && evidence.off_hours == Some(true)
                && evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.unwrap()
                    > policy.threshold_requests_per_hour * evidence.interval.unwrap().buckets as i128
            {
                Signal::NoMatch(NoMatchReason::AboveThreshold)
            } else if policy.signal == SignalKind::ZeroRequestsAndNoHealthyTargets
                && evidence.healthy_targets.is_none()
            {
                Signal::Unknown(UnknownReason::MissingHealthyTargets)
            } else {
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
                    SignalKind::NonproductionOffHoursAtOrBelowThreshold => match evidence.off_hours {
                        None => Signal::Unknown(UnknownReason::MissingOffHours),
                        Some(false) => Signal::NoMatch(NoMatchReason::NotOffHours),
                        Some(true) if         evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10 == None => Signal::Unknown(UnknownReason::MissingRequests),
                        Some(true) if evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.unwrap() < 0 => Signal::Unknown(UnknownReason::InvalidRequests),
                        Some(true) if evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.unwrap() > policy.threshold_requests_per_hour * evidence.interval.unwrap().buckets as i128 => Signal::NoMatch(NoMatchReason::AboveThreshold),
                        Some(true) => Signal::Match,
                    },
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
        }
    }

    pub open spec fn decision_spec(check: CheckId, evidence: Evidence, quote: PriceQuote) -> Decision {
        decision_from_signal_spec(signal_spec(check, evidence), evidence.interval, quote)
    }

    pub open spec fn interval_matches_spec(actual: Interval, expected: Interval) -> bool {
        actual.start_ms == expected.start_ms
            && actual.end_ms == expected.end_ms
            && actual.buckets == expected.buckets
            && actual.complete == expected.complete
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
                    Some(actual) if !interval_matches_spec(actual, bound.interval) => {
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == signal_spec(check, *evidence),))]
pub fn signal(check: CheckId, evidence: &Evidence) -> Signal {
    let required = required_signal(check, *evidence);
    let policy = policy(check);
    proof! {
        assert(evidence.environment.is_none() || evidence.environment == Some(Environment::Production) || evidence.environment == Some(Environment::Nonproduction));
        reveal(signal_spec);
        reveal(signal_measurement_spec);
        reveal(required_signal_spec);
        reveal(common_signal_spec);
        reveal(policy_spec);
        reveal(interval_signal_spec);
        reveal(provenance_matches_spec);
        assert(required == required_signal_spec(check, *evidence));
        reveal(signal_measurement_spec);
        reveal(required_signal_spec);
        reveal(common_signal_spec);
        reveal(policy_spec);
        reveal(interval_signal_spec);
        assert(policy.eligible_kind == EligibleKind::Classic || policy.eligible_kind == EligibleKind::ApplicationOrNetwork);
        assert(policy.signal == SignalKind::ZeroRequestsAndNoHealthyTargets || policy.signal == SignalKind::NonproductionOffHoursAtOrBelowThreshold);
        assert(required != Signal::Match || evidence.interval.is_some());
        assert(required != Signal::Match || match policy.signal {
            SignalKind::ZeroRequestsAndNoHealthyTargets => evidence.healthy_targets.is_some(),
            SignalKind::NonproductionOffHoursAtOrBelowThreshold => evidence.off_hours.is_some(),
        });
        assert(required != Signal::Match || match policy.signal {
            SignalKind::NonproductionOffHoursAtOrBelowThreshold => {
                evidence.off_hours != Some(true)
                    || evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.is_some()
            },
            SignalKind::ZeroRequestsAndNoHealthyTargets => true,
        });
        assert(required != Signal::Match || evidence.off_hours == None || evidence.off_hours == Some(false) || evidence.off_hours == Some(true));
        if required == Signal::Match {
            reveal(required_signal_spec);
            reveal(common_signal_spec);
            reveal(signal_measurement_spec);
            assert(required == required_signal_spec(check, *evidence));
            assert(required_signal_spec(check, *evidence) == Signal::Match);
            assert(common_signal_spec(*evidence) == Signal::Match);
            assert(match evidence.requests_per_hour {
                None => false,
                Some(requests) => requests >= 0,
            });
            assert(match evidence.interval {
                None => false,
                Some(_) => true,
            });
            assert(evidence.source == Some(policy.source));
            assert(provenance_matches_spec(policy.source, evidence.provenance));
            assert(kind_matches_spec(policy, evidence.kind));
            assert(match policy.signal {
                SignalKind::ZeroRequestsAndNoHealthyTargets => evidence.healthy_targets.is_some(),
                SignalKind::NonproductionOffHoursAtOrBelowThreshold => evidence.environment == Some(Environment::Nonproduction) && evidence.off_hours.is_some(),
            });
            assert(policy.signal != SignalKind::NonproductionOffHoursAtOrBelowThreshold || evidence.off_hours != Some(true) || evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.is_some());
        }
    }
    let result = if required != Signal::Match {
        proof! {
            reveal(signal_spec);
            reveal(required_signal_spec);
            assert(required == required_signal_spec(check, *evidence));
            assert(signal_spec(check, *evidence) == required);
        }
        required
    } else {
        proof! {
            reveal(required_signal_spec);
            reveal(common_signal_spec);
            assert(required == Signal::Match);
            assert(required == required_signal_spec(check, *evidence));
            assert(common_signal_spec(*evidence) == Signal::Match);
            assert(match evidence.requests_per_hour {
                None => false,
                Some(requests) => requests >= 0,
            });
            assert(match evidence.interval {
                None => false,
                Some(_) => true,
            });
            assert(match policy.signal {
                SignalKind::ZeroRequestsAndNoHealthyTargets => evidence.healthy_targets.is_some(),
                SignalKind::NonproductionOffHoursAtOrBelowThreshold => evidence.off_hours.is_some(),
            });
            assert(policy.signal != SignalKind::NonproductionOffHoursAtOrBelowThreshold || evidence.off_hours != Some(true) || evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10.is_some());
        }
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
                if evidence.off_hours == Some(false) {
                    Signal::NoMatch(NoMatchReason::NotOffHours)
                } else {
                    assert!(
                        evidence
                            .off_hours_total_requests_across_hourly_buckets_scaled_1e10
                            .is_some()
                    );
                    let off_hours_requests = evidence
                        .off_hours_total_requests_across_hourly_buckets_scaled_1e10
                        .unwrap();
                    let interval = evidence.interval.unwrap();
                    proof! {
                        reveal(policy_spec);
                        assert(policy.threshold_requests_per_hour == 0 || policy.threshold_requests_per_hour == 10 * DECIMAL_SCALE);
                        assert(policy.threshold_requests_per_hour <= 10 * DECIMAL_SCALE);
                    }
                    let total_threshold_scaled = policy
                        .threshold_requests_per_hour
                        .checked_mul(i128::from(interval.buckets));
                    if off_hours_requests < 0 {
                        Signal::Unknown(UnknownReason::InvalidRequests)
                    } else if total_threshold_scaled.is_none() {
                        Signal::Unknown(UnknownReason::InvalidRequests)
                    } else if off_hours_requests > total_threshold_scaled.unwrap() {
                        Signal::NoMatch(NoMatchReason::AboveThreshold)
                    } else {
                        Signal::Match
                    }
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
    };
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_matches_spec(actual, expected)))]
fn same_interval(actual: Interval, expected: Interval) -> bool {
    let result = actual.start_ms == expected.start_ms
        && actual.end_ms == expected.end_ms
        && actual.buckets == expected.buckets
        && actual.complete == expected.complete;
    proof! {
        reveal(interval_matches_spec);
        assert(result == interval_matches_spec(actual, expected)) by (compute);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_from_signal_spec(signal_value, interval, quote),))]
pub fn decide_from_signal(
    signal_value: Signal,
    interval: Option<Interval>,
    quote: PriceQuote,
) -> Decision {
    proof! {
        reveal(decision_from_signal_spec);
        reveal(signal_spec);
        reveal(signal_measurement_spec);
        reveal(required_signal_spec);
        reveal(common_signal_spec);
        reveal(policy_spec);
        reveal(provenance_matches_spec);
        reveal(kind_matches_spec);
        reveal(interval_signal_spec);
        reveal(duration_matches_spec);
    }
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
                    proof! {
                        assert(decision_from_signal_spec(signal_value, interval, quote) == Decision::Unknown(UnknownReason::MissingPriceQuantity)) by (compute);
                    }
                    return Decision::Unknown(UnknownReason::MissingPriceQuantity);
                };
                proof! {
                    reveal(decision_from_signal_spec);
                    assert(interval == Some(actual));
                }
                let interval_is_bound = same_interval(actual, bound.interval);
                if !interval_is_bound {
                    proof! {
                        reveal(decision_from_signal_spec);
                        reveal(interval_matches_spec);
                        assert(interval == Some(actual));
                        assert(interval_is_bound == interval_matches_spec(actual, bound.interval));
                        assert(!interval_is_bound);
                        assert(!interval_matches_spec(actual, bound.interval));
                        assert(
                            actual.start_ms != bound.interval.start_ms
                                || actual.end_ms != bound.interval.end_ms
                                || actual.buckets != bound.interval.buckets
                                || actual.complete != bound.interval.complete
                        );
                    }
                    return Decision::Unknown(UnknownReason::InvalidPrice);
                }
                proof! {
                    reveal(interval_matches_spec);
                    assert(interval_is_bound == interval_matches_spec(actual, bound.interval));
                    assert(interval_is_bound);
                    assert(actual.start_ms == bound.interval.start_ms);
                    assert(actual.end_ms == bound.interval.end_ms);
                    assert(actual.buckets == bound.interval.buckets);
                    assert(actual.complete == bound.interval.complete);
                }
                let rate = bound.rate;
                if rate.minor_units_per_hour < 0 {
                    proof! {
                    reveal(decision_from_signal_spec);
                    reveal(interval_matches_spec);
                    assert(signal_value == Signal::Match);
                    assert(interval == Some(actual));
                    assert(actual.start_ms == bound.interval.start_ms);
                    assert(actual.end_ms == bound.interval.end_ms);
                    assert(actual.buckets == bound.interval.buckets);
                    assert(actual.complete == bound.interval.complete);
                    assert(interval_matches_spec(actual, bound.interval)) by (compute);
                    assert(rate.minor_units_per_hour < 0);
                        assert(decision_from_signal_spec(signal_value, interval, quote) == Decision::Match(PricedComponent::Unpriced(UnpricedReason::InvalidRate))) by (compute);
                    }
                    return Decision::Match(PricedComponent::Unpriced(UnpricedReason::InvalidRate));
                }
                if rate.unit != PriceUnit::Hours {
                    proof! {
                        reveal(decision_from_signal_spec);
                        reveal(interval_matches_spec);
                        assert(quote == PriceQuote::Bound(bound));
                        assert(rate.minor_units_per_hour >= 0);
                        assert(interval == Some(actual));
                        assert(interval_matches_spec(actual, bound.interval));
                        assert(decision_from_signal_spec(signal_value, interval, quote) == Decision::Match(PricedComponent::Unpriced(UnpricedReason::UnitMismatch))) by (compute);
                    }
                    return Decision::Match(PricedComponent::Unpriced(
                        UnpricedReason::UnitMismatch,
                    ));
                }
                let Some(minor_units) = rate
                    .minor_units_per_hour
                    .checked_mul(i128::from(actual.buckets))
                else {
                    proof! {
                        reveal(decision_from_signal_spec);
                        reveal(interval_matches_spec);
                        assert(rate.minor_units_per_hour >= 0);
                        assert(rate.unit == PriceUnit::Hours);
                        assert(interval == Some(actual));
                        assert(interval_matches_spec(actual, bound.interval));
                        assert(rate.minor_units_per_hour.checked_mul(actual.buckets as i128) == None);
                        assert(decision_from_signal_spec(signal_value, interval, quote) == Decision::Match(PricedComponent::Unpriced(UnpricedReason::AmountOverflow))) by (compute);
                    }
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
                    proof! {
                        reveal(decision_from_signal_spec);
                        reveal(interval_matches_spec);
                        assert(quote == PriceQuote::Bound(bound));
                        assert(rate.unit == PriceUnit::Hours);
                        assert(interval == Some(actual));
                        assert(interval_matches_spec(actual, bound.interval));
                        assert(decision_from_signal_spec(signal_value, interval, quote) == Decision::Unknown(UnknownReason::InvalidPrice)) by (compute);
                    }
                    return Decision::Unknown(UnknownReason::InvalidPrice);
                }
                Decision::Match(PricedComponent::Priced(bound.amount))
            }
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_spec(check, evidence, quote),))]
pub fn decide(check: CheckId, evidence: Evidence, quote: PriceQuote) -> Decision {
    proof! {
        reveal(decision_spec);
        reveal(signal_spec);
        reveal(required_signal_spec);
        reveal(common_signal_spec);
        reveal(policy_spec);
        reveal(provenance_matches_spec);
        reveal(kind_matches_spec);
        reveal(interval_signal_spec);
        reveal(duration_matches_spec);
        reveal(signal_measurement_spec);
        reveal(decision_from_signal_spec);
    }
    let signal_value = signal(check, &evidence);
    decide_from_signal(signal_value, evidence.interval, quote)
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn priced_amount_spec(decision: Decision) -> Option<PriceAmount> {
        match decision {
            Decision::Match(PricedComponent::Priced(amount)) => Some(amount),
            _ => None,
        }
    }
}

impl Decision {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(
        inventory_verus,
        verus_spec(result => ensures result == priced_amount_spec(self))
    )]
    pub const fn priced_amount(self) -> Option<PriceAmount> {
        proof! { reveal(priced_amount_spec); }
        match self {
            Decision::Match(PricedComponent::Priced(amount)) => Some(amount),
            _ => None,
        }
    }
}
