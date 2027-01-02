macro_rules! wother_codes {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wother06/flux_core.rs"]
mod flux_core;

wother_codes! {
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    UnusedMqBroker,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    IdleDocumentDbCluster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    AmazonMqBroker,
    DocumentDbCluster,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Connections,
    CpuPercent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalUnit {
    Count,
    Percent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricId {
    AmazonMqCurrentConnectionsMaximum,
    DocumentDbCpuUtilizationMaximum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: CheckId,
    pub kind: ResourceKind,
    pub signal: Signal,
    pub unit: SignalUnit,
    pub metric: MetricId,
    pub idle_threshold_milli: i64,
    pub lookback_days: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub kind: ResourceKind,
    pub scope_matches: bool,
    pub signal: Signal,
    pub unit: SignalUnit,
    pub metric: MetricId,
    pub observed_days: u16,
    pub window_complete: bool,
    pub max_value: Option<i64>,
    pub protected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotAssessedReason {
    MissingScope,
    MissingInterval,
    MissingSignal,
    WrongSignal,
    InvalidValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Classification {
    FindingUnpriced,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

pub const LOOKBACK_DAYS: u16 = 30;
pub const MQ_IDLE_THRESHOLD: i64 = flux_core::MQ_IDLE_THRESHOLD;
pub const DOCDB_IDLE_THRESHOLD: i64 = 1;
pub const DOCDB_IDLE_THRESHOLD_MILLI: i64 = flux_core::DOCDB_IDLE_THRESHOLD_MILLI;
}

#[cfg(inventory_verus)]
verus! {
pub open spec fn rule_for_spec(id: CheckId) -> Rule
    decreases id,
{
    match id {
        CheckId::UnusedMqBroker => Rule {
            id: CheckId::UnusedMqBroker,
            kind: ResourceKind::AmazonMqBroker,
            signal: Signal::Connections,
            unit: SignalUnit::Count,
            metric: MetricId::AmazonMqCurrentConnectionsMaximum,
            idle_threshold_milli: MQ_IDLE_THRESHOLD,
            lookback_days: LOOKBACK_DAYS,
        },
        CheckId::IdleDocumentDbCluster => Rule {
            id: CheckId::IdleDocumentDbCluster,
            kind: ResourceKind::DocumentDbCluster,
            signal: Signal::CpuPercent,
            unit: SignalUnit::Percent,
            metric: MetricId::DocumentDbCpuUtilizationMaximum,
            idle_threshold_milli: DOCDB_IDLE_THRESHOLD_MILLI,
            lookback_days: LOOKBACK_DAYS,
        },
    }
}

pub open spec fn kinds_match(rule: Rule, ev: Evidence) -> bool {
    rule.kind == ev.kind
}

pub open spec fn signal_matches(rule: Rule, ev: Evidence) -> bool {
    rule.signal == ev.signal && rule.unit == ev.unit && rule.metric == ev.metric
}

pub open spec fn interval_complete(rule: Rule, ev: Evidence) -> bool {
    ev.window_complete && ev.observed_days == rule.lookback_days
}

pub open spec fn scope_proven(ev: Evidence) -> bool {
    ev.scope_matches
}

pub open spec fn idle_measurement_for_id(id: CheckId, value: int) -> bool {
    match id {
        CheckId::UnusedMqBroker => value >= 0 && value <= 0,
        CheckId::IdleDocumentDbCluster => value >= 0 && value <= 1000,
    }
}

pub open spec fn classify_spec(id: CheckId, ev: Evidence) -> Classification {
    let rule = rule_for_spec(id);
    if !kinds_match(rule, ev) {
        Classification::NotEligible
    } else if !scope_proven(ev) {
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    } else if !interval_complete(rule, ev) {
        Classification::NotAssessed(NotAssessedReason::MissingInterval)
    } else if !signal_matches(rule, ev) {
        Classification::NotAssessed(NotAssessedReason::WrongSignal)
    } else {
        match ev.max_value {
            None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
            Some(v) if v < 0 => Classification::NotAssessed(NotAssessedReason::InvalidValue),
            Some(v) if !idle_measurement_for_id(id, v as int) => Classification::NotEligible,
            Some(_) => Classification::FindingUnpriced,
        }
    }
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == rule_for_spec(id),
    result.kind == rule_for_spec(id).kind,
    result.signal == rule_for_spec(id).signal,
    result.unit == rule_for_spec(id).unit,
    result.metric == rule_for_spec(id).metric,
    result.idle_threshold_milli == rule_for_spec(id).idle_threshold_milli,
    result.lookback_days == rule_for_spec(id).lookback_days,
    rule_for_spec(id).kind == match id {
        CheckId::UnusedMqBroker => ResourceKind::AmazonMqBroker,
        CheckId::IdleDocumentDbCluster => ResourceKind::DocumentDbCluster,
    },
    rule_for_spec(id).signal == match id {
        CheckId::UnusedMqBroker => Signal::Connections,
        CheckId::IdleDocumentDbCluster => Signal::CpuPercent,
    },
    rule_for_spec(id).unit == match id {
        CheckId::UnusedMqBroker => SignalUnit::Count,
        CheckId::IdleDocumentDbCluster => SignalUnit::Percent,
    },
    rule_for_spec(id).metric == match id {
        CheckId::UnusedMqBroker => MetricId::AmazonMqCurrentConnectionsMaximum,
        CheckId::IdleDocumentDbCluster => MetricId::DocumentDbCpuUtilizationMaximum,
    },
    rule_for_spec(id).idle_threshold_milli == match id {
        CheckId::UnusedMqBroker => MQ_IDLE_THRESHOLD,
        CheckId::IdleDocumentDbCluster => DOCDB_IDLE_THRESHOLD_MILLI,
    },
    rule_for_spec(id).lookback_days == LOOKBACK_DAYS,
    result.kind == match id {
        CheckId::UnusedMqBroker => ResourceKind::AmazonMqBroker,
        CheckId::IdleDocumentDbCluster => ResourceKind::DocumentDbCluster,
    },
    result.signal == match id {
        CheckId::UnusedMqBroker => Signal::Connections,
        CheckId::IdleDocumentDbCluster => Signal::CpuPercent,
    },
    result.unit == match id {
        CheckId::UnusedMqBroker => SignalUnit::Count,
        CheckId::IdleDocumentDbCluster => SignalUnit::Percent,
    },
    result.metric == match id {
        CheckId::UnusedMqBroker => MetricId::AmazonMqCurrentConnectionsMaximum,
        CheckId::IdleDocumentDbCluster => MetricId::DocumentDbCpuUtilizationMaximum,
    },
    result.idle_threshold_milli == match id {
        CheckId::UnusedMqBroker => MQ_IDLE_THRESHOLD,
        CheckId::IdleDocumentDbCluster => DOCDB_IDLE_THRESHOLD_MILLI,
    },
    result.lookback_days == LOOKBACK_DAYS,
))]
#[cfg_attr(flux, flux::sig(fn(id: CheckId) -> Rule))]
#[must_use]
pub const fn rule_for(id: CheckId) -> Rule {
    match id {
        CheckId::UnusedMqBroker => Rule {
            id: CheckId::UnusedMqBroker,
            kind: ResourceKind::AmazonMqBroker,
            signal: Signal::Connections,
            unit: SignalUnit::Count,
            metric: MetricId::AmazonMqCurrentConnectionsMaximum,
            idle_threshold_milli: MQ_IDLE_THRESHOLD,
            lookback_days: LOOKBACK_DAYS,
        },
        CheckId::IdleDocumentDbCluster => Rule {
            id: CheckId::IdleDocumentDbCluster,
            kind: ResourceKind::DocumentDbCluster,
            signal: Signal::CpuPercent,
            unit: SignalUnit::Percent,
            metric: MetricId::DocumentDbCpuUtilizationMaximum,
            idle_threshold_milli: DOCDB_IDLE_THRESHOLD_MILLI,
            lookback_days: LOOKBACK_DAYS,
        },
    }
}

pub const RULES: [Rule; 2] = [
    rule_for(CheckId::UnusedMqBroker),
    rule_for(CheckId::IdleDocumentDbCluster),
];

#[must_use]
pub fn cleanup_guidance(check: CheckId, evidence: &Evidence) -> Option<&'static str> {
    if evidence.protected || !matches!(classify(check, *evidence), Classification::FindingUnpriced)
    {
        return None;
    }
    match check {
        CheckId::UnusedMqBroker => Some("Review dependencies before deleting the unused broker."),
        CheckId::IdleDocumentDbCluster => {
            Some("Review retention and dependencies before deleting the idle cluster.")
        }
    }
}

#[must_use]
pub const fn rules() -> &'static [Rule; 2] {
    &RULES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match check {
        CheckId::UnusedMqBroker => value == 0,
        CheckId::IdleDocumentDbCluster => value >= 0 && value <= DOCDB_IDLE_THRESHOLD_MILLI,
    },
    result == idle_measurement_for_id(check, value as int),
))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@code], value: i64) -> bool[if code == 0 { value == 0 } else { value >= 0 && value <= 1_000 }]))]
pub(crate) fn signal_is_idle_for_check(check: CheckId, value: i64) -> bool {
    match check {
        CheckId::UnusedMqBroker => flux_core::mq_signal_is_idle(value),
        CheckId::IdleDocumentDbCluster => flux_core::docdb_signal_is_idle(value),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == kinds_match(*rule, *ev),
))]
#[cfg_attr(flux, flux::sig(fn(rule: &Rule, ev: &Evidence) -> bool))]
fn kind_matches_for_check(rule: &Rule, ev: &Evidence) -> bool {
    let result = matches!(
        (rule.kind, ev.kind),
        (ResourceKind::AmazonMqBroker, ResourceKind::AmazonMqBroker)
            | (
                ResourceKind::DocumentDbCluster,
                ResourceKind::DocumentDbCluster
            )
            | (ResourceKind::Other, ResourceKind::Other)
    );
    #[cfg(all(inventory_verus, not(flux)))]
    proof! {
        reveal(kinds_match);
        assert(result == kinds_match(*rule, *ev));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == interval_complete(*rule, *ev),
))]
#[cfg_attr(flux, flux::sig(fn(rule: &Rule, ev: &Evidence) -> bool))]
fn interval_complete_for_check(rule: &Rule, ev: &Evidence) -> bool {
    let result = ev.window_complete && ev.observed_days == rule.lookback_days;
    #[cfg(all(inventory_verus, not(flux)))]
    proof! {
        reveal(interval_complete);
        assert(result == interval_complete(*rule, *ev));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == signal_matches(*rule, *ev),
))]
#[cfg_attr(flux, flux::sig(fn(rule: &Rule, ev: &Evidence) -> bool))]
fn signal_matches_for_check(rule: &Rule, ev: &Evidence) -> bool {
    let result = matches!(
        (rule.signal, ev.signal),
        (Signal::Connections, Signal::Connections) | (Signal::CpuPercent, Signal::CpuPercent)
    ) && matches!(
        (rule.unit, ev.unit),
        (SignalUnit::Count, SignalUnit::Count) | (SignalUnit::Percent, SignalUnit::Percent)
    ) && matches!(
        (rule.metric, ev.metric),
        (
            MetricId::AmazonMqCurrentConnectionsMaximum,
            MetricId::AmazonMqCurrentConnectionsMaximum
        ) | (
            MetricId::DocumentDbCpuUtilizationMaximum,
            MetricId::DocumentDbCpuUtilizationMaximum
        )
    );
    #[cfg(all(inventory_verus, not(flux)))]
    proof! {
        reveal(signal_matches);
        assert(result == signal_matches(*rule, *ev));
    }
    result
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(id, ev),
))]
#[cfg_attr(flux, flux::sig(fn(id: CheckId, ev: Evidence) -> Classification))]
#[must_use]
pub fn classify(id: CheckId, ev: Evidence) -> Classification {
    let rule = rule_for(id);
    #[cfg(all(inventory_verus, not(flux)))]
    proof! {
        assert(rule == rule_for_spec(id));
    }
    if !kind_matches_for_check(&rule, &ev) {
        return Classification::NotEligible;
    }
    if !ev.scope_matches {
        return Classification::NotAssessed(NotAssessedReason::MissingScope);
    }
    if !interval_complete_for_check(&rule, &ev) {
        return Classification::NotAssessed(NotAssessedReason::MissingInterval);
    }
    if !signal_matches_for_check(&rule, &ev) {
        return Classification::NotAssessed(NotAssessedReason::WrongSignal);
    }
    match ev.max_value {
        None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
        Some(v) if v < 0 => Classification::NotAssessed(NotAssessedReason::InvalidValue),
        Some(v) if !signal_is_idle_for_check(id, v) => Classification::NotEligible,
        Some(_) => Classification::FindingUnpriced,
    }
}
impl Classification {
    #[must_use]
    pub const fn is_unpriced_finding(self) -> bool {
        matches!(self, Classification::FindingUnpriced)
    }

