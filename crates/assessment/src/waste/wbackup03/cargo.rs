#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per Backup waste check owned by this slice.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// An AMI whose backing snapshot chain is older than the strict age
    /// policy constant.
    StaleAmiBackingChain,
    /// A Backup Plan whose schedule is duplicated across ≥ 2 plan entries.
    DuplicatePolicySchedules,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// The exact registered literal ID for this check.
    pub const fn as_str(self) -> &'static str {
        match self {
            CheckId::StaleAmiBackingChain => "backup.stale_ami_backing_chain",
            CheckId::DuplicatePolicySchedules => "backup.duplicate_policy_schedules",
        }
    }
}

/// Resource kinds this slice distinguishes; each kind matches exactly one
/// check ID, which is what keeps the two checks isolated per subject.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    AmiBackingChain,
    BackupPlan,
}

/// Every source observation carries an explicit state; absent or partial is
/// never interpreted as zero, unused, unprotected or stale.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}

/// Protection and retention state of the subject from the authoritative
/// sources. `Unprotected` is the only state that permits a waste finding;
/// every protected state is an exclusion finding with no cleanup guidance.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    LegalHold,
    VaultLock,
    RetainedPolicy,
}

/// Strict versioned policy constants.
pub use flux_core::{DUPLICATE_SCHEDULE_COUNT, STALE_AMI_AGE_DAYS};
pub const DUPLICATE_SCHEDULE_LOOKBACK_DAYS: i64 = 30;

/// Versioned policy metadata used by the native dispatcher and reports.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: CheckId,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub account_region_scope: &'static str,
    pub evidence_unit: &'static str,
    pub signal: &'static str,
    pub threshold: i64,
    pub lookback_days: i64,
    pub exclusions: &'static str,
    pub economic_limit: &'static str,
    pub pricing_authority: &'static str,
    pub pricing_source: &'static str,
    pub pricing_effective_date: &'static str,
    pub pricing_unit: &'static str,
    pub pricing_currency: &'static str,
    pub pricing_scope: &'static str,
    pub remediation: Remediation,
}

#[cfg(not(inventory_verus))]
pub const POLICY_SPECS: [PolicySpec; 2] = [
    PolicySpec {
        id: CheckId::StaleAmiBackingChain,
        eligible_kind: ResourceKind::AmiBackingChain,
        aws_source: AMI_CHAIN_SOURCE,
        account_region_scope: "per AWS account and EC2 region; AMI and every referenced EBS snapshot must share the collected scope",
        evidence_unit: "elapsed UTC days; backing-chain identity is AMI ID -> EBS snapshot IDs",
        signal: "complete AMI-to-EBS backing chain and newest backing snapshot StartTime age; classify at or above the strict UTC age threshold",
        threshold: STALE_AMI_AGE_DAYS,
        lookback_days: STALE_AMI_AGE_DAYS,
        exclusions: "incomplete AMI/snapshot chain, missing UTC boundary or protection state, legal hold, Vault Lock, retained policy; finding is hygiene only",
        economic_limit: "no proven billed incremental snapshot bytes or matching dated regional tier offer; do not claim savings",
        pricing_authority: "none established; no savings assertion",
        pricing_source: "none applicable until billable incremental EBS snapshot quantity is proven",
        pricing_effective_date: "not applicable; no offer selected",
        pricing_unit: "none; snapshot age is not a billed storage quantity",
        pricing_currency: "none; no monetary conversion performed",
        pricing_scope: "none; account, region and storage tier offer applicability are unestablished",
        remediation: Remediation::OwnerReviewStaleAmiChain,
    },
    PolicySpec {
        id: CheckId::DuplicatePolicySchedules,
        eligible_kind: ResourceKind::BackupPlan,
        aws_source: PLAN_SCHEDULE_SOURCE,
        account_region_scope: "per AWS account and AWS Backup region; only plans and rules collected completely within the scope",
        evidence_unit: "identical frequency-and-expression rule pairs per plan, counted across distinct entries",
        signal: "complete ListBackupPlans pages and GetBackupPlan rule schedules; exact same frequency-and-expression pair count across plan entries",
        threshold: DUPLICATE_SCHEDULE_COUNT,
        lookback_days: DUPLICATE_SCHEDULE_LOOKBACK_DAYS,
        exclusions: "incomplete ListBackupPlans/GetBackupPlan pagination or UTC observation window, missing schedule or protection state, legal hold, Vault Lock, retained policy; duplicate count is not a billed quantity",
        economic_limit: "configuration hygiene only; rule-pair count is not an AWS Backup billed quantity",
        pricing_authority: "none established; no savings assertion",
        pricing_source: "none applicable; schedule count is not an AWS Backup billed quantity",
        pricing_effective_date: "not applicable; no offer selected",
        pricing_unit: "none; duplicate plan rules do not prove billable usage",
        pricing_currency: "none; no monetary conversion performed",
        pricing_scope: "none; no billed AWS Backup usage scope selected",
        remediation: Remediation::OwnerReviewDuplicateSchedules,
    },
];

