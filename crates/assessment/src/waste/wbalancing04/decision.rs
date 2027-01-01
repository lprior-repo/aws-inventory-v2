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
#[allow(clippy::arithmetic_side_effects)]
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
fn schedule_is_valid(schedule: [u8; 30]) -> bool {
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
#[allow(clippy::manual_range_contains)]
pub fn off_hours_qualifies(hours: u8) -> bool {
    hours >= OFF_HOURS_MIN && hours <= OFF_HOURS_MAX
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == signal_spec(check, *evidence)))]
#[must_use]
pub fn signal(check: CheckId, evidence: &Evidence) -> Signal {
    #[cfg(inventory_verus)]
    proof! {
        reveal(signal_spec);
        reveal(interval_matches_spec);
        reveal(schedule_qualifies_spec);
        reveal(off_hours_qualifies_spec);
    }
    if !evidence.subject_present {
        return Signal::Unknown(UnknownReason::MissingSubject);
    }
    if !evidence.evidence_id_present {
        return Signal::Unknown(UnknownReason::MissingEvidenceId);
    }
    let (provenance, source) = match (evidence.provenance, evidence.source) {
        (None, _) | (Some(Provenance::Unknown), _) => {
            return Signal::Unknown(UnknownReason::MissingProvenance);
        }
        (_, None) | (_, Some(AwsSource::Unknown)) => {
            return Signal::Unknown(UnknownReason::MissingSource);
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
        return Signal::NoMatch(NoMatchReason::WrongSource);
    }
    let expected_kind = matches!(
        (check, evidence.kind),
        (CheckId::OrphanedClassicLb, Kind::Classic)
            | (
                CheckId::NonprodOffHoursLb,
                Kind::Application | Kind::Network
            )
    );
    if matches!(evidence.kind, Kind::Unknown) {
        return Signal::Unknown(UnknownReason::ConflictingEvidence);
    }
    if !expected_kind {
        return Signal::NoMatch(NoMatchReason::WrongKind);
    }
    let Some(interval) = evidence.interval else {
        return Signal::Unknown(UnknownReason::MissingInterval);
    };
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        return Signal::Unknown(UnknownReason::InvalidInterval);
    }
    if !interval.complete || !interval_matches(interval) {
        return Signal::Unknown(UnknownReason::IncompleteInterval);
    }
    if matches!(evidence.protection, Protection::Unknown) {
        return Signal::Unknown(UnknownReason::UnknownProtection);
    }
    if matches!(evidence.retention, Retention::Unknown) {
        return Signal::Unknown(UnknownReason::UnknownRetention);
    }
    if matches!(evidence.protection, Protection::Enabled) {
        return Signal::Blocked(BlockedReason::Protection);
    }
    if matches!(evidence.retention, Retention::Enabled) {
        return Signal::Blocked(BlockedReason::Retention);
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
        return Signal::NoMatch(NoMatchReason::ExcludedRole);
    }
    if evidence.active_counterexample {
        return Signal::NoMatch(NoMatchReason::ActiveCounterexample);
    }
    match check {
        CheckId::OrphanedClassicLb => {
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
        }
        CheckId::NonprodOffHoursLb => {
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
            if !schedule_is_valid(schedule) {
                return Signal::Unknown(UnknownReason::InvalidSchedule);
            }
            if !schedule_qualifies(schedule) {
                return Signal::NoMatch(NoMatchReason::OffHoursBelowMinimum);
            }
        }
    }
    Signal::Match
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

    pub open spec fn signal_spec(check: CheckId, evidence: Evidence) -> Signal {
        if !evidence.subject_present {
            Signal::Unknown(UnknownReason::MissingSubject)
        } else if !evidence.evidence_id_present {
            Signal::Unknown(UnknownReason::MissingEvidenceId)
        } else {
            match (evidence.provenance, evidence.source) {
                (None, _) | (Some(Provenance::Unknown), _) => {
                    Signal::Unknown(UnknownReason::MissingProvenance)
                }
                (_, None) | (_, Some(AwsSource::Unknown)) => {
                    Signal::Unknown(UnknownReason::MissingSource)
                }
                (Some(provenance), Some(source)) => {
                    let expected_source = match check {
                        CheckId::OrphanedClassicLb => AwsSource::ClassicElbAndDns,
                        CheckId::NonprodOffHoursLb => AwsSource::AppOrNetworkElbAndSchedule,
                    };
                    let expected_provenance = match check {
                        CheckId::OrphanedClassicLb => Provenance::ClassicElbAndDns,
                        CheckId::NonprodOffHoursLb => Provenance::LoadBalancerAndSchedule,
                    };
                    if source != expected_source || provenance != expected_provenance {
                        Signal::NoMatch(NoMatchReason::WrongSource)
                    } else if evidence.kind == Kind::Unknown {
                        Signal::Unknown(UnknownReason::ConflictingEvidence)
                    } else {
                        let kind_matches = match check {
                            CheckId::OrphanedClassicLb => evidence.kind == Kind::Classic,
                            CheckId::NonprodOffHoursLb => evidence.kind == Kind::Application || evidence.kind == Kind::Network,
                        };
                        if !kind_matches {
                            Signal::NoMatch(NoMatchReason::WrongKind)
                        } else {
                            match evidence.interval {
                                None => Signal::Unknown(UnknownReason::MissingInterval),
                                Some(interval) => {
                                    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
                                        Signal::Unknown(UnknownReason::InvalidInterval)
                                    } else if !interval_matches_spec(interval) {
                                        Signal::Unknown(UnknownReason::IncompleteInterval)
                                    } else if evidence.protection == Protection::Unknown {
                                        Signal::Unknown(UnknownReason::UnknownProtection)
                                    } else if evidence.retention == Retention::Unknown {
                                        Signal::Unknown(UnknownReason::UnknownRetention)
                                    } else if evidence.protection == Protection::Enabled {
                                        Signal::Blocked(BlockedReason::Protection)
                                    } else if evidence.retention == Retention::Enabled {
                                        Signal::Blocked(BlockedReason::Retention)
                                    } else if evidence.health_check_only || evidence.standby || evidence.ha_dr_exception || (check == CheckId::NonprodOffHoursLb && evidence.business_hours_exception) {
                                        Signal::NoMatch(NoMatchReason::ExcludedRole)
                                    } else if evidence.active_counterexample {
                                        Signal::NoMatch(NoMatchReason::ActiveCounterexample)
                                    } else {
                                        match check {
                                            CheckId::OrphanedClassicLb => match evidence.dependency_scope {
                                                None => Signal::Unknown(UnknownReason::MissingDependencyScope),
                                                Some(DependencyScope::Partial) => Signal::Unknown(UnknownReason::IncompleteDependencyScope),
                                                Some(DependencyScope::Complete) => match evidence.registered_targets {
                                                    None => Signal::Unknown(UnknownReason::MissingRegisteredTargets),
                                                    Some(targets) if targets > 0 => Signal::NoMatch(NoMatchReason::RegisteredTargets),
                                                    Some(_) => match evidence.dns_service_references {
                                                        None => Signal::Unknown(UnknownReason::MissingDnsServiceReferences),
                                                        Some(references) if references > 0 => Signal::NoMatch(NoMatchReason::DependencyReferences),
                                                        Some(_) => Signal::Match,
                                                    },
                                                },
                                            },
                                            CheckId::NonprodOffHoursLb => match evidence.environment {
                                                None => Signal::Unknown(UnknownReason::MissingEnvironment),
                                                Some(Environment::Production) => Signal::NoMatch(NoMatchReason::WrongEnvironment),
                                                Some(Environment::Nonproduction) => match evidence.schedule_off_hours_per_day {
                                                    None => Signal::Unknown(UnknownReason::MissingSchedule),
                                                    Some(schedule) if exists|day: int| 0 <= day < 30 && schedule[day] > 24 => Signal::Unknown(UnknownReason::InvalidSchedule),
                                                    Some(schedule) if !schedule_qualifies_spec(schedule) => Signal::NoMatch(NoMatchReason::OffHoursBelowMinimum),
                                                    Some(_) => Signal::Match,
                                                },
                                            },
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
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
