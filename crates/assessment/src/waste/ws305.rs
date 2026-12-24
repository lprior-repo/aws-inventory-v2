//! ws305 — S3 lifecycle waste checks: small-object transition overhead and
//! unused replication destination. Pure, deterministic, table-driven; no I/O.
//!
//! Each check ID is isolated: a bucket only matches the check whose configured
//! state it actually has, and only its own evidence and priced component are
//! emitted. Pricing joins only on proven quantities with resolved rates;
//! missing evidence yields [`Classification::NotAssessed`], never a zero, a
//! negative, or a savings claim. A hygiene flag alone never produces a billing
//! claim — the priced component is the computed monthly overhead or wasted
//! destination storage cost itself.
//!
//! Small-object transition overhead: objects below the 128 KiB threshold that
//! a lifecycle rule transitioned to a colder class incur request and retrieval
//! overhead exceeding the storage savings; the priced component is the proven
//! monthly overhead of the transitioned small-object quantity.
//! Unused replication destination: a bucket with replication configured whose
//! destination has gone unused past the lookback keeps paying destination
//! storage; the priced component is the proven monthly destination cost.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// Mathematical contracts over the shared production data types and functions.
#[cfg(inventory_verus)]
verus! {

pub const TRANSITION_POLICY: CheckPolicy = CheckPolicy {
    id: "ws305.small_object_transition_overhead",
    check: CheckId::SmallObjectTransitionOverhead,
    eligible_kind: "s3.bucket.transition_rule_observed",
    aws_source: "s3:GetLifecycleConfiguration+s3:GetBucketInventory",
    evidenced_signal: "inventory object-size and storage-class records prove transitioned small-object GiB older than the 30-day lookback; join only to resolved net monthly overhead rate",
    signal_units: "GiB × monthly USD cents/GiB = monthly USD cents",
    lookback_days: 30,
    threshold_cents: 100,
    exclusions: "buckets without an observed transition rule are not eligible",
    remediation: "remove the transition rule for objects below 128 KiB",
};

pub const REPLICATION_POLICY: CheckPolicy = CheckPolicy {
    id: "ws305.unused_replication_destination",
    check: CheckId::UnusedReplicationDestination,
    eligible_kind: "s3.bucket.replication_configured",
    aws_source: "s3:GetBucketReplication+s3:GetBucketMetrics+complete destination dependency inventory",
    evidenced_signal: "replication inactivity days and destination GiB with complete replication-only dependency scope; join only to resolved monthly storage rate",
    signal_units: "inactivity days; GiB × monthly USD cents/GiB = monthly USD cents",
    lookback_days: 90,
    threshold_cents: 100,
    exclusions: "buckets without configured replication are not eligible",
    remediation: "remove or repurpose the unused replication destination",
};

/// Spec-level view of the policy row selection; `policy_for` must match this.
pub open spec fn policy_for_spec(check: CheckId) -> CheckPolicy {
    match check {
        CheckId::SmallObjectTransitionOverhead => transition_policy_spec(),
        CheckId::UnusedReplicationDestination => replication_policy_spec(),
    }
}

pub open spec fn transition_policy_spec() -> CheckPolicy {
    CheckPolicy {
        id: "ws305.small_object_transition_overhead",
        check: CheckId::SmallObjectTransitionOverhead,
        eligible_kind: "s3.bucket.transition_rule_observed",
        aws_source: "s3:GetLifecycleConfiguration+s3:GetBucketInventory",
        evidenced_signal: "inventory object-size and storage-class records prove transitioned small-object GiB older than the 30-day lookback; join only to resolved net monthly overhead rate",
        signal_units: "GiB × monthly USD cents/GiB = monthly USD cents",
        lookback_days: 30,
        threshold_cents: 100,
        exclusions: "buckets without an observed transition rule are not eligible",
        remediation: "remove the transition rule for objects below 128 KiB",
    }
}

pub open spec fn replication_policy_spec() -> CheckPolicy {
    CheckPolicy {
        id: "ws305.unused_replication_destination",
        check: CheckId::UnusedReplicationDestination,
        eligible_kind: "s3.bucket.replication_configured",
        aws_source: "s3:GetBucketReplication+s3:GetBucketMetrics+complete destination dependency inventory",
        evidenced_signal: "replication inactivity days and destination GiB with complete replication-only dependency scope; join only to resolved monthly storage rate",
        signal_units: "inactivity days; GiB × monthly USD cents/GiB = monthly USD cents",
        lookback_days: 90,
        threshold_cents: 100,
        exclusions: "buckets without configured replication are not eligible",
        remediation: "remove or repurpose the unused replication destination",
    }
}

pub open spec fn monthly_usage_numerator_spec(observed_numerator: i128) -> Option<i128> {
    let normalized = (observed_numerator as int) * 30;
    if i128::MIN as int <= normalized && normalized <= i128::MAX as int {
        Some(normalized as i128)
    } else {
        None
    }
}

pub open spec fn quantities_valid(ev: BucketEvidence) -> bool {
    (match ev.small_object_gib { ObservedGib::Present(value) => value >= 0, ObservedGib::Missing => true })
        && (match ev.oldest_small_object_age_days { Some(value) => value >= 0, None => true })
        && (match ev.destination_gib { ObservedGib::Present(value) => value >= 0, ObservedGib::Missing => true })
        && (match ev.days_unused { Some(value) => value >= 0, None => true })
}

pub open spec fn minimum_billable_size_status_spec(evidence: ObjectBillingEvidence) -> Result<(), NotAssessedReason> {
    match evidence.minimum_billable_size_bytes {
        None => Err(NotAssessedReason::MissingMinimumBillableSize),
        Some(size) if size < 0 => Err(NotAssessedReason::InvalidMinimumBillableSize),
        Some(_) => Ok(()),
    }
}

pub open spec fn access_log_coverage_status_spec(evidence: ObjectBillingEvidence) -> Result<(), NotAssessedReason> {
    match evidence.access_log_coverage {
        AccessLogCoverage::Complete => Ok(()),
        AccessLogCoverage::Incomplete => Err(NotAssessedReason::IncompleteAccessLogCoverage),
        AccessLogCoverage::Missing => Err(NotAssessedReason::MissingAccessLogCoverage),
    }
}

pub open spec fn opt_or_zero(value: Option<i128>) -> int {
    match value {
        Some(v) => v as int,
        None => 0,
    }
}

pub open spec fn small_object_evidence_status_spec(evidence: ObjectBillingEvidence) -> Result<(), NotAssessedReason> {
    match evidence.small_object_count {
        None => Err(NotAssessedReason::MissingObjectSizeEvidence),
        Some(count) if count < 0 => Err(NotAssessedReason::InvalidObjectSizeEvidence),
        Some(_) => match evidence.small_object_bytes {
            None => Err(NotAssessedReason::MissingObjectSizeEvidence),
            Some(bytes) if bytes < 0 => Err(NotAssessedReason::InvalidObjectSizeEvidence),
            Some(_) => Ok(()),
        },
    }
}

pub open spec fn read_evidence_status_spec(evidence: ObjectBillingEvidence) -> Result<(), NotAssessedReason> {
    match evidence.consumer_count {
        None => Err(NotAssessedReason::MissingReadEvidence),
        Some(count) if count < 0 => Err(NotAssessedReason::InvalidReadEvidence),
        Some(_) => match evidence.reads_90d {
            None => Err(NotAssessedReason::MissingReadEvidence),
            Some(reads) if reads < 0 => Err(NotAssessedReason::InvalidReadEvidence),
            Some(_) => Ok(()),
        },
    }
}

/// Bytes billed beyond the stored small-object bytes: every object is billed at the candidate minimum.
/// Mirrors the exec `billing_penalty_bytes`: checked i128 multiply, then checked subtract.
pub open spec fn billing_penalty_result_spec(evidence: ObjectBillingEvidence) -> Result<int, NotAssessedReason> {
    match (evidence.small_object_count, evidence.minimum_billable_size_bytes, evidence.small_object_bytes) {
        (Some(count), Some(minimum), Some(bytes)) => {
            let billed = (count as int) * (minimum as int);
            let penalty = billed - (bytes as int);
            if billed < i128::MIN as int || billed > i128::MAX as int {
                Err(NotAssessedReason::ArithmeticOverflow)
            } else if penalty < i128::MIN as int || penalty > i128::MAX as int {
                Err(NotAssessedReason::ArithmeticOverflow)
            } else {
                Ok(penalty)
            }
        }
        _ => Err(NotAssessedReason::MissingObjectSizeEvidence),
    }
}

pub open spec fn replication_has_readers_spec(evidence: ObjectBillingEvidence) -> bool {
    opt_or_zero(evidence.consumer_count) > 0 || opt_or_zero(evidence.reads_90d) > 0
}

pub open spec fn transition_billing_status_spec(evidence: ObjectBillingEvidence) -> Result<(), NotAssessedReason> {
    match minimum_billable_size_status_spec(evidence) {
        Err(reason) => Err(reason),
        Ok(()) => small_object_evidence_status_spec(evidence),
    }
}

pub open spec fn replication_billing_status_spec(evidence: ObjectBillingEvidence) -> Result<(), NotAssessedReason> {
    match access_log_coverage_status_spec(evidence) {
        Err(reason) => Err(reason),
        Ok(()) => read_evidence_status_spec(evidence),
    }
}



/// Mathematical cents model for the shared machine-integer threshold function.
pub open spec fn threshold_classification_spec(amount: int, threshold: int) -> Classification {
    if amount > 0 && amount >= threshold {
        Classification::Priced { monthly_cents: amount as i128 }
    } else {
        Classification::BelowThreshold { delta_cents: amount as i128 }
    }
}

pub open spec fn gib_or_zero(value: ObservedGib) -> int {
    match value {
        ObservedGib::Present(gib) => gib as int,
        ObservedGib::Missing => 0,
    }
}

/// Spec-level checked multiply: exact error mapping of the shared exec helpers.
pub open spec fn checked_mul_spec(value: ObservedGib, rate: i128, missing: NotAssessedReason) -> Result<int, NotAssessedReason> {
    match value {
        ObservedGib::Missing => Err(missing),
        ObservedGib::Present(gib) =>
            if (gib as int) * (rate as int) >= i128::MIN as int && (gib as int) * (rate as int) <= i128::MAX as int {
                Ok((gib as int) * (rate as int))
            } else {
                Err(NotAssessedReason::ArithmeticOverflow)
            },
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    ev: BucketEvidence,
    rates: RateTable,
    policy: CheckPolicy,
) -> Classification {
    if !quantities_valid(ev) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match check {
            CheckId::SmallObjectTransitionOverhead => match ev.transition_rule {
                TransitionRule::NotObserved => Classification::NotEligible,
                TransitionRule::Observed if ev.cleanup_protected || ev.retention_active => {
                    Classification::NotEligible
                }
                TransitionRule::Observed => match transition_billing_status_spec(ev.object_billing) {
                    Err(reason) => Classification::NotAssessed(reason),
                    Ok(()) => match ev.oldest_small_object_age_days {
                        None => Classification::NotAssessed(NotAssessedReason::MissingSmallObjectAge),
                        Some(age) if age < policy.lookback_days => {
                            Classification::BelowThreshold { delta_cents: 0 }
                        }
                        Some(_) => match billing_penalty_result_spec(ev.object_billing) {
                            Err(reason) => Classification::NotAssessed(reason),
                            Ok(penalty) if penalty <= 0 => Classification::BelowThreshold { delta_cents: 0 },
                            Ok(_) if (match ev.small_object_gib { ObservedGib::Missing => true, ObservedGib::Present(_) => false }) => {
                                Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib)
                            }
                            Ok(_) => match rates.transition_overhead_per_gib_month {
                            None => Classification::NotAssessed(NotAssessedReason::MissingTransitionRate),
                            Some(rate) if rate < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
                            Some(rate) => {
                                let amount = gib_or_zero(ev.small_object_gib) * (rate as int);
                                if amount < i128::MIN as int || amount > i128::MAX as int {
                                    Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                } else {
                                    threshold_classification_spec(amount, policy.threshold_cents as int)
                                }
                            }
                        },
                        },
                    },
                },
            },
            CheckId::UnusedReplicationDestination => match ev.replication {
                ReplicationConfig::NotConfigured => Classification::NotEligible,
                ReplicationConfig::Configured => match ev.replication_scope {
                    None => Classification::NotAssessed(NotAssessedReason::MissingReplicationScope),
                    Some(ReplicationScope::OtherDependencies) => Classification::NotEligible,
                    Some(ReplicationScope::ReplicationOnly)
                        if ev.cleanup_protected || ev.retention_active => Classification::NotEligible,
                    Some(ReplicationScope::ReplicationOnly) => match replication_billing_status_spec(ev.object_billing) {
                        Err(reason) => Classification::NotAssessed(reason),
                        Ok(()) => match ev.days_unused {
                            None => Classification::NotAssessed(NotAssessedReason::MissingUnusedDays),
                            Some(days) if days < policy.lookback_days => {
                                Classification::BelowThreshold { delta_cents: 0 }
                            }
                            Some(_) if replication_has_readers_spec(ev.object_billing) => {
                                Classification::BelowThreshold { delta_cents: 0 }
                            }
                            Some(_) if (match ev.destination_gib { ObservedGib::Missing => true, ObservedGib::Present(_) => false }) => {
                                Classification::NotAssessed(NotAssessedReason::MissingDestinationGib)
                            }
                            Some(_) => match rates.destination_per_gib_month {
                                None => Classification::NotAssessed(NotAssessedReason::MissingDestinationRate),
                                Some(rate) if rate < 0 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
                                Some(rate) => {
                                    let amount = gib_or_zero(ev.destination_gib) * (rate as int);
                                    if amount < i128::MIN as int || amount > i128::MAX as int {
                                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                    } else {
                                        threshold_classification_spec(amount, policy.threshold_cents as int)
                                    }
                                }
                            },
                        },
                    },
                },
            },
        }
    }
}

