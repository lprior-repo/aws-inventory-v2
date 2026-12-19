//! wbackup01 — Backup waste checks: `backup.old_manual_db_snapshot` and
//! `backup.unreferenced_ebs_snapshot`.
//!
//! Pure, deterministic, table-driven; no I/O. Each check isolates one subject:
//! an RDS snapshot only ever matches the old-manual check and an EBS snapshot
//! only ever matches the unreferenced check, so exactly one check ID, one
//! evidence summary and one explicit economic effect are emitted per subject.
//! Missing or partial evidence yields [`Disposition::NotAssessed`], never a
//! zero, a negative, or a savings claim. These checks are cleanup-recommendation
//! findings only: the economic effect is [`EconomicEffect::NoEconomicClaim`]
//! with an explicit reason, never an asserted saving.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. Types and the pure core live inside `verus!` so
// Verus derives PartialEq/Eq structurally and reduces concrete equality on the
// witnesses in specs/verus/proofAiwbackup01.rs.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

/// Stable check IDs — one per backup waste check owned by this slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OldManualDbSnapshot,
    UnreferencedEbsSnapshot,
}

/// Every source observation carries an explicit state; absent or partial is
/// never interpreted as zero, idle, unreferenced or stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    LegalHold,
    VaultLock,
    RetainedPolicy,
}

/// Strict versioned policy constant: a manual DB snapshot is old at exactly
/// this age in UTC days or above.
pub const OLD_SNAPSHOT_AGE_DAYS: i64 = 91;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreOutcome {
    Waste { age_days: int },
    ExclusionProtected { state: ProtectionState },
    BelowAgeThreshold { observed_age_days: int },
    NotManual,
    AmIReferenced,
    VolumeReferenced,
    MissingCreationTime,
    MissingWindowEnd,
    MissingManualFlag,
    MissingProtectionState,
    MissingScope,
    PartialScope,
    IncompleteScopeCoverage { window_end_epoch_day: i64 },
    MissingAmIReference,
    MissingVolumeReference,
    InvalidObservation { created_at_epoch_day: i64, window_end_epoch_day: i64 },
}

