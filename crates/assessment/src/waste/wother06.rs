//! wother06 — Other waste: unused Amazon MQ broker and idle DocumentDB cluster.
//!
//! Pure, deterministic, table-driven; no I/O, no pricing. A hygiene flag alone
//! never produces a billing claim: an idle finding is explicitly unpriced and
//! carries only the stable check ID and evidence. Missing required evidence
//! (dependency scope, 30-day observation interval, the evidenced signal)
//! yields an explicit not-assessed outcome, never a zero, a negative, or a
//! savings claim. An active counterexample (signal above threshold on the
//! required window) never matches. Metric values and thresholds use thousandths
//! of each declared unit, so fractional CPU values cannot round down into idle.
//!
//! Each check ID is isolated: a resource only ever matches the check whose
//! eligible kind it actually is. Both IDs share one evidence contract: scope
//! proven for the subject, a complete 30-day observation window, and the
//! check's evidenced signal in the expected unit. Protection or retention
//! flags do not change the idle verdict — they block only downstream cleanup
//! guidance, so the module keeps them as provenance on the finding, not as a
//! gate on matching.
//!
//! There is no cfg-gated algorithm mirror: types and constants are defined
//! once via the `wother_codes!` wrapper (the `fact_codes!` pattern), and both
//! Verus and cargo compile the same single `classify` body, which is verified
//! against `classify_spec`. The current-only savings projection is exercised
//! through the real report consumer, `crate::report::csv::savings`, with `None`
//! amounts: the hygiene flag never fabricates a priced amount and unknown is
//! never recast as zero.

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
    /// AWS/AmazonMQ: CurrentConnectionsCount Maximum, milli-count per day.
    Connections,
    /// AWS/DocDB: CPUUtilization Maximum, milli-percent.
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
    /// Idle threshold in thousandths of the declared signal unit.
    pub idle_threshold_milli: i64,
    pub lookback_days: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub kind: ResourceKind,
    /// The dependency scope is proven to be this subject's own scope.
    pub scope_matches: bool,
    pub signal: Signal,
    pub unit: SignalUnit,
    /// Exact AWS namespace/metric/statistic identity validated at intake.
    pub metric: MetricId,
    /// Days of observations actually present in the window.
    pub observed_days: u16,
    /// Every day of the lookback was observed and none were partial.
    pub window_complete: bool,
    /// Maximum daily aggregate in thousandths of its declared unit; None = absent.
    pub max_value: Option<i64>,
    /// A delete-protection or backup-retention flag is active. Provenance
    /// only: it never turns an idle finding into a non-finding or a priced one.
    pub protected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NotAssessedReason {
    /// Dependency scope unproven for this subject.
    MissingScope,
    /// The required lookback interval is absent or partial.
    MissingInterval,
    /// The evidenced signal itself is absent.
    MissingSignal,
    /// A different signal or unit was supplied.
    WrongSignal,
    InvalidValue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Classification {
    /// The check's hygiene conditions hold. Explicitly unpriced.
    FindingUnpriced,
    NotAssessed(NotAssessedReason),
    /// The signal proves activity above the threshold on the window.
    NotEligible,
}

/// MQ: zero concurrent connections every day of the lookback.
pub const LOOKBACK_DAYS: u16 = 30;
pub const MQ_IDLE_THRESHOLD: i64 = flux_core::MQ_IDLE_THRESHOLD;
/// DocumentDB: CPU utilization at most 1 percent every day of the lookback.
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

/// Return cleanup guidance only for a confirmed idle finding with no active
/// protection or retention flag; uncertainty never yields an action.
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

/// Ordered policy rows, with an explicit identity per resource kind.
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
#[cfg_attr(inventory_verus, verus_spec(result => requires rule == rule_for_spec(id), ensures
    result == kinds_match(rule, ev),
))]
#[cfg_attr(flux, flux::sig(fn(id: CheckId, rule: Rule, ev: Evidence) -> bool))]
fn kind_matches_for_check(id: CheckId, rule: Rule, ev: Evidence) -> bool {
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
        assert(result == kinds_match(rule, ev));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires rule == rule_for_spec(id), ensures
    result == interval_complete(rule, ev),
))]
#[cfg_attr(flux, flux::sig(fn(id: CheckId, rule: Rule, ev: Evidence) -> bool))]
fn interval_complete_for_check(id: CheckId, rule: Rule, ev: Evidence) -> bool {
    let result = ev.window_complete && ev.observed_days == rule.lookback_days;
    #[cfg(all(inventory_verus, not(flux)))]
    proof! {
        reveal(interval_complete);
        assert(result == interval_complete(rule, ev));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires rule == rule_for_spec(id), ensures
    result == signal_matches(rule, ev),
))]
#[cfg_attr(flux, flux::sig(fn(id: CheckId, rule: Rule, ev: Evidence) -> bool))]
fn signal_matches_for_check(id: CheckId, rule: Rule, ev: Evidence) -> bool {
    let result = matches!(
        (
            rule.signal,
            ev.signal,
            rule.unit,
            ev.unit,
            rule.metric,
            ev.metric
        ),
        (
            Signal::Connections,
            Signal::Connections,
            SignalUnit::Count,
            SignalUnit::Count,
            MetricId::AmazonMqCurrentConnectionsMaximum,
            MetricId::AmazonMqCurrentConnectionsMaximum
        ) | (
            Signal::CpuPercent,
            Signal::CpuPercent,
            SignalUnit::Percent,
            SignalUnit::Percent,
            MetricId::DocumentDbCpuUtilizationMaximum,
            MetricId::DocumentDbCpuUtilizationMaximum
        )
    );
    #[cfg(all(inventory_verus, not(flux)))]
    proof! {
        reveal(signal_matches);
        assert(result == signal_matches(rule, ev));
    }
    result
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(id, ev),
))]
#[cfg_attr(flux, flux::sig(fn(id: CheckId, ev: Evidence) -> Classification))]
pub fn classify(id: CheckId, ev: Evidence) -> Classification {
    let rule = rule_for(id);
    #[cfg(all(inventory_verus, not(flux)))]
    proof! {
        assert(rule == rule_for_spec(id));
    }
    if !kind_matches_for_check(id, rule, ev) {
        return Classification::NotEligible;
    }
    if !ev.scope_matches {
        return Classification::NotAssessed(NotAssessedReason::MissingScope);
    }
    if !interval_complete_for_check(id, rule, ev) {
        return Classification::NotAssessed(NotAssessedReason::MissingInterval);
    }
    if !signal_matches_for_check(id, rule, ev) {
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
    /// Hygiene findings are unpriced by construction: the check never yields
    /// an amount, so a consumer may only pass `None` for these.
    pub const fn is_unpriced_finding(self) -> bool {
        matches!(self, Classification::FindingUnpriced)
    }

    /// Missing evidence is unknown, never a zero and never proof of completion.
    pub const fn is_not_assessed(self) -> bool {
        matches!(self, Classification::NotAssessed(_))
    }
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnusedMqBroker => "wother06.unused_mq_broker",
            Self::IdleDocumentDbCluster => "wother06.idle_documentdb_cluster",
        }
    }

    /// The inventory kinds this ID can ever match; any other kind is
    /// not-eligible, so a check never fabricates a match for the wrong kind.
    pub const fn eligible_kinds(self) -> &'static [&'static str] {
        match self {
            Self::UnusedMqBroker => &["AWS::AmazonMQ::Broker"],
            Self::IdleDocumentDbCluster => &["AWS::DocDB::DBCluster"],
        }
    }

    /// AWS source and evidenced signal per check.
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
            _ => Self::Field,
        }
    }
}

#[cfg(all(test, not(flux)))]
#[path = "wother06_tests.rs"]
mod tests;