#[cfg(not(inventory_verus))]
pub fn policy_for(check: CheckId) -> Option<&'static PolicySpec> {
    POLICY_SPECS.iter().find(|policy| policy.id == check)
}

/// AWS APIs represented in the policy signals; adapters must establish the listed pagination and UTC interval.
#[cfg(not(inventory_verus))]
pub const AMI_CHAIN_SOURCE: &str = "EC2 DescribeImages (ImageId, BlockDeviceMappings.Ebs.SnapshotId, CreationDate); DescribeSnapshots (SnapshotId, StartTime)";
#[cfg(not(inventory_verus))]
pub const PLAN_SCHEDULE_SOURCE: &str = "AWS Backup ListBackupPlans (pagination); GetBackupPlan (Rules.ScheduleExpression, Rules.ScheduleFrequency)";

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreOutcome {
    /// Stale chain age in UTC days; an empty chain uses the verified window age
    /// only after complete AMI and snapshot lineage was observed for the full interval.
    Waste {
        age_days: i64,
    },
    ExclusionProtected {
        state: ProtectionState,
    },
    /// The chain has backups but the newest one is younger than the age
    /// constant.
    BelowAgeThreshold {
        newest_age_days: i64,
    },
    /// A schedule appears fewer than two times in the plan.
    UniqueSchedule {
        occurrence_count: i64,
    },
    /// The AMI's backing chain was sampled but covers less than the full
    /// observation window.
    IncompleteChainCoverage {
        window_end_epoch_day: i64,
    },
    /// The plan's entry list was sampled but covers less than the full
    /// observation window.
    IncompletePlanCoverage {
        window_end_epoch_day: i64,
    },
    /// The plan's schedule value list was sampled but covers less than the
    /// full observation window.
    IncompleteScheduleCoverage {
        window_end_epoch_day: i64,
    },
    MissingChainWindowStart,
    MissingChainWindowEnd,
    MissingChainCompleteness,
    MissingChainEntries,
    MissingNewestSnapshot,
    MissingPlanWindowStart,
    MissingBackupPlanWindowEnd,
    MissingBackupPlanEntries,
    MissingBackupPlanSchedules,
    MissingScheduleValue,
    DistinctScheduleValue,
    MissingDuplicateCount,
    MissingProtectionState,
    /// A backing snapshot lies outside the admissible observation interval.
    InvalidObservation {
        newest_epoch_day: i64,
        lookback_epoch_day: i64,
    },
    /// Checked date arithmetic exceeded the public observation range.
    ArithmeticOverflow,
}

// Keep executable classifiers and their specifications available under both
// cfgs; the proof re-exports them through this deployed module.
#[cfg(inventory_verus)]
mod specs;
#[cfg(inventory_verus)]
pub use specs::*;

#[cfg(not(inventory_verus))]
mod native_types;

#[path = "flux_core.rs"]
mod flux_core;

#[cfg(not(inventory_verus))]
pub use native_types::*;

/// Pure age computation bounded to the representable public summary type.
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(age_from_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == age_from_spec(day, window_end),
    result.is_some() == (0 <= window_end as int - day as int
        && window_end as int - day as int <= i64::MAX as int),
    result.is_some() ==> result->Some_0 as int == window_end as int - day as int,
))]
fn age_from(day: i64, window_end: i64) -> Option<i64> {
    let age = window_end.checked_sub(day)?;
    if age >= 0 { Some(age) } else { None }
}