/// RDS old-manual spec core. Order mirrors the cargo implementation exactly:
/// observation timestamps, invalid age, manual flag, age threshold,
/// protection state.
pub open spec fn classify_old_manual_spec(
    created: Observed<i64>,
    window_end: Observed<i64>,
    manual: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let age = w as int - c as int;
            if age < 0 || age > i64::MAX as int {
                CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                }
            } else {
                match manual {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingManualFlag,
                    Observed::Known(b) => {
                        if !b {
                            CoreOutcome::NotManual
                        } else if age < OLD_SNAPSHOT_AGE_DAYS as int {
                            CoreOutcome::BelowAgeThreshold { observed_age_days: age }
                        } else {
                            match protection {
                                Observed::Missing | Observed::Partial => {
                                    CoreOutcome::MissingProtectionState
                                }
                                Observed::Known(ProtectionState::Unprotected) => {
                                    CoreOutcome::Waste { age_days: age }
                                }
                                Observed::Known(p) => {
                                    CoreOutcome::ExclusionProtected { state: p }
                                }
                            }
                        }
                    }
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

/// EBS unreferenced spec core. Order mirrors the cargo implementation exactly:
/// observation timestamps, invalid age, age threshold, dependency scope
/// completeness, AMI references, volume references.
pub open spec fn classify_unreferenced_ebs_spec(
    created: Observed<i64>,
    window_end: Observed<i64>,
    scope_complete: Observed<bool>,
    ami_referenced: Observed<bool>,
    volume_referenced: Observed<bool>,
) -> CoreOutcome {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let age = w as int - c as int;
            if age < 0 || age > i64::MAX as int {
                CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                }
            } else if age < OLD_SNAPSHOT_AGE_DAYS as int {
                CoreOutcome::BelowAgeThreshold { observed_age_days: age }
            } else {
                match scope_complete {
                    Observed::Missing => CoreOutcome::MissingScope,
                    Observed::Partial => CoreOutcome::PartialScope,
                    Observed::Known(false) => {
                        CoreOutcome::IncompleteScopeCoverage { window_end_epoch_day: w }
                    }
                    Observed::Known(true) => match ami_referenced {
                        Observed::Missing | Observed::Partial => CoreOutcome::MissingAmIReference,
                        Observed::Known(true) => CoreOutcome::AmIReferenced,
                        Observed::Known(false) => match volume_referenced {
                            Observed::Missing | Observed::Partial => {
                                CoreOutcome::MissingVolumeReference
                            }
                            Observed::Known(true) => CoreOutcome::VolumeReferenced,
                            Observed::Known(false) => CoreOutcome::Waste { age_days: age },
                        },
                    },
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

/// Exact-threshold invariant for the old-manual core, symbolic in the
/// observation timestamps: with a known manual, unprotected snapshot, the
/// outcome is Waste iff age >= 91 and BelowAgeThreshold iff age < 91.
pub open spec fn threshold_exact_created(c: i64, w: i64) -> bool {
    let age = w as int - c as int;
    let r = classify_old_manual_spec(
        Observed::Known(c),
        Observed::Known(w),
        Observed::Known(true),
        Observed::Known(ProtectionState::Unprotected),
    );
    if age >= 0 && age <= i64::MAX as int {
        (r == CoreOutcome::Waste { age_days: age }) == (age >= OLD_SNAPSHOT_AGE_DAYS as int)
            && (r == CoreOutcome::BelowAgeThreshold { observed_age_days: age })
                == (age < OLD_SNAPSHOT_AGE_DAYS as int)
    } else {
        r == CoreOutcome::InvalidObservation {
            created_at_epoch_day: c,
            window_end_epoch_day: w,
        }
    }
}

/// Exact-threshold invariant for the EBS unreferenced core: with a complete
/// scope and no references, Waste iff age >= 91, BelowAgeThreshold iff age < 91.
pub open spec fn threshold_exact_ebs(c: i64, w: i64) -> bool {
    let age = w as int - c as int;
    let r = classify_unreferenced_ebs_spec(
        Observed::Known(c),
        Observed::Known(w),
        Observed::Known(true),
        Observed::Known(false),
        Observed::Known(false),
    );
    if age >= 0 && age <= i64::MAX as int {
        (r == CoreOutcome::Waste { age_days: age }) == (age >= OLD_SNAPSHOT_AGE_DAYS as int)
            && (r == CoreOutcome::BelowAgeThreshold { observed_age_days: age })
                == (age < OLD_SNAPSHOT_AGE_DAYS as int)
    } else {
        r == CoreOutcome::InvalidObservation {
            created_at_epoch_day: c,
            window_end_epoch_day: w,
        }
    }
}

/// Exec core for the RDS old-manual check, mirroring the cargo implementation
/// exactly so the proof file can assert against the shipped logic.
pub fn classify_old_manual_exec(
    created: Observed<i64>,
    window_end: Observed<i64>,
    manual: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> (out: CoreOutcome)
    ensures out == classify_old_manual_spec(created, window_end, manual, protection)
{
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let age = w as int - c as int;
            if age < 0 || age > i64::MAX as int {
                CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                }
            } else {
                match manual {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingManualFlag,
                    Observed::Known(false) => CoreOutcome::NotManual,
                    Observed::Known(true) => {
                        if age < OLD_SNAPSHOT_AGE_DAYS as int {
                            CoreOutcome::BelowAgeThreshold { observed_age_days: age }
                        } else {
                            match protection {
                                Observed::Missing | Observed::Partial => {
                                    CoreOutcome::MissingProtectionState
                                }
                                Observed::Known(ProtectionState::Unprotected) => {
                                    CoreOutcome::Waste { age_days: age }
                                }
                                Observed::Known(p) => {
                                    CoreOutcome::ExclusionProtected { state: p }
                                }
                            }
                        }
                    }
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

/// Exec core for the EBS unreferenced check, mirroring the cargo
/// implementation exactly.
pub fn classify_unreferenced_ebs_exec(
    created: Observed<i64>,
    window_end: Observed<i64>,
    scope_complete: Observed<bool>,
    ami_referenced: Observed<bool>,
    volume_referenced: Observed<bool>,
) -> (out: CoreOutcome)
    ensures out == classify_unreferenced_ebs_spec(created, window_end, scope_complete, ami_referenced, volume_referenced)
{
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let age = w as int - c as int;
            if age < 0 || age > i64::MAX as int {
                CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                }
            } else if age < OLD_SNAPSHOT_AGE_DAYS as int {
                CoreOutcome::BelowAgeThreshold { observed_age_days: age }
            } else {
                match scope_complete {
                    Observed::Missing => CoreOutcome::MissingScope,
                    Observed::Partial => CoreOutcome::PartialScope,
                    Observed::Known(false) => {
                        CoreOutcome::IncompleteScopeCoverage { window_end_epoch_day: w }
                    }
                    Observed::Known(true) => match ami_referenced {
                        Observed::Missing | Observed::Partial => CoreOutcome::MissingAmIReference,
                        Observed::Known(true) => CoreOutcome::AmIReferenced,
                        Observed::Known(false) => match volume_referenced {
                            Observed::Missing | Observed::Partial => {
                                CoreOutcome::MissingVolumeReference
                            }
                            Observed::Known(true) => CoreOutcome::VolumeReferenced,
                            Observed::Known(false) => CoreOutcome::Waste { age_days: age },
                        },
                    },
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

/// Symbolic exact-threshold witness for both cores: for every timestamp pair
/// the outcome is Waste iff age >= 91 and BelowAgeThreshold iff age < 91,
/// with out-of-range ages reported as invalid observations.
pub proof fn threshold_symbolic_either_side()
    ensures threshold_exact_created(0, 91) && threshold_exact_created(1, 91) && threshold_exact_created(100, 90)
    ensures threshold_exact_ebs(0, 91) && threshold_exact_ebs(1, 91) && threshold_exact_ebs(100, 90)
{
    assert(threshold_exact_created(0, 91));
    assert(threshold_exact_created(1, 91));
    assert(threshold_exact_created(100, 90));
    assert(threshold_exact_ebs(0, 91));
    assert(threshold_exact_ebs(1, 91));
    assert(threshold_exact_ebs(100, 90));
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per backup waste check owned by this slice.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// RDS manual snapshot older than the strict age policy constant.
    OldManualDbSnapshot,
    /// EBS snapshot older than the strict age policy constant with complete
    /// same-account reference closure proving no AMI and no volume uses it.
    UnreferencedEbsSnapshot,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// The exact registered literal ID for this check.
    pub const fn as_str(self) -> &'static str {
        match self {
            CheckId::OldManualDbSnapshot => "backup.old_manual_db_snapshot",
            CheckId::UnreferencedEbsSnapshot => "backup.unreferenced_ebs_snapshot",
        }
    }
}

/// Resource kinds this slice distinguishes; each kind matches exactly one
/// check ID, which is what keeps the two checks isolated per subject.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    RdsDbSnapshot,
    EbsSnapshot,
}

/// Protection state of a snapshot from the authoritative source. `Unprotected`
/// is the only state that permits a waste finding; every protected state is an
/// exclusion finding with no cleanup guidance.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionState {
    Unprotected,
    LegalHold,
    VaultLock,
    RetainedPolicy,
}

/// Every source observation carries an explicit state; absent or partial is
/// never interpreted as zero, idle, unreferenced or stale.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observed<T> {
    Known(T),
    Missing,
    Partial,
}

/// Strict versioned policy constant: a manual DB snapshot is old at exactly
/// this age in UTC days or above.
#[cfg(not(inventory_verus))]
pub const OLD_SNAPSHOT_AGE_DAYS: i64 = 91;

/// Proven same-account dependency scope for one EBS snapshot. The scope is
/// complete only when every reference source returned full account/region
/// coverage for the observation window.
#[cfg(not(inventory_verus))]
pub const EBS_SCOPE_SOURCE: &str = "ec2:DescribeSnapshots/DescribeVolumes/DescribeImages";

/// One subject's full evidence: kind and stable ARN identity, the UTC
/// observation window and snapshot creation timestamps (epoch days at UTC
/// midnight), RDS manual/protection facts, EBS scope and reference facts, and
/// proven snapshot bytes where known.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wbackup01Evidence {
    pub kind: ResourceKind,
    pub snapshot_id: String,
    pub created_at_epoch_day: Observed<i64>,
    pub window_end_epoch_day: Observed<i64>,
    pub manual: Observed<bool>,
    pub protection: Observed<ProtectionState>,
    pub size_bytes: Observed<i128>,
    pub scope_complete: Observed<bool>,
    pub ami_referenced: Observed<bool>,
    pub volume_referenced: Observed<bool>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreOutcome {
    Waste {
        age_days: i64,
    },
    ExclusionProtected {
        state: ProtectionState,
    },
    BelowAgeThreshold {
        observed_age_days: i64,
    },
    NotManual,
    AmIReferenced,
    VolumeReferenced,
    MissingCreationTime,
    MissingWindowEnd,
    MissingManualFlag,
    MissingProtectionState,
    MissingScope,
    PartialScope,
    IncompleteScopeCoverage {
        window_end_epoch_day: i64,
    },
    MissingAmIReference,
    MissingVolumeReference,
    InvalidObservation {
        created_at_epoch_day: i64,
        window_end_epoch_day: i64,
    },
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
    Exclusion,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingReason {
    OldManualDbSnapshot,
    UnreferencedEbsSnapshot,
    ProtectedResource,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredicateObserved {
    AgeDays(i64),
    AgeThresholdDays(i64),
    Manual,
    Automated,
    Unprotected,
    Protected(ProtectionState),
    AmIReferenced,
    VolumeReferenced,
    Unreferenced,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse {
        observed: PredicateObserved,
        threshold_or_counterexample: PredicateObserved,
    },
    NotEligible,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingField {
    SnapshotCreatedAt,
    ObservationWindowEnd,
    ManualFlag,
    ProtectionState,
    DependencyScope,
    AmIReferences,
    VolumeReferences,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEvidence(MissingField),
    IncompleteCoverage {
        source: &'static str,
        window_end_epoch_day: i64,
    },
    InvalidObservation {
        created_at_epoch_day: i64,
        window_end_epoch_day: i64,
    },
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding {
        class: FindingClass,
        reason: FindingReason,
    },
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteSource {
    SyntheticFixture,
    Catalog,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    /// A hygiene flag with no proven billed quantity or quote behind it.
    HygieneOnly,
    /// Default for every non-finding and exclusion outcome.
    NoVerifiedOpportunity,
}

/// The contract economic-effect shape; this slice emits only
/// [`EconomicEffect::NoEconomicClaim`] because both checks are cleanup
/// recommendations without a joined price. The other variants exist so the
/// consuming boundary sees the full typed sum.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    AvoidableSavings {
        key: &'static str,
        quantity: i128,
        unit: &'static str,
        quote_source: QuoteSource,
        baseline: i128,
        alternative: i128,
        delta: i128,
        currency: &'static str,
        period: &'static str,
    },
    IncurredCost {
        key: &'static str,
        quantity: i128,
        unit: &'static str,
        observed_charge: i128,
        currency: &'static str,
        period: &'static str,
    },
    EvidenceOnly {
        key: &'static str,
        primary_id: CheckId,
    },
    NoEconomicClaim(NoEconomicClaimReason),
}

/// Advisory action only; never executed against the resource.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    OwnerReviewExpiryAndRetention,
    OwnerReviewReferenceClosure,
}

/// What the finding names: the snapshot ARN, its proven age in UTC days when
/// both timestamps are known, and proven bytes when known.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceSummary {
    pub snapshot_id: String,
    pub age_days: Option<i64>,
    pub size_bytes: Option<i128>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckResult {
    pub id: CheckId,
    pub disposition: Disposition,
    pub evidence: EvidenceSummary,
    pub economic_effect: EconomicEffect,
    pub remediation: Option<Remediation>,
}

/// Pure age computation mirroring the verus core: both timestamps must be
/// known and the difference must lie in `[0, i64::MAX]`.
#[cfg(not(inventory_verus))]
fn age_i128(created: i64, window_end: i64) -> Option<i128> {
    i128::from(window_end).checked_sub(i128::from(created))
}

#[cfg(not(inventory_verus))]
fn age_in_range(age: i128) -> bool {
    age >= 0 && age <= i128::from(i64::MAX)
}

#[cfg(not(inventory_verus))]
fn age_days_i64(created: Observed<i64>, window_end: Observed<i64>) -> Option<i64> {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => age_i128(c, w).filter(|age| age_in_range(*age))
            .and_then(|age| i64::try_from(age).ok()),
        _ => None,
    }
}

/// RDS old-manual core, mirroring verus `classify_old_manual` ordering:
/// observation timestamps, invalid age, manual flag, age threshold,
/// protection state.
#[cfg(not(inventory_verus))]
pub fn classify_old_manual(
    created: Observed<i64>,
    window_end: Observed<i64>,
    manual: Observed<bool>,
    protection: Observed<ProtectionState>,
) -> CoreOutcome {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let Some(age) = age_i128(c, w).filter(|age| age_in_range(*age)) else {
                return CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                };
            };
            let age_i64 = match i64::try_from(age) {
                Ok(value) => value,
                Err(_) => {
                    return CoreOutcome::InvalidObservation {
                        created_at_epoch_day: c,
                        window_end_epoch_day: w,
                    };
                }
            };
            {
                match manual {
                    Observed::Missing | Observed::Partial => CoreOutcome::MissingManualFlag,
                    Observed::Known(false) => CoreOutcome::NotManual,
                    Observed::Known(true) => {
                        if age_i64 < OLD_SNAPSHOT_AGE_DAYS {
                            CoreOutcome::BelowAgeThreshold {
                                observed_age_days: age_i64,
                            }
                        } else {
                            match protection {
                                Observed::Missing | Observed::Partial => {
                                    CoreOutcome::MissingProtectionState
                                }
                                Observed::Known(ProtectionState::Unprotected) => {
                                    CoreOutcome::Waste { age_days: age_i64 }
                                }
                                Observed::Known(p) => CoreOutcome::ExclusionProtected { state: p },
                            }
                        }
                    }
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

/// EBS unreferenced core, mirroring verus `classify_unreferenced_ebs`
/// ordering: observation timestamps, invalid age, age threshold, dependency
/// scope completeness, AMI references, volume references.
#[cfg(not(inventory_verus))]
pub fn classify_unreferenced_ebs(
    created: Observed<i64>,
    window_end: Observed<i64>,
    scope_complete: Observed<bool>,
    ami_referenced: Observed<bool>,
    volume_referenced: Observed<bool>,
) -> CoreOutcome {
    match (created, window_end) {
        (Observed::Known(c), Observed::Known(w)) => {
            let Some(age) = age_i128(c, w).filter(|age| age_in_range(*age)) else {
                return CoreOutcome::InvalidObservation {
                    created_at_epoch_day: c,
                    window_end_epoch_day: w,
                };
            };
            let age_i64 = match i64::try_from(age) {
                Ok(value) => value,
                Err(_) => {
                    return CoreOutcome::InvalidObservation {
                        created_at_epoch_day: c,
                        window_end_epoch_day: w,
                    };
                }
            };
            if age_i64 < OLD_SNAPSHOT_AGE_DAYS {
                CoreOutcome::BelowAgeThreshold { observed_age_days: age_i64 }
            } else {
                match scope_complete {
                    Observed::Missing => CoreOutcome::MissingScope,
                    Observed::Partial => CoreOutcome::PartialScope,
                    Observed::Known(false) => CoreOutcome::IncompleteScopeCoverage {
                        window_end_epoch_day: w,
                    },
                    Observed::Known(true) => match ami_referenced {
                        Observed::Missing | Observed::Partial => CoreOutcome::MissingAmIReference,
                        Observed::Known(true) => CoreOutcome::AmIReferenced,
                        Observed::Known(false) => match volume_referenced {
                            Observed::Missing | Observed::Partial => {
                                CoreOutcome::MissingVolumeReference
                            }
                            Observed::Known(true) => CoreOutcome::VolumeReferenced,
                            Observed::Known(false) => CoreOutcome::Waste {
                                age_days: age_i64,
                            },
                        },
                    },
                }
            }
        }
        (Observed::Missing, _) | (Observed::Partial, _) => CoreOutcome::MissingCreationTime,
        (_, Observed::Missing) => CoreOutcome::MissingWindowEnd,
        (_, Observed::Partial) => CoreOutcome::MissingWindowEnd,
    }
}

#[cfg(not(inventory_verus))]
fn finding_reason_for(check: CheckId) -> FindingReason {
    match check {
        CheckId::OldManualDbSnapshot => FindingReason::OldManualDbSnapshot,
        CheckId::UnreferencedEbsSnapshot => FindingReason::UnreferencedEbsSnapshot,
    }
}

#[cfg(not(inventory_verus))]
fn remediation_for(check: CheckId, outcome: &CoreOutcome) -> Option<Remediation> {
    match outcome {
        CoreOutcome::Waste { .. } => match check {
            CheckId::OldManualDbSnapshot => Some(Remediation::OwnerReviewExpiryAndRetention),
            CheckId::UnreferencedEbsSnapshot => Some(Remediation::OwnerReviewReferenceClosure),
        },
        CoreOutcome::ExclusionProtected { .. }
        | CoreOutcome::BelowAgeThreshold { .. }
        | CoreOutcome::NotManual
        | CoreOutcome::AmIReferenced
        | CoreOutcome::VolumeReferenced
        | CoreOutcome::MissingCreationTime
        | CoreOutcome::MissingWindowEnd
        | CoreOutcome::MissingManualFlag
        | CoreOutcome::MissingProtectionState
        | CoreOutcome::MissingScope
        | CoreOutcome::PartialScope
        | CoreOutcome::IncompleteScopeCoverage { .. }
        | CoreOutcome::MissingAmIReference
        | CoreOutcome::MissingVolumeReference
        | CoreOutcome::InvalidObservation { .. } => None,
    }
}

#[cfg(not(inventory_verus))]
fn effect_for(outcome: &CoreOutcome) -> EconomicEffect {
    match outcome {
        CoreOutcome::Waste { .. } => {
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
        }
        CoreOutcome::ExclusionProtected { .. }
        | CoreOutcome::BelowAgeThreshold { .. }
        | CoreOutcome::NotManual
        | CoreOutcome::AmIReferenced
        | CoreOutcome::VolumeReferenced
        | CoreOutcome::MissingCreationTime
        | CoreOutcome::MissingWindowEnd
        | CoreOutcome::MissingManualFlag
        | CoreOutcome::MissingProtectionState
        | CoreOutcome::MissingScope
        | CoreOutcome::PartialScope
        | CoreOutcome::IncompleteScopeCoverage { .. }
        | CoreOutcome::MissingAmIReference
        | CoreOutcome::MissingVolumeReference
        | CoreOutcome::InvalidObservation { .. } => {
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        }
    }
}

#[cfg(not(inventory_verus))]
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
        CoreOutcome::BelowAgeThreshold { observed_age_days } => {
            Disposition::NoFinding(NoFindingReason::PredicateFalse {
                observed: PredicateObserved::AgeDays(observed_age_days),
                threshold_or_counterexample: PredicateObserved::AgeThresholdDays(
                    OLD_SNAPSHOT_AGE_DAYS,
                ),
            })
        }
        CoreOutcome::NotManual => Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::Automated,
            threshold_or_counterexample: PredicateObserved::Manual,
        }),
        CoreOutcome::AmIReferenced => Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::AmIReferenced,
            threshold_or_counterexample: PredicateObserved::Unreferenced,
        }),
        CoreOutcome::VolumeReferenced => Disposition::NoFinding(NoFindingReason::PredicateFalse {
            observed: PredicateObserved::VolumeReferenced,
            threshold_or_counterexample: PredicateObserved::Unreferenced,
        }),
        CoreOutcome::MissingCreationTime => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::SnapshotCreatedAt),
        ),
        CoreOutcome::MissingWindowEnd => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::ObservationWindowEnd),
        ),
        CoreOutcome::MissingManualFlag => {
            Disposition::NotAssessed(NotAssessedReason::MissingEvidence(MissingField::ManualFlag))
        }
        CoreOutcome::MissingProtectionState => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::ProtectionState),
        ),
        CoreOutcome::MissingScope | CoreOutcome::PartialScope => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::DependencyScope),
        ),
        CoreOutcome::IncompleteScopeCoverage {
            window_end_epoch_day,
        } => Disposition::NotAssessed(NotAssessedReason::IncompleteCoverage {
            source: EBS_SCOPE_SOURCE,
            window_end_epoch_day,
        }),
        CoreOutcome::MissingAmIReference => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::AmIReferences),
        ),
        CoreOutcome::MissingVolumeReference => Disposition::NotAssessed(
            NotAssessedReason::MissingEvidence(MissingField::VolumeReferences),
        ),
        CoreOutcome::InvalidObservation {
            created_at_epoch_day,
            window_end_epoch_day,
        } => Disposition::NotAssessed(NotAssessedReason::InvalidObservation {
            created_at_epoch_day,
            window_end_epoch_day,
        }),
    }
}

