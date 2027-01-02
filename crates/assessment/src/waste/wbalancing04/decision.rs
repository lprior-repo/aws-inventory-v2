#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckId {
    OrphanedClassicLb,
    NonprodOffHoursLb,
}

impl CheckId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OrphanedClassicLb => "balancing.orphaned_classic_lb",
            Self::NonprodOffHoursLb => "balancing.nonprod_off_hours_lb",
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
    ClassicElbAndDns,
    AppOrNetworkElbAndSchedule,
    Other,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Provenance {
    ClassicElbAndDns,
    LoadBalancerAndSchedule,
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
#[cfg_attr(flux, flux::refined_by(start_ms: int, end_ms: int, daily_buckets: int, complete: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    #[cfg_attr(flux, flux::field(i64[start_ms]))]
    pub start_ms: i64,
    #[cfg_attr(flux, flux::field(i64[end_ms]))]
    pub end_ms: i64,
    #[cfg_attr(flux, flux::field(u32[daily_buckets]))]
    pub daily_buckets: u32,
    #[cfg_attr(flux, flux::field(bool[complete]))]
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
    pub registered_targets: Option<u64>,
    pub dns_service_references: Option<u64>,
    pub dependency_scope: Option<DependencyScope>,
    pub protection: Protection,
    pub retention: Retention,
    pub schedule_off_hours_per_day: Option<[u8; 30]>,
    pub health_check_only: bool,
    pub standby: bool,
    pub ha_dr_exception: bool,
    pub business_hours_exception: bool,
    pub active_counterexample: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub check: CheckId,
    pub lookback_days: u8,
    pub expected_daily_buckets: u32,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_MS: i64 = 2_592_000_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_DAYS: u8 = 30;
#[cfg_attr(inventory_verus, verus_verify)]
pub const DAILY_BUCKETS: u32 = 30;
#[cfg_attr(inventory_verus, verus_verify)]
pub const OFF_HOURS_MIN: u8 = 12;
#[cfg_attr(inventory_verus, verus_verify)]
pub const OFF_HOURS_MAX: u8 = 24;

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICIES: [Policy; 2] = [
    Policy {
        check: CheckId::OrphanedClassicLb,
        lookback_days: LOOKBACK_DAYS,
        expected_daily_buckets: DAILY_BUCKETS,
    },
    Policy {
        check: CheckId::NonprodOffHoursLb,
        lookback_days: LOOKBACK_DAYS,
        expected_daily_buckets: DAILY_BUCKETS,
    },
];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(check)))]
#[must_use]
pub const fn policy(check: CheckId) -> Policy {
    match check {
        CheckId::OrphanedClassicLb => POLICIES[0],
        CheckId::NonprodOffHoursLb => POLICIES[1],
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingSubject,
    MissingEvidenceId,
    MissingProvenance,
    MissingSource,
    MissingInterval,
    InvalidInterval,
    IncompleteInterval,
    MissingDependencyScope,
    IncompleteDependencyScope,
    MissingRegisteredTargets,
    MissingDnsServiceReferences,
    MissingEnvironment,
    MissingSchedule,
    InvalidSchedule,
    UnknownProtection,
    UnknownRetention,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    WrongKind,
    WrongSource,
    WrongEnvironment,
    RegisteredTargets,
    DependencyReferences,
    OffHoursBelowMinimum,
    ActiveCounterexample,
    ExcludedRole,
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
pub enum Decision {
    Match,
    NoMatch(NoMatchReason),
    Unknown(UnknownReason),
    Blocked(BlockedReason),
}

pub use self::decide_from_signal as decide;

#[cfg_attr(flux, flux::sig(fn(interval: Interval) -> bool{v: v == (interval.start_ms >= 0 && interval.end_ms > interval.start_ms && interval.end_ms - interval.start_ms == 2_592_000_000 && interval.complete && interval.daily_buckets == 30)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_matches_spec(interval)))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "start_ms is nonnegative and end_ms is greater, so the difference cannot overflow; Flux and Verus specify this same difference"
)]
#[must_use]
pub fn interval_matches(interval: Interval) -> bool {
    interval.start_ms >= 0
        && interval.end_ms > interval.start_ms
        && interval.end_ms - interval.start_ms == LOOKBACK_MS
        && interval.complete
        && interval.daily_buckets == DAILY_BUCKETS
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn schedule_qualifies(schedule: [u8; 30]) -> bool {
    schedule.iter().all(|hours| off_hours_qualifies(*hours))
}

#[cfg(not(inventory_verus))]
fn schedule_is_valid(schedule: &[u8; 30]) -> bool {
    schedule.iter().all(|hours| *hours <= 24)
}

#[cfg(inventory_verus)]
verus! {
    pub fn schedule_qualifies(schedule: [u8; 30]) -> (result: bool)
        ensures result == schedule_qualifies_spec(schedule)
    {
        let mut day: usize = 0;
        while day < 30
            invariant
                day <= 30 && forall|prior: int| 0 <= prior < day ==> off_hours_qualifies_spec(schedule[prior]),
            decreases 30 - day,
        {
            if !off_hours_qualifies(schedule[day]) {
                assert(!schedule_qualifies_spec(schedule));
                return false;
            }
            day += 1;
        }
        true
    }

    fn schedule_is_valid(schedule: [u8; 30]) -> (result: bool)
        ensures result == forall|day: int| 0 <= day < 30 ==> schedule[day] <= 24
    {
        let mut day: usize = 0;
        while day < 30
            invariant
                day <= 30 && forall|prior: int| 0 <= prior < day ==> schedule[prior] <= 24,
            decreases 30 - day,
        {
            if schedule[day] > 24 {
                assert(!(forall|prior: int| 0 <= prior < 30 ==> schedule[prior] <= 24)) by {
                    assert(0 <= day < 30);
                }
                return false;
            }
            day += 1;
        }
        true
    }
}

#[cfg_attr(flux, flux::sig(fn(hours: u8) -> bool{v: v == (12 <= hours && hours <= 24)}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == off_hours_qualifies_spec(hours)))]
#[allow(
    clippy::manual_range_contains,
    reason = "explicit bounds keep the Flux and Verus refinements direct; RangeInclusive::contains is opaque to Flux"
)]
pub fn off_hours_qualifies(hours: u8) -> bool {
    hours >= OFF_HOURS_MIN && hours <= OFF_HOURS_MAX
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == required_identity_signal_spec(*evidence)))]
fn required_identity_signal(evidence: &Evidence) -> Option<Signal> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(required_identity_signal_spec);
    }
    if !evidence.subject_present {
        return Some(Signal::Unknown(UnknownReason::MissingSubject));
    }
    if !evidence.evidence_id_present {
        return Some(Signal::Unknown(UnknownReason::MissingEvidenceId));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == source_signal_spec(check, *evidence)))]