pub open spec fn cleanup_guidance_spec(
    classification: Classification,
    check: CheckId,
) -> Option<Remediation> {
    match classification {
        Classification::Priced { .. } => match check {
            CheckId::SmallObjectTransitionOverhead => Some(Remediation::RemoveSmallObjectTransitionRule),
            CheckId::UnusedReplicationDestination => Some(Remediation::RemoveUnusedReplicationDestination),
        },
        _ => None,
    }
}

pub open spec fn either_side(amount: i128, threshold: i128) -> bool {
    let amount_math = amount as int;
    let threshold_math = threshold as int;
    if amount > 0 && amount >= threshold {
        amount > 0 && amount_math >= threshold_math
    } else {
        amount <= 0 || amount_math < threshold_math
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICY_TABLE: [CheckPolicy; 2] = [TRANSITION_POLICY, REPLICATION_POLICY];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures *result == policy_for_spec(check)))]
pub const fn policy_for(check: CheckId) -> &'static CheckPolicy {
    match check {
        CheckId::SmallObjectTransitionOverhead => &TRANSITION_POLICY,
        CheckId::UnusedReplicationDestination => &REPLICATION_POLICY,
    }
}

} // verus!

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == minimum_billable_size_status_spec(evidence)))]
pub fn minimum_billable_size_status(
    evidence: ObjectBillingEvidence,
) -> Result<(), NotAssessedReason> {
    match evidence.minimum_billable_size_bytes {
        None => Err(NotAssessedReason::MissingMinimumBillableSize),
        Some(size) if size < 0 => Err(NotAssessedReason::InvalidMinimumBillableSize),
        Some(_) => Ok(()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == access_log_coverage_status_spec(evidence)))]