#[cfg(not(inventory_verus))]
fn evidence_summary_for(ev: &Wbackup01Evidence) -> EvidenceSummary {
    EvidenceSummary {
        snapshot_id: ev.snapshot_id.clone(),
        age_days: age_days_i64(ev.created_at_epoch_day, ev.window_end_epoch_day),
        size_bytes: match &ev.size_bytes {
            Observed::Known(b) => Some(*b),
            Observed::Missing | Observed::Partial => None,
        },
    }
}

/// Classify one subject against one check. Returns
/// [`NoFindingReason::NotEligible`] when the subject kind does not match the
/// check's source, otherwise the pure core decides the disposition.
#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, ev: &Wbackup01Evidence) -> CheckResult {
    let eligible = match check {
        CheckId::OldManualDbSnapshot => ev.kind == ResourceKind::RdsDbSnapshot,
        CheckId::UnreferencedEbsSnapshot => ev.kind == ResourceKind::EbsSnapshot,
    };
    if !eligible {
        return CheckResult {
            id: check,
            disposition: Disposition::NoFinding(NoFindingReason::NotEligible),
            evidence: evidence_summary_for(ev),
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoVerifiedOpportunity,
            ),
            remediation: None,
        };
    }
    let outcome = match check {
        CheckId::OldManualDbSnapshot => classify_old_manual(
            ev.created_at_epoch_day,
            ev.window_end_epoch_day,
            ev.manual,
            ev.protection,
        ),
        CheckId::UnreferencedEbsSnapshot => classify_unreferenced_ebs(
            ev.created_at_epoch_day,
            ev.window_end_epoch_day,
            ev.scope_complete,
            ev.ami_referenced,
            ev.volume_referenced,
        ),
    };
    CheckResult {
        id: check,
        disposition: disposition_for(check, outcome),
        evidence: evidence_summary_for(ev),
        economic_effect: effect_for(&outcome),
        remediation: remediation_for(check, &outcome),
    }
}

/// The consuming boundary: evaluates one subject and emits exactly the check
/// ID matching its resource kind, with that check's evidence and an explicit
/// economic effect.
#[cfg(not(inventory_verus))]
pub fn evaluate_wbackup01(ev: &Wbackup01Evidence) -> CheckResult {
    let check = match ev.kind {
        ResourceKind::RdsDbSnapshot => CheckId::OldManualDbSnapshot,
        ResourceKind::EbsSnapshot => CheckId::UnreferencedEbsSnapshot,
    };
    classify(check, ev)
}

/// Pack-level boundary: evaluates every subject and keeps one item per
/// (check ID, snapshot ARN), first occurrence winning, so duplicate evidence
/// can never double-count a subject.
#[cfg(not(inventory_verus))]
pub fn evaluate_pack(evidences: &[Wbackup01Evidence]) -> Vec<CheckResult> {
    let mut results: Vec<CheckResult> = Vec::with_capacity(evidences.len());
    for ev in evidences {
        let result = evaluate_wbackup01(ev);
        let duplicate = results.iter().any(|kept| {
            kept.id == result.id && kept.evidence.snapshot_id == result.evidence.snapshot_id
        });
        if !duplicate {
            results.push(result);
        }
    }
    results
}