/// Classifies chain age only within the explicitly observed interval.
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_stale_ami_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_stale_ami_spec(
        newest_epoch_day,
        window_start,
        window_end,
        chain_complete,
        chain_nonempty,
        protection,
    ),
))]
pub fn classify_stale_ami(
    newest_epoch_day: Observed<i64>,
    window_start: Observed<i64>,
    window_end: Observed<i64>,
    chain_complete: Observed<bool>,
    chain_nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let (start, end) = match (window_start, window_end) {
        (Observed::Known(start), Observed::Known(end)) if start <= end => (start, end),
        (Observed::Known(start), Observed::Known(end)) => {
            return CoreOutcome::InvalidObservation {
                newest_epoch_day: start,
                lookback_epoch_day: end,
            };
        }
        (Observed::Missing | Observed::Partial, _) => return CoreOutcome::MissingChainWindowStart,
        (_, Observed::Missing | Observed::Partial) => return CoreOutcome::MissingChainWindowEnd,
    };
    // The age rule is meaningful only after an entire 90-day UTC interval was observed.
    if i128::from(end) - i128::from(start) < i128::from(STALE_AMI_AGE_DAYS) {
        return CoreOutcome::IncompleteChainCoverage {
            window_end_epoch_day: end,
        };
    }
    match chain_complete {
        Observed::Known(true) => {
            classify_complete_chain(newest_epoch_day, start, end, chain_nonempty, protection)
        }
        Observed::Known(false) => CoreOutcome::IncompleteChainCoverage {
            window_end_epoch_day: end,
        },
        Observed::Missing | Observed::Partial => CoreOutcome::MissingChainCompleteness,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_complete_chain_spec(newest, start, end, nonempty, protection),
))]
fn classify_complete_chain(
    newest: Observed<i64>,
    start: i64,
    end: i64,
    nonempty: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match nonempty {
        Observed::Known(false) => classify_empty_chain(start, end, protection),
        Observed::Known(true) => classify_newest_snapshot(newest, start, end, protection),
        Observed::Missing | Observed::Partial => CoreOutcome::MissingChainEntries,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_empty_chain_spec(start, end, protection),
))]
fn classify_empty_chain(
    start: i64,
    end: i64,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match protection {
        Observed::Known(ProtectionState::Unprotected) => match age_from(start, end) {
            Some(age) => CoreOutcome::Waste { age_days: age },
            None => CoreOutcome::ArithmeticOverflow,
        },
        Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
        Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_newest_snapshot_spec(newest, start, end, protection),
))]
fn classify_newest_snapshot(
    newest: Observed<i64>,
    start: i64,
    end: i64,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let day = match newest {
        Observed::Known(day) if day <= end => day,
        Observed::Known(day) => {
            return CoreOutcome::InvalidObservation {
                newest_epoch_day: day,
                lookback_epoch_day: start,
            };
        }
        Observed::Missing | Observed::Partial => return CoreOutcome::MissingNewestSnapshot,
    };
    let age = match age_from(day, end) {
        Some(age) => age,
        None => return CoreOutcome::ArithmeticOverflow,
    };
    match protection {
        Observed::Known(ProtectionState::Unprotected)
            if flux_core::stale_ami_age_is_eligible(age) =>
        {
            CoreOutcome::Waste { age_days: age }
        }
        Observed::Known(ProtectionState::Unprotected) => CoreOutcome::BelowAgeThreshold {
            newest_age_days: age,
        },
        Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
        Observed::Missing | Observed::Partial => CoreOutcome::MissingProtectionState,
    }
}

