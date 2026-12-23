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
    NewestAmiAgeDays(i64),
    LiveLaunchTemplateReference,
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
    AmiCreationDate,
    LaunchTemplateReferences,
    PlanWindowStart,
    PlanWindowEnd,
    BackupPlanWindowEnd,
    BackupPlanEntries,
    BackupPlanScheduleSet,
    SchedulePairs,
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
    NoProvenBilledQuantityOrApplicableCatalogQuote,
    NoBilledQuantityForScheduleCount,
    NoVerifiedOpportunity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    NoEconomicClaim(NoEconomicClaimReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    OwnerReviewStaleAmiChain,
    OwnerReviewDuplicateSchedules,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupSchedulePair {
    pub rule_id: String,
    pub vault_id: String,
    pub resource_selector_id: String,
    pub frequency: String,
    pub expression: String,
    pub retention_days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wbackup03Evidence {
    pub kind: ResourceKind,
    pub subject_id: String,
    pub window_start_epoch_day: Observed<i64>,
    pub window_end_epoch_day: Observed<i64>,
    pub newest_snapshot_epoch_day: Observed<i64>,
    /// Newest CreationDate among the AMI and parent AMIs in the fully observed chain.
    pub newest_ami_creation_epoch_day: Observed<i64>,
    /// True when any current launch-template version still references a chain AMI.
    pub live_launch_template_reference: Observed<bool>,
    pub chain_complete: Observed<bool>,
    pub chain_nonempty: Observed<bool>,
    pub entries_complete: Observed<bool>,
    pub schedules_complete: Observed<bool>,
    pub schedule_pairs: Observed<Vec<BackupSchedulePair>>,
    pub protection: Observed<ProtectionState>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSummary {
    pub subject_id: String,
    pub newest_snapshot_present: bool,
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