pub fn access_log_coverage_status(
    evidence: ObjectBillingEvidence,
) -> Result<(), NotAssessedReason> {
    match evidence.access_log_coverage {
        AccessLogCoverage::Complete => Ok(()),
        AccessLogCoverage::Incomplete => Err(NotAssessedReason::IncompleteAccessLogCoverage),
        AccessLogCoverage::Missing => Err(NotAssessedReason::MissingAccessLogCoverage),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == transition_billing_status_spec(evidence)))]
pub fn transition_billing_status(evidence: ObjectBillingEvidence) -> Result<(), NotAssessedReason> {
    match minimum_billable_size_status(evidence) {
        Err(reason) => Err(reason),
        Ok(()) => small_object_evidence_status(evidence),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == small_object_evidence_status_spec(evidence)))]
pub fn small_object_evidence_status(
    evidence: ObjectBillingEvidence,
) -> Result<(), NotAssessedReason> {
    match evidence.small_object_count {
        None => Err(NotAssessedReason::MissingObjectSizeEvidence),
        Some(count) if count < 0 => Err(NotAssessedReason::InvalidObjectSizeEvidence),
        Some(_) => match evidence.small_object_bytes {
            None => Err(NotAssessedReason::MissingObjectSizeEvidence),
            Some(bytes) if bytes < 0 => Err(NotAssessedReason::InvalidObjectSizeEvidence),
            Some(_) => Ok(()),
        },
    }
}

/// Bytes billed beyond the stored small-object bytes, computed over validated evidence.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match billing_penalty_result_spec(evidence) {
        Ok(penalty) => result is Ok && result->Ok_0 as int == penalty,
        Err(reason) => result is Err && result->Err_0 == reason,
    },
))]
pub fn billing_penalty_bytes(evidence: ObjectBillingEvidence) -> Result<i128, NotAssessedReason> {
    match (
        evidence.small_object_count,
        evidence.minimum_billable_size_bytes,
        evidence.small_object_bytes,
    ) {
        (Some(count), Some(minimum), Some(bytes)) => match count.checked_mul(minimum) {
            Some(billed) => match billed.checked_sub(bytes) {
                Some(penalty) => Ok(penalty),
                None => Err(NotAssessedReason::ArithmeticOverflow),
            },
            None => Err(NotAssessedReason::ArithmeticOverflow),
        },
        _ => Err(NotAssessedReason::MissingObjectSizeEvidence),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == replication_billing_status_spec(evidence)))]
pub fn replication_billing_status(
    evidence: ObjectBillingEvidence,
) -> Result<(), NotAssessedReason> {
    match access_log_coverage_status(evidence) {
        Err(reason) => Err(reason),
        Ok(()) => read_evidence_status(evidence),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == read_evidence_status_spec(evidence)))]
pub fn read_evidence_status(evidence: ObjectBillingEvidence) -> Result<(), NotAssessedReason> {
    match evidence.consumer_count {
        None => Err(NotAssessedReason::MissingReadEvidence),
        Some(count) if count < 0 => Err(NotAssessedReason::InvalidReadEvidence),
        Some(_) => match evidence.reads_90d {
            None => Err(NotAssessedReason::MissingReadEvidence),
            Some(reads) if reads < 0 => Err(NotAssessedReason::InvalidReadEvidence),
            Some(_) => Ok(()),
        },
    }
}

/// A destination with a consumer reference or any read in the window is not waste.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == replication_has_readers_spec(evidence)))]
pub fn replication_has_readers(evidence: ObjectBillingEvidence) -> bool {
    match evidence.consumer_count {
        Some(count) if count > 0 => true,
        _ => match evidence.reads_90d {
            Some(reads) if reads > 0 => true,
            _ => false,
        },
    }
}

// =====================================================================
// Shared production definitions
// =====================================================================

#[path = "ws305/flux_core.rs"]
mod flux_core;

/// Stable check IDs — one per S3 lifecycle waste kind.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Sub-128KiB objects transitioned by a lifecycle rule whose request and
    /// retrieval overhead exceeds the storage savings.
    SmallObjectTransitionOverhead,
    /// Replication destination unused past the lookback yet still billed.
    UnusedReplicationDestination,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::SmallObjectTransitionOverhead => "ws305.small_object_transition_overhead",
            CheckId::UnusedReplicationDestination => "ws305.unused_replication_destination",
        }
    }
}

/// Whether a transition-to-colder-class lifecycle rule was observed.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransitionRule {
    /// No such rule was observed; the bucket is not eligible for the check.
    NotObserved,
    /// A transition rule was observed from `GetLifecycleConfiguration`.
    Observed,
}

/// Whether cross-region replication is configured for the bucket.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplicationConfig {
    /// No replication rule observed; not eligible for the destination check.
    NotConfigured,
    /// A replication rule was observed from `GetBucketReplication`.
    Configured,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplicationScope {
    /// The destination has no consumers or writers beyond this replication rule.
    ReplicationOnly,
    /// Other dependencies exist; cleanup is not safe.
    OtherDependencies,
}

#[cfg_attr(flux, flux::refined_by(code: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    #[cfg_attr(flux, flux::variant(NotAssessedReason[0]))]
    MissingSmallObjectGib,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[1]))]
    MissingSmallObjectAge,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[2]))]
    MissingUnusedDays,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[3]))]
    MissingDestinationGib,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[4]))]
    MissingReplicationScope,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[5]))]
    MissingTransitionRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[6]))]
    MissingDestinationRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[7]))]
    ArithmeticOverflow,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[8]))]
    InvalidQuantity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[9]))]
    InvalidRate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[10]))]
    MissingMinimumBillableSize,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[11]))]
    InvalidMinimumBillableSize,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[12]))]
    MissingAccessLogCoverage,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[13]))]
    IncompleteAccessLogCoverage,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[14]))]
    MissingObjectSizeEvidence,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[15]))]
    InvalidObjectSizeEvidence,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[16]))]
    MissingReadEvidence,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[17]))]
    InvalidReadEvidence,
}

/// The outcome for one (check, bucket) pair.
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly cents attributable to this check's signal.
    #[cfg_attr(flux, flux::variant((i128) -> Classification[0]))]
    Priced { monthly_cents: i128 },
    /// Signal computed but below the flag threshold (or not yet stale/unused).
    #[cfg_attr(flux, flux::variant((i128) -> Classification[1]))]
    BelowThreshold { delta_cents: i128 },
    /// Evidence insufficient — no savings claim is made.
    #[cfg_attr(flux, flux::variant((NotAssessedReason[@reason]) -> Classification[2]))]
    NotAssessed(NotAssessedReason),
    /// Bucket state does not match the check's eligible kind.
    #[cfg_attr(flux, flux::variant(Classification[3]))]
    NotEligible,
}

#[cfg_attr(flux, flux::refined_by(kind: int))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    #[cfg_attr(flux, flux::variant(Remediation[0]))]
    RemoveSmallObjectTransitionRule,
    #[cfg_attr(flux, flux::variant(Remediation[1]))]
    RemoveUnusedReplicationDestination,
}

/// Access-log observation state for a complete ninety-day window.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessLogCoverage {
    /// All destination access logs for the window were observed.
    Complete,
    /// At least one required log segment or reader scope is absent.
    Incomplete,
    /// The product has no access-log completeness observation.
    Missing,
}