/// Duplicate-schedules core with fail-closed evidence ordering. `schedule_value`
/// means the complete rule set has sufficient evidence to determine whether
/// its frequency/expression pair is repeated, never a billed quantity. `Known(false)`
/// is an active counterexample; absent or partial is explicitly not assessed.
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_duplicate_schedules_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_duplicate_schedules_spec(
        window_start,
        window_end,
        entries_complete,
        schedules_complete,
        schedule_value,
        occurrence_count,
        protection,
    ),
))]
pub fn classify_duplicate_schedules(
    window_start: Observed<i64>,
    window_end: Observed<i64>,
    entries_complete: Observed<bool>,
    schedules_complete: Observed<bool>,
    schedule_value: Observed<bool>,
    occurrence_count: Observed<i64>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    let (start, end) = match (window_start, window_end) {
        (Observed::Known(start), Observed::Known(end)) if start <= end => (start, end),
        (Observed::Known(start), Observed::Known(end)) => {
            return CoreOutcome::InvalidObservation {
                newest_epoch_day: start,
                lookback_epoch_day: end,
            };
        }
        (Observed::Missing | Observed::Partial, _) => return CoreOutcome::MissingPlanWindowStart,
        (_, Observed::Missing | Observed::Partial) => {
            return CoreOutcome::MissingBackupPlanWindowEnd;
        }
    };
    // The contract requires a 30-day complete collection window before comparing plan rules.
    if i128::from(end) - i128::from(start) < i128::from(DUPLICATE_SCHEDULE_LOOKBACK_DAYS) {
        return CoreOutcome::IncompletePlanCoverage {
            window_end_epoch_day: end,
        };
    }
    match entries_complete {
        Observed::Missing | Observed::Partial => CoreOutcome::MissingBackupPlanEntries,
        Observed::Known(false) => CoreOutcome::IncompletePlanCoverage {
            window_end_epoch_day: end,
        },
        Observed::Known(true) => match schedules_complete {
            Observed::Missing | Observed::Partial => CoreOutcome::MissingBackupPlanSchedules,
            Observed::Known(false) => CoreOutcome::IncompleteScheduleCoverage {
                window_end_epoch_day: end,
            },
            Observed::Known(true) => match schedule_value {
                Observed::Missing | Observed::Partial => CoreOutcome::MissingScheduleValue,
                Observed::Known(false) => CoreOutcome::DistinctScheduleValue,
                Observed::Known(true) => match occurrence_count {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingDuplicateCount,
                    Observed::Known(n) if !flux_core::duplicate_schedule_count_is_valid(n) => {
                        CoreOutcome::InvalidObservation {
                            newest_epoch_day: n,
                            lookback_epoch_day: 1,
                        }
                    }
                    Observed::Known(n) if !flux_core::duplicate_schedule_count_is_eligible(n) => {
                        CoreOutcome::UniqueSchedule {
                            occurrence_count: n,
                        }
                    }
                    Observed::Known(_) => match protection {
                        Observed::Missing | Observed::Partial => {
                            CoreOutcome::MissingProtectionState
                        }
                        Observed::Known(ProtectionState::Unprotected) => {
                            CoreOutcome::Waste { age_days: 0 }
                        }
                        Observed::Known(state) => CoreOutcome::ExclusionProtected { state },
                    },
                },
            },
        },
    }
}

#[cfg(not(inventory_verus))]
mod native {
    use super::*;

    fn finding_reason_for(check: CheckId) -> FindingReason {
        match check {
            CheckId::StaleAmiBackingChain => FindingReason::StaleAmiBackingChain,
            CheckId::DuplicatePolicySchedules => FindingReason::DuplicatePolicySchedules,
        }
    }

    fn remediation_for(check: CheckId, outcome: &CoreOutcome) -> Option<Remediation> {
        match outcome {
            CoreOutcome::Waste { .. } => match check {
                CheckId::StaleAmiBackingChain => Some(Remediation::OwnerReviewStaleAmiChain),
                CheckId::DuplicatePolicySchedules => {
                    Some(Remediation::OwnerReviewDuplicateSchedules)
                }
            },
            CoreOutcome::ExclusionProtected { .. }
            | CoreOutcome::BelowAgeThreshold { .. }
            | CoreOutcome::DistinctScheduleValue
            | CoreOutcome::UniqueSchedule { .. }
            | CoreOutcome::IncompleteChainCoverage { .. }
            | CoreOutcome::IncompletePlanCoverage { .. }
            | CoreOutcome::IncompleteScheduleCoverage { .. }
            | CoreOutcome::MissingChainWindowStart
            | CoreOutcome::MissingChainWindowEnd
            | CoreOutcome::MissingChainCompleteness
            | CoreOutcome::MissingChainEntries
            | CoreOutcome::MissingNewestSnapshot
            | CoreOutcome::MissingPlanWindowStart
            | CoreOutcome::MissingBackupPlanWindowEnd
            | CoreOutcome::MissingBackupPlanEntries
            | CoreOutcome::MissingBackupPlanSchedules
            | CoreOutcome::MissingScheduleValue
            | CoreOutcome::MissingDuplicateCount
            | CoreOutcome::MissingProtectionState
            | CoreOutcome::InvalidObservation { .. }
            | CoreOutcome::ArithmeticOverflow => None,
        }
    }