fn source_signal(check: CheckId, evidence: &Evidence) -> Option<Signal> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(source_signal_spec);
    }
    let (provenance, source) = match (evidence.provenance, evidence.source) {
        (None, _) | (Some(Provenance::Unknown), _) => {
            return Some(Signal::Unknown(UnknownReason::MissingProvenance));
        }
        (_, None) | (_, Some(AwsSource::Unknown)) => {
            return Some(Signal::Unknown(UnknownReason::MissingSource));
        }
        (Some(provenance), Some(source)) => (provenance, source),
    };
    let valid_source = matches!(
        (check, provenance, source),
        (
            CheckId::OrphanedClassicLb,
            Provenance::ClassicElbAndDns,
            AwsSource::ClassicElbAndDns
        ) | (
            CheckId::NonprodOffHoursLb,
            Provenance::LoadBalancerAndSchedule,
            AwsSource::AppOrNetworkElbAndSchedule,
        )
    );
    if !valid_source {
        return Some(Signal::NoMatch(NoMatchReason::WrongSource));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == kind_signal_spec(check, *evidence)))]
fn kind_signal(check: CheckId, evidence: &Evidence) -> Option<Signal> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(kind_signal_spec);
    }
    if matches!(evidence.kind, Kind::Unknown) {
        return Some(Signal::Unknown(UnknownReason::ConflictingEvidence));
    }
    let expected_kind = matches!(
        (check, evidence.kind),
        (CheckId::OrphanedClassicLb, Kind::Classic)
            | (
                CheckId::NonprodOffHoursLb,
                Kind::Application | Kind::Network
            )
    );
    if !expected_kind {
        return Some(Signal::NoMatch(NoMatchReason::WrongKind));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == identity_signal_spec(check, *evidence)))]