/// Object-size billing and destination access-log evidence owned by this S3 assessment slice.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectBillingEvidence {
    /// Candidate-tier minimum billable size per object, in bytes; unknown when not sourced.
    pub minimum_billable_size_bytes: Option<i128>,
    /// Completeness of access-log coverage for the required destination observation window.
    pub access_log_coverage: AccessLogCoverage,
    /// Objects below the candidate minimum billable size, proven from inventory.
    pub small_object_count: Option<i128>,
    /// Actual stored bytes of the small objects counted by `small_object_count`.
    pub small_object_bytes: Option<i128>,
    /// Consumer or policy references to the replication destination, proven from configuration.
    pub consumer_count: Option<i128>,
    /// Read requests against the replication destination over the trailing 90 days.
    pub reads_90d: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(present: bool, value: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedGib {
    #[cfg_attr(flux, flux::variant(ObservedGib[false, 0]))]
    Missing,
    #[cfg_attr(flux, flux::variant((i128[@value]) -> ObservedGib[true, value]))]
    Present(i128),
}

impl ObservedGib {
    pub const fn from_option(value: Option<i128>) -> Self {
        match value {
            Some(value) => Self::Present(value),
            None => Self::Missing,
        }
    }

    pub const fn as_option(self) -> Option<i128> {
        match self {
            Self::Missing => None,
            Self::Present(value) => Some(value),
        }
    }
}

/// Proven per-bucket evidence. Absent fields mean unknown, never zero.
#[cfg_attr(flux, flux::refined_by(
    small_gib_present: bool,
    small_gib: int,
    destination_gib_present: bool,
    destination_gib: int,
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub transition_rule: TransitionRule,
    /// GiB of sub-128KiB transitioned objects beyond the lookback, proven from inventory.
    #[cfg_attr(flux, flux::field(ObservedGib[small_gib_present, small_gib]))]
    pub small_object_gib: ObservedGib,
    /// Age in days of the oldest transitioned small object.
    pub oldest_small_object_age_days: Option<i128>,
    pub replication: ReplicationConfig,
    /// Whether the destination dependency scope is fully observed and exclusive.
    pub replication_scope: Option<ReplicationScope>,
    /// Whether cleanup is blocked by bucket policy or explicit protection.
    pub cleanup_protected: bool,
    /// Whether retention/Object Lock blocks cleanup guidance.
    pub retention_active: bool,
    /// GiB stored at the replication destination, proven from metrics.
    #[cfg_attr(flux, flux::field(ObservedGib[destination_gib_present, destination_gib]))]
    pub destination_gib: ObservedGib,
    /// Days since the destination last received replicated data.
    pub days_unused: Option<i128>,
    /// S3 object billing and destination access-log completeness evidence.
    pub object_billing: ObjectBillingEvidence,
}

/// Resolved monthly rates proven from the price list; `None` means unresolved,
/// that bucket is not-assessed, never priced at a guess.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateTable {
    /// Net monthly overhead cents per transitioned small-object GiB.
    pub transition_overhead_per_gib_month: Option<i128>,
    /// Monthly destination storage cents per unused GiB.
    pub destination_per_gib_month: Option<i128>,
}

/// One row of the policy table: the full specification of a check ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckPolicy {
    pub id: &'static str,
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub evidenced_signal: &'static str,
    pub signal_units: &'static str,
    pub lookback_days: i128,
    pub threshold_cents: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(any(flux, not(inventory_verus)))]
pub const TRANSITION_POLICY: CheckPolicy = CheckPolicy {
    id: "ws305.small_object_transition_overhead",
    check: CheckId::SmallObjectTransitionOverhead,
    eligible_kind: "s3.bucket.transition_rule_observed",
    aws_source: "s3:GetLifecycleConfiguration+s3:GetBucketInventory",
    evidenced_signal: "inventory object-size and storage-class records prove transitioned small-object GiB older than the 30-day lookback; join only to resolved net monthly overhead rate",
    signal_units: "GiB × monthly USD cents/GiB = monthly USD cents",
    lookback_days: 30,
    threshold_cents: flux_core::TRANSITION_THRESHOLD_CENTS,
    exclusions: "buckets without an observed transition rule are not eligible",
    remediation: "remove the transition rule for objects below 128 KiB",
};

#[cfg(any(flux, not(inventory_verus)))]
pub const REPLICATION_POLICY: CheckPolicy = CheckPolicy {
    id: "ws305.unused_replication_destination",
    check: CheckId::UnusedReplicationDestination,
    eligible_kind: "s3.bucket.replication_configured",
    aws_source: "s3:GetBucketReplication+s3:GetBucketMetrics+complete destination dependency inventory",
    evidenced_signal: "replication inactivity days and destination GiB with complete replication-only dependency scope; join only to resolved monthly storage rate",
    signal_units: "inactivity days; GiB × monthly USD cents/GiB = monthly USD cents",
    lookback_days: 90,
    threshold_cents: flux_core::REPLICATION_THRESHOLD_CENTS,
    exclusions: "buckets without configured replication are not eligible",
    remediation: "remove or repurpose the unused replication destination",
};

#[cfg(any(flux, not(inventory_verus)))]
pub const POLICY_TABLE: [CheckPolicy; 2] = [TRANSITION_POLICY, REPLICATION_POLICY];

#[cfg(any(flux, not(inventory_verus)))]
pub const fn policy_for(check: CheckId) -> &'static CheckPolicy {
    match check {
        CheckId::SmallObjectTransitionOverhead => &TRANSITION_POLICY,
        CheckId::UnusedReplicationDestination => &REPLICATION_POLICY,
    }
}

/// Normalize the numerator of an observed usage charge to the documented
/// 30-day billing month; the caller retains its checked rational denominator.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == monthly_usage_numerator_spec(observed_numerator)))]
pub(crate) fn monthly_usage_numerator(observed_numerator: i128) -> Option<i128> {
    let normalized = observed_numerator.checked_mul(30);
    #[cfg(inventory_verus)]
    proof! {
        if let Some(value) = normalized {
            assert(i128::MIN as int <= (observed_numerator as int) * 30);
            assert((observed_numerator as int) * 30 <= i128::MAX as int);
        } else {
            assert((observed_numerator as int) * 30 < i128::MIN as int
                || (observed_numerator as int) * 30 > i128::MAX as int);
        }
    }
    normalized
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == if quantities_valid(ev) { Ok(()) } else { Err(NotAssessedReason::InvalidQuantity) }))]
fn validate_quantities(ev: BucketEvidence) -> Result<(), NotAssessedReason> {
    let invalid = match ev.small_object_gib {
        ObservedGib::Present(value) => value < 0,
        ObservedGib::Missing => false,
    } || match ev.oldest_small_object_age_days {
        Some(value) => value < 0,
        None => false,
    } || match ev.destination_gib {
        ObservedGib::Present(value) => value < 0,
        ObservedGib::Missing => false,
    } || match ev.days_unused {
        Some(value) => value < 0,
        None => false,
    };
    if invalid {
        Err(NotAssessedReason::InvalidQuantity)
    } else {
        Ok(())
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match checked_mul_spec(ev.small_object_gib, rate_per_gib_month, NotAssessedReason::MissingSmallObjectGib) { Ok(amount) => Ok(amount as i128), Err(reason) => Err(reason) } ))]
#[cfg_attr(flux, flux::sig(fn(ev: BucketEvidence[@small_gib_present, @small_gib, @destination_gib_present, @destination_gib], rate_per_gib_month: i128) -> Result<i128[if small_gib_present { small_gib * rate_per_gib_month } else { 0 }], NotAssessedReason[if small_gib_present { 7 } else { 0 }]>))]
pub fn transition_overhead_cents(
    ev: BucketEvidence,
    rate_per_gib_month: i128,
) -> Result<i128, NotAssessedReason> {
    let gib = match ev.small_object_gib {
        ObservedGib::Present(gib) => gib,
        ObservedGib::Missing => return Err(NotAssessedReason::MissingSmallObjectGib),
    };
    let amount = match flux_core::monthly_charge_cents(gib, rate_per_gib_month) {
        Some(amount) => amount,
        None => return Err(NotAssessedReason::ArithmeticOverflow),
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(flux_core::monthly_charge_cents_spec);
        assert((gib as int) * (rate_per_gib_month as int) == amount as int);
        assert((gib as int) * (rate_per_gib_month as int) >= i128::MIN as int);
        assert((gib as int) * (rate_per_gib_month as int) <= i128::MAX as int);
    }
    Ok(amount)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match checked_mul_spec(ev.destination_gib, rate_per_gib_month, NotAssessedReason::MissingDestinationGib) { Ok(amount) => Ok(amount as i128), Err(reason) => Err(reason) } ))]