    fn effect_for(check: CheckId, outcome: &CoreOutcome) -> EconomicEffect {
        match (check, outcome) {
            (CheckId::StaleAmiBackingChain, CoreOutcome::Waste { .. }) => {
                EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoProvenBilledQuantityOrApplicableCatalogQuote,
                )
            }
            (CheckId::DuplicatePolicySchedules, CoreOutcome::Waste { .. }) => {
                EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoBilledQuantityForScheduleCount,
                )
            }
            _ => EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity),
        }
    }

    fn disposition_for(check: CheckId, outcome: CoreOutcome) -> Disposition {
        match outcome {
            CoreOutcome::Waste { .. } => Disposition::Finding {
                class: FindingClass::Waste,
                reason: finding_reason_for(check),
            },
            CoreOutcome::ExclusionProtected { .. } => Disposition::Finding {
                class: FindingClass::Exclusion,
                reason: FindingReason::ProtectedResource,
            },
            CoreOutcome::BelowAgeThreshold { newest_age_days } => {
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::NewestAgeDays(newest_age_days),
                    threshold_or_counterexample: PredicateObserved::AgeThresholdDays(
                        STALE_AMI_AGE_DAYS,
                    ),
                })
            }
            CoreOutcome::DistinctScheduleValue => {
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::ScheduleValuesDistinct,
                    threshold_or_counterexample: PredicateObserved::ScheduleValuesIdentical,
                })
            }
            CoreOutcome::UniqueSchedule { occurrence_count } => {
                Disposition::NoFinding(NoFindingReason::PredicateFalse {
                    observed: PredicateObserved::DuplicateCount(occurrence_count),
                    threshold_or_counterexample: PredicateObserved::DuplicateThreshold(
                        DUPLICATE_SCHEDULE_COUNT,
                    ),
                })
            }
            CoreOutcome::IncompleteChainCoverage {
                window_end_epoch_day,
            } => Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
                source: AMI_CHAIN_SOURCE,
                window_end_epoch_day,
            }),
            CoreOutcome::IncompletePlanCoverage {
                window_end_epoch_day,
            } => Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
                source: PLAN_SCHEDULE_SOURCE,
                window_end_epoch_day,
            }),
            CoreOutcome::IncompleteScheduleCoverage {
                window_end_epoch_day,
            } => Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
                source: PLAN_SCHEDULE_SOURCE,
                window_end_epoch_day,
            }),
            CoreOutcome::MissingChainWindowStart => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ChainWindowStart),
            ),
            CoreOutcome::MissingChainWindowEnd => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ChainWindowEnd),
            ),
            CoreOutcome::MissingChainCompleteness => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ChainCompleteness),
            ),
            CoreOutcome::MissingChainEntries => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ChainEntries),
            ),
            CoreOutcome::MissingNewestSnapshot => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::NewestSnapshot),
            ),
            CoreOutcome::MissingBackupPlanWindowEnd => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::BackupPlanWindowEnd),
            ),
            CoreOutcome::MissingBackupPlanEntries => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::BackupPlanEntries),
            ),
            CoreOutcome::MissingBackupPlanSchedules => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::BackupPlanScheduleSet),
            ),
            CoreOutcome::MissingPlanWindowStart => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::PlanWindowStart),
            ),
            CoreOutcome::MissingScheduleValue => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ScheduleValue),
            ),
            CoreOutcome::MissingDuplicateCount => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::DuplicateCount),
            ),
            CoreOutcome::MissingProtectionState => Disposition::NotAssessed(
                NotAssessedReason::MissingEvidence(MissingField::ProtectionState),
            ),
            CoreOutcome::InvalidObservation {
                newest_epoch_day,
                lookback_epoch_day,
            } => Disposition::NotAssessed(NotAssessedReason::InvalidObservation {
                newest_epoch_day,
                lookback_epoch_day,
            }),
            CoreOutcome::ArithmeticOverflow => {
                Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
            }
        }
    }

    fn snapshot_summary(ev: &Wbackup03Evidence) -> (bool, Option<i64>) {
        if matches!(ev.chain_nonempty, Observed::Known(false)) {
            // Empty-chain age is meaningful only after a complete policy lookback.
            let age = age_days_i64(ev.window_start_epoch_day, ev.window_end_epoch_day);
            let sufficiently_covered = matches!(ev.chain_complete, Observed::Known(true))
                && age.is_some_and(|days| days >= STALE_AMI_AGE_DAYS);
            return (false, sufficiently_covered.then_some(age).flatten());
        }
        if !matches!(ev.chain_complete, Observed::Known(true)) {
            return (false, None);
        }
        (
            matches!(ev.newest_snapshot_epoch_day, Observed::Known(_)),
            age_days_i64(ev.newest_snapshot_epoch_day, ev.window_end_epoch_day),
        )
    }

    fn evidence_summary_for(
        check: CheckId,
        ev: &Wbackup03Evidence,
        eligible: bool,
    ) -> EvidenceSummary {
        let (newest_snapshot_present, newest_age_days, occurrence_count) = if !eligible {
            (false, None, None)
        } else {
            match check {
                CheckId::StaleAmiBackingChain => {
                    let (present, age) = snapshot_summary(ev);
                    (present, age, None)
                }
                CheckId::DuplicatePolicySchedules => (
                    false,
                    None,
                    match ev.occurrence_count {
                        Observed::Known(n) if n >= 1 => Some(n),
                        _ => None,
                    },
                ),
            }
        };
        EvidenceSummary {
            subject_id: ev.subject_id.clone(),
            newest_snapshot_present,
            newest_age_days,
            occurrence_count,
        }
    }

    /// Summary age in whole UTC days between two ordered observations.
    fn age_days_i64(day: Observed<i64>, window_end: Observed<i64>) -> Option<i64> {
        match (day, window_end) {
            (Observed::Known(day), Observed::Known(w)) => {
                let age = i128::from(w).checked_sub(i128::from(day))?;
                if age >= 0 && age <= i128::from(i64::MAX) {
                    i64::try_from(age).ok()
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Classify one subject against one check, rejecting mismatched resource kinds.
    pub fn classify(check: CheckId, ev: &Wbackup03Evidence) -> CheckResult {
        let eligible = policy_for(check).is_some_and(|policy| ev.kind == policy.eligible_kind);
        if !eligible {
            return CheckResult {
                id: check,
                disposition: Disposition::NoFinding(NoFindingReason::NotEligible),
                evidence: evidence_summary_for(check, ev, false),
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity,
                ),
                remediation: None,
            };
        }
        let outcome = match check {
            CheckId::StaleAmiBackingChain => classify_stale_ami(
                ev.newest_snapshot_epoch_day,
                ev.window_start_epoch_day,
                ev.window_end_epoch_day,
                ev.chain_complete,
                ev.chain_nonempty,
                ev.protection,
            ),
            CheckId::DuplicatePolicySchedules => classify_duplicate_schedules(
                ev.window_start_epoch_day,
                ev.window_end_epoch_day,
                ev.entries_complete,
                ev.schedules_complete,
                ev.schedule_value,
                ev.occurrence_count,
                ev.protection,
            ),
        };
        CheckResult {
            id: check,
            disposition: disposition_for(check, outcome),
            evidence: evidence_summary_for(check, ev, eligible),
            economic_effect: effect_for(check, &outcome),
            remediation: remediation_for(check, &outcome),
        }
    }

    /// The consuming boundary emits exactly the check matching the resource kind.
    pub fn evaluate_wbackup03(ev: &Wbackup03Evidence) -> CheckResult {
        let check = match ev.kind {
            ResourceKind::AmiBackingChain => CheckId::StaleAmiBackingChain,
            ResourceKind::BackupPlan => CheckId::DuplicatePolicySchedules,
        };
        classify(check, ev)
    }

    /// Evaluate each check and subject once. Conflicting observations become unknown.
    pub fn evaluate_pack(evidences: &[Wbackup03Evidence]) -> Vec<CheckResult> {
        let mut results: Vec<CheckResult> = Vec::with_capacity(evidences.len());
        let mut observations: Vec<(CheckId, &Wbackup03Evidence, bool)> =
            Vec::with_capacity(evidences.len());
        for evidence in evidences {
            let result = evaluate_wbackup03(evidence);
            if let Some((_, observed, conflicting)) =
                observations.iter_mut().find(|(id, observed, _)| {
                    *id == result.id && observed.subject_id == result.evidence.subject_id
                })
            {
                if *conflicting || *observed == evidence {
                    continue;
                }
                *conflicting = true;
                if let Some(existing) = results.iter_mut().find(|existing| {
                    existing.id == result.id
                        && existing.evidence.subject_id == result.evidence.subject_id
                }) {
                    existing.disposition =
                        Disposition::NotAssessed(NotAssessedReason::ConflictingEvidence);
                    existing.evidence.newest_snapshot_present = false;
                    existing.evidence.newest_age_days = None;
                    existing.evidence.occurrence_count = None;
                    existing.economic_effect = EconomicEffect::NoEconomicClaim(
                        NoEconomicClaimReason::NoVerifiedOpportunity,
                    );
                    existing.remediation = None;
                }
            } else {
                observations.push((result.id, evidence, false));
                results.push(result);
            }
        }
        results
    }
}

#[cfg(not(inventory_verus))]
pub use native::*;