    #[must_use]
    pub const fn is_not_assessed(self) -> bool {
        matches!(self, Classification::NotAssessed(_))
    }
}

impl CheckId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnusedMqBroker => "wother06.unused_mq_broker",
            Self::IdleDocumentDbCluster => "wother06.idle_documentdb_cluster",
        }
    }

    #[must_use]
    pub const fn eligible_kinds(self) -> &'static [&'static str] {
        match self {
            Self::UnusedMqBroker => &["AWS::AmazonMQ::Broker"],
            Self::IdleDocumentDbCluster => &["AWS::DocDB::DBCluster"],
        }
    }

    #[must_use]
    pub const fn evidenced_signal(self) -> &'static str {
        match self {
            Self::UnusedMqBroker => "AWS/AmazonMQ CurrentConnectionsCount Maximum (Count)",
            Self::IdleDocumentDbCluster => "AWS/DocDB CPUUtilization Maximum (Percent)",
        }
    }
}

#[cfg(not(any(inventory_verus, flux)))]
#[path = "wother06_observation.rs"]
pub mod observation;
#[cfg(not(any(inventory_verus, flux)))]
#[path = "wother06_projection.rs"]
pub mod projection;

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Debug, PartialEq, Eq)]
pub enum FactBuildError {
    Envelope,
    Field,
}