#[cfg_attr(flux, flux::sig(fn(ev: BucketEvidence[@small_gib_present, @small_gib, @destination_gib_present, @destination_gib], rate_per_gib_month: i128) -> Result<i128[if destination_gib_present { destination_gib * rate_per_gib_month } else { 0 }], NotAssessedReason[if destination_gib_present { 7 } else { 3 }]>))]
pub fn destination_waste_cents(
    ev: BucketEvidence,
    rate_per_gib_month: i128,
) -> Result<i128, NotAssessedReason> {
    let gib = match ev.destination_gib {
        ObservedGib::Present(gib) => gib,
        ObservedGib::Missing => return Err(NotAssessedReason::MissingDestinationGib),
    };
    let amount = match flux_core::monthly_charge_cents(gib, rate_per_gib_month) {
        Some(amount) => amount,
        None => return Err(NotAssessedReason::ArithmeticOverflow),
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(flux_core::monthly_charge_cents_spec);
        assert((gib as int) * (rate_per_gib_month as int) == amount as int);
        assert((gib as int) * (rate_per_gib_month as int) >= i128::MIN as int);
        assert((gib as int) * (rate_per_gib_month as int) <= i128::MAX as int);
    }
    Ok(amount)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_classification_spec(amount as int, threshold as int)))]
#[cfg_attr(flux, flux::sig(fn(amount: i128, threshold: i128) -> Classification[if amount > 0 && amount >= threshold { 0 } else { 1 }]))]
pub fn threshold_classification(amount: i128, threshold: i128) -> Classification {
    if flux_core::amount_reaches_threshold(amount, true, threshold) {
        Classification::Priced {
            monthly_cents: amount,
        }
    } else {
        Classification::BelowThreshold {
            delta_cents: amount,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, rates, policy)))]
pub fn classify_with_policy(
    check: CheckId,
    ev: BucketEvidence,
    rates: RateTable,
    policy: CheckPolicy,
) -> Classification {
    let quantity_validation = validate_quantities(ev);
    if let Err(reason) = quantity_validation {
        #[cfg(inventory_verus)]
        proof! {
            assert(!quantities_valid(ev));
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(reason));
        }
        return Classification::NotAssessed(reason);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(quantity_validation == Ok(()));
        assert(quantities_valid(ev));
    }
    match check {
        CheckId::SmallObjectTransitionOverhead => {
            #[cfg(inventory_verus)]
            proof! {
                assert(check == CheckId::SmallObjectTransitionOverhead);
            }
            match ev.transition_rule {
                TransitionRule::NotObserved => return Classification::NotEligible,
                TransitionRule::Observed => {}
            }
            let eligible = flux_core::transition_evidence_eligible(
                true,
                ev.cleanup_protected,
                ev.retention_active,
            );
            #[cfg(inventory_verus)]
            proof! {
                assert(eligible == (!ev.cleanup_protected && !ev.retention_active));
            }
            if !eligible {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(classify_spec);
                    assert(classify_spec(check, ev, rates, policy) == Classification::NotEligible);
                }
                return Classification::NotEligible;
            }
            if let Err(reason) = transition_billing_status(ev.object_billing) {
                #[cfg(inventory_verus)]
                proof! {
                    assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(reason)) by {
                        reveal(classify_spec);
                    }
                }
                return Classification::NotAssessed(reason);
            }
            let age = match ev.oldest_small_object_age_days {
                Some(age) => age,
                None => {
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(NotAssessedReason::MissingSmallObjectAge)) by {
                            reveal(classify_spec);
                        }
                    }
                    return Classification::NotAssessed(NotAssessedReason::MissingSmallObjectAge);
                }
            };
            let elapsed = flux_core::lookback_elapsed(age, policy.lookback_days);
            #[cfg(inventory_verus)]
            proof! {
                assert(elapsed == (age >= policy.lookback_days));
            }
            if !elapsed {
                #[cfg(inventory_verus)]
                proof! {
                    assert(classify_spec(check, ev, rates, policy) == Classification::BelowThreshold { delta_cents: 0
                    });
                }
                return Classification::BelowThreshold { delta_cents: 0 };
            }
            let penalty = match billing_penalty_bytes(ev.object_billing) {
                Ok(penalty) => penalty,
                Err(reason) => return Classification::NotAssessed(reason),
            };
            if penalty <= 0 {
                return Classification::BelowThreshold { delta_cents: 0 };
            }
            let _small_gib = match ev.small_object_gib {
                ObservedGib::Present(value) => value,
                ObservedGib::Missing => {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(classify_spec);
                        assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib));
                    }
                    return Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib);
                }
            };
            let rate = match rates.transition_overhead_per_gib_month {
                Some(rate) => rate,
                None => {
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(NotAssessedReason::MissingTransitionRate));
                    }
                    return Classification::NotAssessed(NotAssessedReason::MissingTransitionRate);
                }
            };
            if rate < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(NotAssessedReason::InvalidRate));
                }
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(classify_spec(check, ev, rates, policy) ==
                match checked_mul_spec(ev.small_object_gib, rate, NotAssessedReason::MissingSmallObjectGib) {
                Ok(amount) => threshold_classification_spec(amount, policy.threshold_cents as int),
                Err(reason) => Classification::NotAssessed(reason),
                });
            }
            let result = transition_overhead_cents(ev, rate);
            #[cfg(inventory_verus)]
            proof! {
                assert(ev.small_object_gib == ObservedGib::Present(_small_gib));
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(result == match checked_mul_spec(ev.small_object_gib, rate, NotAssessedReason::MissingSmallObjectGib) { Ok(amount) => Ok(amount as i128), Err(reason) => Err(reason) });
            }
            match result {
                Ok(amount) => threshold_classification(amount, policy.threshold_cents),
                Err(reason) => Classification::NotAssessed(reason),
            }
        }
        CheckId::UnusedReplicationDestination => {
            #[cfg(inventory_verus)]
            proof! {
                assert(check == CheckId::UnusedReplicationDestination);
            }
            match ev.replication {
                ReplicationConfig::NotConfigured => return Classification::NotEligible,
                ReplicationConfig::Configured => {}
            }
            match ev.replication_scope {
                None => {
                    return Classification::NotAssessed(NotAssessedReason::MissingReplicationScope);
                }
                Some(scope) => {
                    let replication_configured = ev.replication == ReplicationConfig::Configured;
                    let replication_only = scope == ReplicationScope::ReplicationOnly;
                    let eligible = flux_core::replication_cleanup_eligible(
                        replication_configured,
                        replication_only,
                        ev.cleanup_protected,
                        ev.retention_active,
                    );
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(eligible == (replication_configured && replication_only && !ev.cleanup_protected && !ev.retention_active));
                    }
                    #[cfg(not(inventory_verus))]
                    let _ = eligible;
                    match scope {
                        ReplicationScope::OtherDependencies => return Classification::NotEligible,
                        ReplicationScope::ReplicationOnly
                            if ev.cleanup_protected || ev.retention_active =>
                        {
                            return Classification::NotEligible;
                        }
                        ReplicationScope::ReplicationOnly => {}
                    }
                }
            }
            if let Err(reason) = replication_billing_status(ev.object_billing) {
                #[cfg(inventory_verus)]
                proof! {
                    assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(reason)) by {
                        reveal(classify_spec);
                    }
                }
                return Classification::NotAssessed(reason);
            }
            let days = match ev.days_unused {
                Some(days) => days,
                None => {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(classify_spec);
                    }
                    return Classification::NotAssessed(NotAssessedReason::MissingUnusedDays);
                }
            };
            let elapsed = flux_core::lookback_elapsed(days, policy.lookback_days);
            #[cfg(inventory_verus)]
            proof! {
                assert(elapsed == (days >= policy.lookback_days));
            }
            if !elapsed {
                #[cfg(inventory_verus)]
                proof! {
                    assert(classify_spec(check, ev, rates, policy) == Classification::BelowThreshold { delta_cents: 0
                    });
                }
                return Classification::BelowThreshold { delta_cents: 0 };
            }
            if replication_has_readers(ev.object_billing) {
                return Classification::BelowThreshold { delta_cents: 0 };
            }
            let _destination_gib = match ev.destination_gib {
                ObservedGib::Present(value) => value,
                ObservedGib::Missing => {
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(classify_spec);
                        assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(NotAssessedReason::MissingDestinationGib));
                    }
                    return Classification::NotAssessed(NotAssessedReason::MissingDestinationGib);
                }
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(ev.destination_gib == ObservedGib::Present(_destination_gib));
            }
            let rate = match rates.destination_per_gib_month {
                Some(rate) => rate,
                None => {
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(NotAssessedReason::MissingDestinationRate));
                    }
                    return Classification::NotAssessed(NotAssessedReason::MissingDestinationRate);
                }
            };
            if rate < 0 {
                #[cfg(inventory_verus)]
                proof! {
                    assert(classify_spec(check, ev, rates, policy) == Classification::NotAssessed(NotAssessedReason::InvalidRate));
                }
                return Classification::NotAssessed(NotAssessedReason::InvalidRate);
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(classify_spec(check, ev, rates, policy) ==
                match checked_mul_spec(ev.destination_gib, rate, NotAssessedReason::MissingDestinationGib) {
                Ok(amount) => threshold_classification_spec(amount, policy.threshold_cents as int),
                Err(reason) => Classification::NotAssessed(reason),
                });
            }
            let result = destination_waste_cents(ev, rate);
            #[cfg(inventory_verus)]
            proof! {
                assert(ev.destination_gib == ObservedGib::Present(_destination_gib));
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(result == match checked_mul_spec(ObservedGib::Present(_destination_gib), rate, NotAssessedReason::MissingDestinationGib) { Ok(amount) => Ok(amount as i128), Err(reason) => Err(reason) });
            }
            match result {
                Ok(amount) => threshold_classification(amount, policy.threshold_cents),
                Err(reason) => Classification::NotAssessed(reason),
            }
        }
    }
}