fn identity_signal(check: CheckId, evidence: &Evidence) -> Option<Signal> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(identity_signal_spec);
        reveal(required_identity_signal_spec);
        reveal(source_signal_spec);
        reveal(kind_signal_spec);
    }
    let required = required_identity_signal(evidence);
    if let Some(signal) = required {
        return Some(signal);
    }
    let source = source_signal(check, evidence);
    if let Some(signal) = source {
        return Some(signal);
    }
    kind_signal(check, evidence)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_signal_spec(*evidence)))]
fn interval_signal(evidence: &Evidence) -> Option<Signal> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(interval_signal_spec);
        reveal(interval_matches_spec);
    }
    let Some(interval) = evidence.interval else {
        return Some(Signal::Unknown(UnknownReason::MissingInterval));
    };
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        return Some(Signal::Unknown(UnknownReason::InvalidInterval));
    }
    if !interval.complete || !interval_matches(interval) {
        return Some(Signal::Unknown(UnknownReason::IncompleteInterval));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == protection_signal_spec(*evidence)))]
fn protection_signal(evidence: &Evidence) -> Option<Signal> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(protection_signal_spec);
    }
    if matches!(evidence.protection, Protection::Unknown) {
        return Some(Signal::Unknown(UnknownReason::UnknownProtection));
    }
    if matches!(evidence.retention, Retention::Unknown) {
        return Some(Signal::Unknown(UnknownReason::UnknownRetention));
    }
    if matches!(evidence.protection, Protection::Enabled) {
        return Some(Signal::Blocked(BlockedReason::Protection));
    }
    if matches!(evidence.retention, Retention::Enabled) {
        return Some(Signal::Blocked(BlockedReason::Retention));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == exclusion_signal_spec(check, *evidence)))]
fn exclusion_signal(check: CheckId, evidence: &Evidence) -> Option<Signal> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(exclusion_signal_spec);
    }
    let business_hours_excluded = matches!(
        (check, evidence.business_hours_exception),
        (CheckId::NonprodOffHoursLb, true)
    );
    if evidence.health_check_only
        || evidence.standby
        || evidence.ha_dr_exception
        || business_hours_excluded
    {
        return Some(Signal::NoMatch(NoMatchReason::ExcludedRole));
    }
    if evidence.active_counterexample {
        return Some(Signal::NoMatch(NoMatchReason::ActiveCounterexample));
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligibility_signal_spec(check, *evidence)))]
fn eligibility_signal(check: CheckId, evidence: &Evidence) -> Option<Signal> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(eligibility_signal_spec);
        reveal(interval_signal_spec);
        reveal(protection_signal_spec);
        reveal(exclusion_signal_spec);
    }
    let interval = interval_signal(evidence);
    if let Some(signal) = interval {
        return Some(signal);
    }
    let protection = protection_signal(evidence);
    if let Some(signal) = protection {
        return Some(signal);
    }
    exclusion_signal(check, evidence)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == check_signal_spec(check, *evidence)))]