#[cfg(not(any(inventory_verus, flux)))]
impl std::fmt::Display for FactBuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::Envelope => "envelope inconsistent",
            Self::Field => "field rejected",
        };
        f.write_str(name)
    }
}

#[cfg(not(any(inventory_verus, flux)))]
impl std::error::Error for FactBuildError {}

#[cfg(not(any(inventory_verus, flux)))]
impl From<crate::evidence::fact::FactError> for FactBuildError {
    fn from(error: crate::evidence::fact::FactError) -> Self {
        match error {
            crate::evidence::fact::FactError::EnvelopeInconsistent { .. } => Self::Envelope,
            crate::evidence::fact::FactError::EmptyField { .. }
            | crate::evidence::fact::FactError::FieldTooLong { .. }
            | crate::evidence::fact::FactError::InvalidObservationTime
            | crate::evidence::fact::FactError::ConfidenceOutOfRange { .. }
            | crate::evidence::fact::FactError::BasisCodeConflict { .. }
            | crate::evidence::fact::FactError::ConflictingReview { .. }
            | crate::evidence::fact::FactError::LogFull { .. }
            | crate::evidence::fact::FactError::ProvenanceFull { .. }
            | crate::evidence::fact::FactError::InvalidReplayFull { .. }
            | crate::evidence::fact::FactError::AllocationFailed
            | crate::evidence::fact::FactError::AggregateObservation
            | crate::evidence::fact::FactError::RevokedObservation
            | crate::evidence::fact::FactError::UnverifiedKnownZero
            | crate::evidence::fact::FactError::OutputTooSmall { .. }
            | crate::evidence::fact::FactError::ConflictingObservation { .. } => Self::Field,
        }
    }
}

#[cfg(all(test, not(flux)))]
#[path = "wother06_tests.rs"]
mod tests;