/// Classify one bucket using the row registered for its check ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, rates, policy_for_spec(check))))]
pub fn classify(check: CheckId, ev: BucketEvidence, rates: RateTable) -> Classification {
    let policy: CheckPolicy = *policy_for(check);
    classify_with_policy(check, ev, rates, policy)
}

/// Cleanup guidance is named only for priced outcomes.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == cleanup_guidance_spec(classification, check)))]
pub fn cleanup_guidance(classification: Classification, check: CheckId) -> Option<Remediation> {
    match classification {
        Classification::Priced { .. } => match check {
            CheckId::SmallObjectTransitionOverhead => {
                Some(Remediation::RemoveSmallObjectTransitionRule)
            }
            CheckId::UnusedReplicationDestination => {
                Some(Remediation::RemoveUnusedReplicationDestination)
            }
        },
        _ => None,
    }
}

/// Intake adapter from ID-bound S3 classifications to the published savings boundary.
#[path = "ws305/amount.rs"]
pub mod amount;
#[cfg(not(any(inventory_verus, flux)))]
#[path = "ws305/intake.rs"]
pub mod intake;

#[cfg(test)]
mod tests {
    use super::*;

    fn complete_object_billing() -> ObjectBillingEvidence {
        ObjectBillingEvidence {
            minimum_billable_size_bytes: Some(131_072),
            access_log_coverage: AccessLogCoverage::Complete,
            small_object_count: Some(1_000),
            small_object_bytes: Some(1_000 * 32_768),
            consumer_count: Some(0),
            reads_90d: Some(0),
        }
    }

    fn transition_ev(gib: Option<i128>, age: Option<i128>) -> BucketEvidence {
        BucketEvidence {
            transition_rule: TransitionRule::Observed,
            small_object_gib: ObservedGib::from_option(gib),
            oldest_small_object_age_days: age,
            replication: ReplicationConfig::NotConfigured,
            replication_scope: None,
            cleanup_protected: false,
            retention_active: false,
            destination_gib: ObservedGib::Missing,
            days_unused: None,
            object_billing: complete_object_billing(),
        }
    }

    fn destination_ev(gib: Option<i128>, days: Option<i128>) -> BucketEvidence {
        BucketEvidence {
            transition_rule: TransitionRule::NotObserved,
            small_object_gib: ObservedGib::Missing,
            oldest_small_object_age_days: None,
            replication: ReplicationConfig::Configured,
            replication_scope: Some(ReplicationScope::ReplicationOnly),
            cleanup_protected: false,
            retention_active: false,
            destination_gib: ObservedGib::from_option(gib),
            days_unused: days,
            object_billing: complete_object_billing(),
        }
    }