fn check_signal(check: CheckId, evidence: &Evidence) -> Signal {
    #[cfg(inventory_verus)]
    proof! {
        reveal(check_signal_spec);
        reveal(classic_signal_spec);
        reveal(offhours_signal_spec);
    }
    match check {
        CheckId::OrphanedClassicLb => classic_signal(evidence),
        CheckId::NonprodOffHoursLb => offhours_signal(evidence),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classic_signal_spec(*evidence)))]
fn classic_signal(evidence: &Evidence) -> Signal {
    #[cfg(inventory_verus)]
    proof! {
        reveal(classic_signal_spec);
    }
    match evidence.dependency_scope {
        None => return Signal::Unknown(UnknownReason::MissingDependencyScope),
        Some(DependencyScope::Partial) => {
            return Signal::Unknown(UnknownReason::IncompleteDependencyScope);
        }
        Some(DependencyScope::Complete) => {}
    }
    let Some(targets) = evidence.registered_targets else {
        return Signal::Unknown(UnknownReason::MissingRegisteredTargets);
    };
    if targets > 0 {
        return Signal::NoMatch(NoMatchReason::RegisteredTargets);
    }
    let Some(references) = evidence.dns_service_references else {
        return Signal::Unknown(UnknownReason::MissingDnsServiceReferences);
    };
    if references > 0 {
        return Signal::NoMatch(NoMatchReason::DependencyReferences);
    }
    Signal::Match
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == offhours_signal_spec(*evidence)))]
fn offhours_signal(evidence: &Evidence) -> Signal {
    #[cfg(inventory_verus)]
    proof! {
        reveal(offhours_signal_spec);
        reveal(schedule_qualifies_spec);
        reveal(off_hours_qualifies_spec);
    }
    let Some(environment) = evidence.environment else {
        return Signal::Unknown(UnknownReason::MissingEnvironment);
    };
    match environment {
        Environment::Production => return Signal::NoMatch(NoMatchReason::WrongEnvironment),
        Environment::Nonproduction => {}
    }
    let Some(schedule) = evidence.schedule_off_hours_per_day else {
        return Signal::Unknown(UnknownReason::MissingSchedule);
    };
    #[cfg(not(inventory_verus))]
    let schedule_valid = schedule_is_valid(&schedule);
    #[cfg(inventory_verus)]
    let schedule_valid = schedule_is_valid(schedule);
    if !schedule_valid {
        return Signal::Unknown(UnknownReason::InvalidSchedule);
    }
    if !schedule_qualifies(schedule) {
        return Signal::NoMatch(NoMatchReason::OffHoursBelowMinimum);
    }
    Signal::Match
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == signal_spec(check, *evidence)))]
#[must_use]
pub fn signal(check: CheckId, evidence: &Evidence) -> Signal {
    #[cfg(inventory_verus)]
    proof! {
        reveal(signal_spec);
        reveal(identity_signal_spec);
        reveal(eligibility_signal_spec);
        reveal(check_signal_spec);
    }
    let identity = identity_signal(check, evidence);
    if let Some(signal) = identity {
        return signal;
    }
    let eligibility = eligibility_signal(check, evidence);
    if let Some(signal) = eligibility {
        return signal;
    }
    check_signal(check, evidence)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_spec(signal_value)))]
