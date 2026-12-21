use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
    Exclusion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingReason {
    StaleAmiBackingChain,
    DuplicatePolicySchedules,
    ProtectedResource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredicateObserved {
    NewestAgeDays(i64),
    AgeThresholdDays(i64),
    DuplicateCount(i64),
    DuplicateThreshold(i64),
    ScheduleValuesDistinct,
    ScheduleValuesIdentical,
    Unprotected,
    Protected(ProtectionState),
    ChainEmpty,
    ChainFresh,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse {
        observed: PredicateObserved,
        threshold_or_counterexample: PredicateObserved,
    },
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingField {
    ChainWindowStart,
    ChainWindowEnd,
    ChainCompleteness,
    ChainEntries,
    NewestSnapshot,
    PlanWindowStart,
    PlanWindowEnd,
    BackupPlanWindowEnd,
    BackupPlanEntries,
    BackupPlanScheduleSet,
    ScheduleValue,
    DuplicateCount,
    ProtectionState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEvidence(MissingField),
    ConflictingEvidence,
    IncompleteCoverage {
        source: &'static str,
        window_end_epoch_day: i64,
    },
    InvalidObservation {
        newest_epoch_day: i64,
        lookback_epoch_day: i64,
    },
    ArithmeticOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        class: FindingClass,
        reason: FindingReason,
    },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    /// AMI lineage proves neither billable incremental EBS snapshot quantity nor a matching dated regional tiered offer.
    NoProvenBilledQuantityOrApplicableCatalogQuote,
    /// Schedule duplication is configuration hygiene, not a billed quantity.
    NoBilledQuantityForScheduleCount,
    /// Default for every non-finding and exclusion outcome.
    NoVerifiedOpportunity,
}

/// Current policy signals support no billed-quantity or quote-backed claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    NoEconomicClaim(NoEconomicClaimReason),
}

/// Advisory action only; never executed against the resource.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    OwnerReviewStaleAmiChain,
    OwnerReviewDuplicateSchedules,
}

/// One subject's full evidence, including its explicit UTC observation window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wbackup03Evidence {
    pub kind: ResourceKind,
    pub subject_id: String,
    pub window_start_epoch_day: Observed<i64>,
    pub window_end_epoch_day: Observed<i64>,
    pub newest_snapshot_epoch_day: Observed<i64>,
    pub chain_complete: Observed<bool>,
    pub chain_nonempty: Observed<bool>,
    pub entries_complete: Observed<bool>,
    pub schedules_complete: Observed<bool>,
    /// Known(true) only when complete rule entries prove a repeated identical frequency/expression pair;
    /// Known(false) is a complete counterexample showing no such pair.
    pub schedule_value: Observed<bool>,
    /// Number of complete Backup Plan rule entries evaluated for the schedule pair.
    pub occurrence_count: Observed<i64>,
    pub protection: Observed<ProtectionState>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSummary {
    pub subject_id: String,
    pub newest_snapshot_present: bool,
    /// Newest snapshot age, or the actual lookback-window age for an empty chain.
    pub newest_age_days: Option<i64>,
    pub occurrence_count: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub id: CheckId,
    pub disposition: Disposition,
    pub evidence: EvidenceSummary,
    pub economic_effect: EconomicEffect,
    pub remediation: Option<Remediation>,
}