    fn rates() -> RateTable {
        RateTable {
            transition_overhead_per_gib_month: Some(3),
            destination_per_gib_month: Some(5),
        }
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::SmallObjectTransitionOverhead.as_str(),
            "ws305.small_object_transition_overhead"
        );
        assert_eq!(
            CheckId::UnusedReplicationDestination.as_str(),
            "ws305.unused_replication_destination"
        );
    }

    #[test]
    fn exact_minimum_size_has_no_billing_penalty() {
        let mut exact = transition_ev(Some(100), Some(45));
        exact.object_billing.small_object_bytes = Some(1_000 * 131_072);
        assert_eq!(
            classify(CheckId::SmallObjectTransitionOverhead, exact, rates()),
            Classification::BelowThreshold { delta_cents: 0 }
        );
    }

    #[test]
    fn missing_object_size_evidence_is_not_assessed() {
        let mut missing = transition_ev(Some(100), Some(45));
        missing.object_billing.small_object_count = None;
        assert_eq!(
            classify(CheckId::SmallObjectTransitionOverhead, missing, rates()),
            Classification::NotAssessed(NotAssessedReason::MissingObjectSizeEvidence)
        );
    }

    #[test]
    fn replication_with_consumer_or_reads_is_not_waste() {
        let mut consumer = destination_ev(Some(50), Some(120));
        consumer.object_billing.consumer_count = Some(1);
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, consumer, rates()),
            Classification::BelowThreshold { delta_cents: 0 }
        );
        let mut reads = destination_ev(Some(50), Some(120));
        reads.object_billing.reads_90d = Some(3);
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, reads, rates()),
            Classification::BelowThreshold { delta_cents: 0 }
        );
    }

    #[test]
    fn missing_read_evidence_is_not_assessed() {
        let mut missing = destination_ev(Some(50), Some(120));
        missing.object_billing.reads_90d = None;
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, missing, rates()),
            Classification::NotAssessed(NotAssessedReason::MissingReadEvidence)
        );
    }

    // ---- small-object transition overhead happy path ----

    #[test]
    fn billing_evidence_is_required_for_the_matching_check() {
        let mut transition = transition_ev(Some(100), Some(45));
        transition.object_billing.minimum_billable_size_bytes = None;
        assert_eq!(
            classify(CheckId::SmallObjectTransitionOverhead, transition, rates()),
            Classification::NotAssessed(NotAssessedReason::MissingMinimumBillableSize)
        );

        let mut invalid_size = transition_ev(Some(100), Some(45));
        invalid_size.object_billing.minimum_billable_size_bytes = Some(-1);
        assert_eq!(
            classify(
                CheckId::SmallObjectTransitionOverhead,
                invalid_size,
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidMinimumBillableSize)
        );

        let mut replication = destination_ev(Some(50), Some(120));
        replication.object_billing.access_log_coverage = AccessLogCoverage::Missing;
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, replication, rates()),
            Classification::NotAssessed(NotAssessedReason::MissingAccessLogCoverage)
        );
        replication.object_billing.access_log_coverage = AccessLogCoverage::Incomplete;
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, replication, rates()),
            Classification::NotAssessed(NotAssessedReason::IncompleteAccessLogCoverage)
        );
    }

    #[test]
    fn transition_priced_at_default_threshold() {
        // 100 GiB * 3 = 300 >= 100 => Priced(300).
        let e = transition_ev(Some(100), Some(45));
        let c = classify(CheckId::SmallObjectTransitionOverhead, e, rates());
        assert_eq!(c, Classification::Priced { monthly_cents: 300 });
        assert_eq!(
            cleanup_guidance(c, CheckId::SmallObjectTransitionOverhead),
            Some(Remediation::RemoveSmallObjectTransitionRule)
        );
    }

    #[test]
    fn transition_below_lookback_is_below_threshold_zero() {
        // Age 20 < 30 lookback: objects may still be in flight; no claim.
        let c = classify(
            CheckId::SmallObjectTransitionOverhead,
            transition_ev(Some(100), Some(20)),
            rates(),
        );
        assert_eq!(c, Classification::BelowThreshold { delta_cents: 0 });
    }

    #[test]
    fn transition_lookback_boundary_is_inclusive() {
        // age exactly == lookback counts; one day younger does not.
        let at = classify(
            CheckId::SmallObjectTransitionOverhead,
            transition_ev(Some(100), Some(30)),
            rates(),
        );
        assert_eq!(at, Classification::Priced { monthly_cents: 300 });
        let younger = classify(
            CheckId::SmallObjectTransitionOverhead,
            transition_ev(Some(100), Some(29)),
            rates(),
        );
        assert_eq!(younger, Classification::BelowThreshold { delta_cents: 0 });
    }

    #[test]
    fn zero_small_object_gib_never_prices() {
        let c = classify(
            CheckId::SmallObjectTransitionOverhead,
            transition_ev(Some(0), Some(45)),
            rates(),
        );
        assert_eq!(c, Classification::BelowThreshold { delta_cents: 0 });
    }

    // ---- unused replication destination happy path ----

    #[test]
    fn destination_priced_when_unused_past_lookback() {
        // 50 GiB * 5 = 250 >= 100 => Priced(250).
        let e = destination_ev(Some(50), Some(120));
        let c = classify(CheckId::UnusedReplicationDestination, e, rates());
        assert_eq!(c, Classification::Priced { monthly_cents: 250 });
        assert_eq!(
            cleanup_guidance(c, CheckId::UnusedReplicationDestination),
            Some(Remediation::RemoveUnusedReplicationDestination)
        );
    }

    #[test]
    fn destination_recently_used_is_below_threshold() {
        let c = classify(
            CheckId::UnusedReplicationDestination,
            destination_ev(Some(50), Some(5)),
            rates(),
        );
        assert_eq!(c, Classification::BelowThreshold { delta_cents: 0 });
    }

    // ---- eligibility isolation ----

    #[test]
    fn unobserved_transition_rule_is_not_eligible() {
        let mut e = transition_ev(Some(100), Some(45));
        e.transition_rule = TransitionRule::NotObserved;
        assert_eq!(
            classify(CheckId::SmallObjectTransitionOverhead, e, rates()),
            Classification::NotEligible
        );
    }

    #[test]
    fn unconfigured_replication_is_not_eligible() {
        let mut e = destination_ev(Some(50), Some(120));
        e.replication = ReplicationConfig::NotConfigured;
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, e, rates()),
            Classification::NotEligible
        );
    }

    #[test]
    fn incomplete_or_shared_destination_scope_never_guides_cleanup() {
        let evidence = destination_ev(Some(50), Some(120));
        let mut missing = evidence;
        missing.replication_scope = None;
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, missing, rates()),
            Classification::NotAssessed(NotAssessedReason::MissingReplicationScope)
        );
        let mut shared = evidence;
        shared.replication_scope = Some(ReplicationScope::OtherDependencies);
        let classification = classify(CheckId::UnusedReplicationDestination, shared, rates());
        assert_eq!(classification, Classification::NotEligible);
        assert_eq!(
            cleanup_guidance(classification, CheckId::UnusedReplicationDestination),
            None
        );
    }

    #[test]
    fn checks_are_independent_on_same_bucket() {
        // Both signals proven: each check prices only its own quantity.
        let e = BucketEvidence {
            transition_rule: TransitionRule::Observed,
            small_object_gib: ObservedGib::Present(100),
            oldest_small_object_age_days: Some(45),
            replication: ReplicationConfig::Configured,
            replication_scope: Some(ReplicationScope::ReplicationOnly),
            cleanup_protected: false,
            retention_active: false,
            destination_gib: ObservedGib::Present(50),
            days_unused: Some(120),
            object_billing: complete_object_billing(),
        };
        let a = classify(CheckId::SmallObjectTransitionOverhead, e, rates());
        let b = classify(CheckId::UnusedReplicationDestination, e, rates());
        assert_eq!(a, Classification::Priced { monthly_cents: 300 });
        assert_eq!(b, Classification::Priced { monthly_cents: 250 });
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exact_equality_flags() {
        // 50 GiB * 2 = 100 == threshold => Priced.
        let r = RateTable {
            transition_overhead_per_gib_month: Some(2),
            destination_per_gib_month: Some(5),
        };
        let c = classify(
            CheckId::SmallObjectTransitionOverhead,
            transition_ev(Some(50), Some(45)),
            r,
        );
        assert_eq!(c, Classification::Priced { monthly_cents: 100 });
    }

    #[test]
    fn threshold_one_below_does_not_flag() {
        let r = RateTable {
            transition_overhead_per_gib_month: Some(2),
            destination_per_gib_month: Some(5),
        };
        let c = classify(
            CheckId::SmallObjectTransitionOverhead,
            transition_ev(Some(49), Some(45)),
            r,
        );
        assert_eq!(c, Classification::BelowThreshold { delta_cents: 98 });
    }

    // ---- not-assessed gating (adverse cases) ----

    #[test]
    fn missing_evidence_is_not_assessed_not_zero() {
        assert_eq!(
            classify(
                CheckId::SmallObjectTransitionOverhead,
                transition_ev(None, Some(45)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingSmallObjectGib)
        );
        assert_eq!(
            classify(
                CheckId::SmallObjectTransitionOverhead,
                transition_ev(Some(100), None),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingSmallObjectAge)
        );
        assert_eq!(
            classify(
                CheckId::UnusedReplicationDestination,
                destination_ev(None, Some(120)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingDestinationGib)
        );
        assert_eq!(
            classify(
                CheckId::UnusedReplicationDestination,
                destination_ev(Some(50), None),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingUnusedDays)
        );
    }

    #[test]
    fn missing_rate_is_not_assessed_not_priced() {
        let r = RateTable {
            transition_overhead_per_gib_month: None,
            destination_per_gib_month: None,
        };
        assert_eq!(
            classify(
                CheckId::SmallObjectTransitionOverhead,
                transition_ev(Some(100), Some(45)),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::MissingTransitionRate)
        );
        assert_eq!(
            classify(
                CheckId::UnusedReplicationDestination,
                destination_ev(Some(50), Some(120)),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::MissingDestinationRate)
        );
    }

    #[test]
    fn negative_rate_is_invalid_rate_not_savings() {
        let r = RateTable {
            transition_overhead_per_gib_month: Some(-3),
            destination_per_gib_month: Some(-5),
        };
        assert_eq!(
            classify(
                CheckId::SmallObjectTransitionOverhead,
                transition_ev(Some(100), Some(45)),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        assert_eq!(
            classify(
                CheckId::UnusedReplicationDestination,
                destination_ev(Some(50), Some(120)),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn negative_quantities_are_invalid() {
        let mut e = transition_ev(Some(-1), Some(45));
        assert_eq!(
            classify(CheckId::SmallObjectTransitionOverhead, e, rates()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        e = destination_ev(Some(50), Some(-5));
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, e, rates()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        let c = classify(
            CheckId::SmallObjectTransitionOverhead,
            transition_ev(Some(i128::MAX), Some(45)),
            RateTable {
                transition_overhead_per_gib_month: Some(i128::MAX),
                destination_per_gib_month: Some(5),
            },
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    // ---- no double counting: one classification per (check, bucket) ----

    #[test]
    fn duplicate_evidence_yields_identical_classification() {
        let e = transition_ev(Some(100), Some(45));
        let a = classify(CheckId::SmallObjectTransitionOverhead, e, rates());
        let b = classify(CheckId::SmallObjectTransitionOverhead, e, rates());
        assert_eq!(a, b);
        assert_eq!(a, Classification::Priced { monthly_cents: 300 });
    }

    #[test]
    fn below_threshold_and_not_assessed_never_name_guidance() {
        assert_eq!(
            cleanup_guidance(
                Classification::BelowThreshold { delta_cents: 1 },
                CheckId::SmallObjectTransitionOverhead
            ),
            None
        );
        assert_eq!(
            cleanup_guidance(
                Classification::NotAssessed(NotAssessedReason::MissingTransitionRate),
                CheckId::SmallObjectTransitionOverhead
            ),
            None
        );
        assert_eq!(
            cleanup_guidance(
                Classification::NotEligible,
                CheckId::UnusedReplicationDestination
            ),
            None
        );
    }

    #[test]
    fn policy_table_rows_carry_stable_ids() {
        assert_eq!(
            policy_for(CheckId::SmallObjectTransitionOverhead).id,
            "ws305.small_object_transition_overhead"
        );
        assert_eq!(
            policy_for(CheckId::SmallObjectTransitionOverhead).threshold_cents,
            100
        );
        assert_eq!(
            policy_for(CheckId::SmallObjectTransitionOverhead).lookback_days,
            30
        );
        assert_eq!(
            policy_for(CheckId::UnusedReplicationDestination).id,
            "ws305.unused_replication_destination"
        );
        assert_eq!(
            policy_for(CheckId::UnusedReplicationDestination).threshold_cents,
            100
        );
        assert_eq!(
            policy_for(CheckId::UnusedReplicationDestination).lookback_days,
            30
        );
        assert!(
            policy_for(CheckId::SmallObjectTransitionOverhead)
                .evidenced_signal
                .contains("inventory")
        );
        assert!(
            policy_for(CheckId::UnusedReplicationDestination)
                .evidenced_signal
                .contains("scope")
        );
        assert!(
            policy_for(CheckId::SmallObjectTransitionOverhead)
                .exclusions
                .contains("without")
        );
        assert!(
            policy_for(CheckId::UnusedReplicationDestination)
                .remediation
                .contains("remove")
        );
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{
        BucketEvidence, CheckId, Classification, NotAssessedReason, RateTable, ReplicationConfig,
        ReplicationScope, TransitionRule, classify, threshold_classification,
    };

    fn transition(gib: i128, age: i128) -> BucketEvidence {
        BucketEvidence {
            transition_rule: TransitionRule::Observed,
            small_object_gib: ObservedGib::Present(gib),
            oldest_small_object_age_days: Some(age),
            replication: ReplicationConfig::NotConfigured,
            replication_scope: None,
            cleanup_protected: false,
            retention_active: false,
            destination_gib: ObservedGib::Missing,
            days_unused: None,
            object_billing: complete_object_billing(),
        }
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn exact_threshold_either_side() {
        let amount: i128 = kani::any();
        kani::assume(amount >= 0 && amount <= 1_000_000);
        match threshold_classification(amount, 100) {
            Classification::Priced { monthly_cents } => {
                assert!(monthly_cents == amount && amount >= 100 && amount > 0);
                kani::cover!(amount == 100, "exact threshold covered");
            }
            Classification::BelowThreshold { delta_cents } => {
                assert!(delta_cents == amount && amount < 100);
                kani::cover!(amount == 99, "below threshold covered");
            }
            _ => unreachable!(),
        }
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn duplicate_evidence_is_idempotent() {
        let gib: i128 = kani::any();
        kani::assume(gib >= 0 && gib <= 10_000);
        let evidence = transition(gib, 45);
        let rates = RateTable {
            transition_overhead_per_gib_month: Some(3),
            destination_per_gib_month: None,
        };
        let first = classify(CheckId::SmallObjectTransitionOverhead, evidence, rates);
        let second = classify(CheckId::SmallObjectTransitionOverhead, evidence, rates);
        assert_eq!(first, second);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn missing_dependency_scope_fails_closed() {
        let evidence = BucketEvidence {
            transition_rule: TransitionRule::NotObserved,
            small_object_gib: ObservedGib::Missing,
            oldest_small_object_age_days: None,
            replication: ReplicationConfig::Configured,
            replication_scope: None,
            cleanup_protected: false,
            retention_active: false,
            destination_gib: ObservedGib::Present(50),
            days_unused: Some(120),
            object_billing: complete_object_billing(),
        };
        let rates = RateTable {
            transition_overhead_per_gib_month: None,
            destination_per_gib_month: Some(5),
        };
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, evidence, rates),
            Classification::NotAssessed(NotAssessedReason::MissingReplicationScope)
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn protection_and_retention_block_cleanup() {
        let mut evidence = transition(100, 45);
        let rates = RateTable {
            transition_overhead_per_gib_month: Some(3),
            destination_per_gib_month: Some(5),
        };
        evidence.cleanup_protected = true;
        assert_eq!(
            classify(CheckId::SmallObjectTransitionOverhead, evidence, rates),
            Classification::NotEligible
        );
        evidence.cleanup_protected = false;
        evidence.retention_active = true;
        assert_eq!(
            classify(CheckId::SmallObjectTransitionOverhead, evidence, rates),
            Classification::NotEligible
        );
        evidence.replication = ReplicationConfig::Configured;
        evidence.replication_scope = Some(ReplicationScope::ReplicationOnly);
        evidence.destination_gib = ObservedGib::Present(50);
        evidence.days_unused = Some(120);
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, evidence, rates),
            Classification::NotEligible
        );
    }
}