#[must_use]
pub const fn decide_from_signal(signal_value: Signal) -> Decision {
    match signal_value {
        Signal::Match => Decision::Match,
        Signal::NoMatch(reason) => Decision::NoMatch(reason),
        Signal::Unknown(reason) => Decision::Unknown(reason),
        Signal::Blocked(reason) => Decision::Blocked(reason),
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn policy_spec(check: CheckId) -> Policy {
        match check {
            CheckId::OrphanedClassicLb => Policy {
                check,
                lookback_days: LOOKBACK_DAYS,
                expected_daily_buckets: DAILY_BUCKETS,
            },
            CheckId::NonprodOffHoursLb => Policy {
                check,
                lookback_days: LOOKBACK_DAYS,
                expected_daily_buckets: DAILY_BUCKETS,
            },
        }
    }

    pub open spec fn interval_matches_spec(interval: Interval) -> bool {
        interval.start_ms >= 0
            && interval.end_ms > interval.start_ms
            && interval.end_ms as int - interval.start_ms as int == LOOKBACK_MS as int
            && interval.complete
            && interval.daily_buckets == DAILY_BUCKETS
    }

    pub open spec fn schedule_qualifies_spec(schedule: [u8; 30]) -> bool {
        forall|day: int| 0 <= day < 30 ==> OFF_HOURS_MIN <= schedule[day] && schedule[day] <= OFF_HOURS_MAX
    }

    pub open spec fn off_hours_qualifies_spec(hours: u8) -> bool {
        OFF_HOURS_MIN <= hours && hours <= OFF_HOURS_MAX
    }

    pub open spec fn required_identity_signal_spec(evidence: Evidence) -> Option<Signal> {
        if !evidence.subject_present {
            Some(Signal::Unknown(UnknownReason::MissingSubject))
        } else if !evidence.evidence_id_present {
            Some(Signal::Unknown(UnknownReason::MissingEvidenceId))
        } else {
            None
        }
    }

    pub open spec fn source_signal_spec(check: CheckId, evidence: Evidence) -> Option<Signal> {
        match (evidence.provenance, evidence.source) {
            (None, _) | (Some(Provenance::Unknown), _) => {
                Some(Signal::Unknown(UnknownReason::MissingProvenance))
            }
            (_, None) | (_, Some(AwsSource::Unknown)) => {
                Some(Signal::Unknown(UnknownReason::MissingSource))
            }
            (Some(provenance), Some(source)) => {
                let valid_source = match check {
                    CheckId::OrphanedClassicLb => {
                        provenance == Provenance::ClassicElbAndDns
                            && source == AwsSource::ClassicElbAndDns
                    }
                    CheckId::NonprodOffHoursLb => {
                        provenance == Provenance::LoadBalancerAndSchedule
                            && source == AwsSource::AppOrNetworkElbAndSchedule
                    }
                };
                if valid_source {
                    None
                } else {
                    Some(Signal::NoMatch(NoMatchReason::WrongSource))
                }
            }
        }
    }

    pub open spec fn kind_signal_spec(check: CheckId, evidence: Evidence) -> Option<Signal> {
        if evidence.kind == Kind::Unknown {
            Some(Signal::Unknown(UnknownReason::ConflictingEvidence))
        } else {
            let kind_matches = match check {
                CheckId::OrphanedClassicLb => evidence.kind == Kind::Classic,
                CheckId::NonprodOffHoursLb => {
                    evidence.kind == Kind::Application || evidence.kind == Kind::Network
                }
            };
            if kind_matches {
                None
            } else {
                Some(Signal::NoMatch(NoMatchReason::WrongKind))
            }
        }
    }

    pub open spec fn identity_signal_spec(check: CheckId, evidence: Evidence) -> Option<Signal> {
        match required_identity_signal_spec(evidence) {
            Some(signal) => Some(signal),
            None => match source_signal_spec(check, evidence) {
                Some(signal) => Some(signal),
                None => kind_signal_spec(check, evidence),
            },
        }
    }

    pub open spec fn interval_signal_spec(evidence: Evidence) -> Option<Signal> {
        match evidence.interval {
            None => Some(Signal::Unknown(UnknownReason::MissingInterval)),
            Some(interval) => {
                if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
                    Some(Signal::Unknown(UnknownReason::InvalidInterval))
                } else if !interval.complete || !interval_matches_spec(interval) {
                    Some(Signal::Unknown(UnknownReason::IncompleteInterval))
                } else {
                    None
                }
            }
        }
    }

    pub open spec fn protection_signal_spec(evidence: Evidence) -> Option<Signal> {
        if evidence.protection == Protection::Unknown {
            Some(Signal::Unknown(UnknownReason::UnknownProtection))
        } else if evidence.retention == Retention::Unknown {
            Some(Signal::Unknown(UnknownReason::UnknownRetention))
        } else if evidence.protection == Protection::Enabled {
            Some(Signal::Blocked(BlockedReason::Protection))
        } else if evidence.retention == Retention::Enabled {
            Some(Signal::Blocked(BlockedReason::Retention))
        } else {
            None
        }
    }

    pub open spec fn exclusion_signal_spec(check: CheckId, evidence: Evidence) -> Option<Signal> {
        if evidence.health_check_only
            || evidence.standby
            || evidence.ha_dr_exception
            || (check == CheckId::NonprodOffHoursLb && evidence.business_hours_exception)
        {
            Some(Signal::NoMatch(NoMatchReason::ExcludedRole))
        } else if evidence.active_counterexample {
            Some(Signal::NoMatch(NoMatchReason::ActiveCounterexample))
        } else {
            None
        }
    }

    pub open spec fn eligibility_signal_spec(check: CheckId, evidence: Evidence) -> Option<Signal> {
        match interval_signal_spec(evidence) {
            Some(signal) => Some(signal),
            None => match protection_signal_spec(evidence) {
                Some(signal) => Some(signal),
                None => exclusion_signal_spec(check, evidence),
            },
        }
    }

    pub open spec fn classic_signal_spec(evidence: Evidence) -> Signal {
        match evidence.dependency_scope {
            None => Signal::Unknown(UnknownReason::MissingDependencyScope),
            Some(DependencyScope::Partial) => {
                Signal::Unknown(UnknownReason::IncompleteDependencyScope)
            }
            Some(DependencyScope::Complete) => match evidence.registered_targets {
                None => Signal::Unknown(UnknownReason::MissingRegisteredTargets),
                Some(targets) if targets > 0 => Signal::NoMatch(NoMatchReason::RegisteredTargets),
                Some(_) => match evidence.dns_service_references {
                    None => Signal::Unknown(UnknownReason::MissingDnsServiceReferences),
                    Some(references) if references > 0 => {
                        Signal::NoMatch(NoMatchReason::DependencyReferences)
                    }
                    Some(_) => Signal::Match,
                },
            },
        }
    }

    pub open spec fn offhours_signal_spec(evidence: Evidence) -> Signal {
        match evidence.environment {
            None => Signal::Unknown(UnknownReason::MissingEnvironment),
            Some(Environment::Production) => Signal::NoMatch(NoMatchReason::WrongEnvironment),
            Some(Environment::Nonproduction) => match evidence.schedule_off_hours_per_day {
                None => Signal::Unknown(UnknownReason::MissingSchedule),
                Some(schedule) if exists|day: int| 0 <= day < 30 && schedule[day] > 24 => {
                    Signal::Unknown(UnknownReason::InvalidSchedule)
                }
                Some(schedule) if !schedule_qualifies_spec(schedule) => {
                    Signal::NoMatch(NoMatchReason::OffHoursBelowMinimum)
                }
                Some(_) => Signal::Match,
            },
        }
    }

    pub open spec fn check_signal_spec(check: CheckId, evidence: Evidence) -> Signal {
        match check {
            CheckId::OrphanedClassicLb => classic_signal_spec(evidence),
            CheckId::NonprodOffHoursLb => offhours_signal_spec(evidence),
        }
    }

    pub open spec fn signal_spec(check: CheckId, evidence: Evidence) -> Signal {
        match identity_signal_spec(check, evidence) {
            Some(signal) => signal,
            None => match eligibility_signal_spec(check, evidence) {
                Some(signal) => signal,
                None => check_signal_spec(check, evidence),
            },
        }
    }

    pub open spec fn decision_spec(signal_value: Signal) -> Decision {
        match signal_value {
            Signal::Match => Decision::Match,
            Signal::NoMatch(reason) => Decision::NoMatch(reason),
            Signal::Unknown(reason) => Decision::Unknown(reason),
            Signal::Blocked(reason) => Decision::Blocked(reason),
        }
    }
}
