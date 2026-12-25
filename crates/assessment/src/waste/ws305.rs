//! ws305 — S3 lifecycle waste checks: small-object transition overhead and
//! unused replication destination. Pure and deterministic; no I/O.
//!
//! Small-object transition overhead: objects below the destination tier's
//! minimum billable size are billed at that minimum, so a lifecycle rule can
//! make them cost more than they did before the transition. The finding never
//! carries a savings claim, because removing the rule does not restore objects
//! that already moved.
//! Unused replication destination: a replica nobody references or read during
//! complete 90-day logs keeps paying destination storage; the claim is that
//! monthly storage charge.
//!
//! Missing evidence yields [`Classification::NotAssessed`], never a zero.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "ws305/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
verus! {

pub open spec fn negative_spec(value: Option<i128>) -> bool {
    value is Some && value->Some_0 < 0
}

pub open spec fn quantities_valid_spec(ev: BucketEvidence) -> bool {
    !negative_spec(ev.oldest_small_object_age_days)
        && !negative_spec(ev.destination_gib)
        && !negative_spec(ev.days_unused)
        && !negative_spec(ev.object_billing.minimum_billable_size_bytes)
        && !negative_spec(ev.object_billing.small_object_count)
        && !negative_spec(ev.object_billing.small_object_bytes)
        && !negative_spec(ev.object_billing.consumer_count)
        && !negative_spec(ev.object_billing.reads_90d)
}

pub open spec fn fits_i128(value: int) -> bool {
    i128::MIN as int <= value && value <= i128::MAX as int
}

/// Bytes billed at the destination tier beyond the bytes actually stored.
pub open spec fn billing_penalty_spec(billing: ObjectBillingEvidence) -> Result<int, NotAssessedReason> {
    if billing.minimum_billable_size_bytes is None {
        Err(NotAssessedReason::MissingMinimumBillableSize)
    } else if billing.small_object_count is None || billing.small_object_bytes is None {
        Err(NotAssessedReason::MissingObjectSizeEvidence)
    } else {
        let billed = billing.small_object_count->Some_0 * billing.minimum_billable_size_bytes->Some_0;
        let penalty = billed - billing.small_object_bytes->Some_0;
        if fits_i128(billed) && fits_i128(penalty) {
            Ok(penalty)
        } else {
            Err(NotAssessedReason::ArithmeticOverflow)
        }
    }
}

pub open spec fn has_readers_spec(billing: ObjectBillingEvidence) -> Result<bool, NotAssessedReason> {
    match billing.access_log_coverage {
        AccessLogCoverage::Missing => Err(NotAssessedReason::MissingAccessLogCoverage),
        AccessLogCoverage::Incomplete => Err(NotAssessedReason::IncompleteAccessLogCoverage),
        AccessLogCoverage::Complete => if billing.consumer_count is None || billing.reads_90d is None {
            Err(NotAssessedReason::MissingReadEvidence)
        } else {
            Ok(billing.consumer_count->Some_0 > 0 || billing.reads_90d->Some_0 > 0)
        },
    }
}

pub open spec fn classify_transition_spec(ev: BucketEvidence, monthly_cents: i128) -> Classification {
    if ev.transition_rule is NotObserved || ev.cleanup_protected || ev.retention_active {
        Classification::NotEligible
    } else {
        match (billing_penalty_spec(ev.object_billing), ev.oldest_small_object_age_days) {
            (Err(reason), _) => Classification::NotAssessed(reason),
            (Ok(_), None) => Classification::NotAssessed(NotAssessedReason::MissingSmallObjectAge),
            (Ok(penalty), Some(age)) => if age < 30 {
                Classification::NoFinding(NoFindingReason::InsideLookback)
            } else if penalty <= 0 {
                Classification::NoFinding(NoFindingReason::NoSmallObjectPenaltyAtThreshold)
            } else if monthly_cents < 0 {
                Classification::NoFinding(NoFindingReason::TransitionLowersCost)
            } else {
                Classification::WasteWithoutSavings { delta_cents: monthly_cents }
            },
        }
    }
}

pub open spec fn classify_replication_spec(ev: BucketEvidence, monthly_cents: i128) -> Classification {
    match (ev.replication, ev.replication_scope) {
        (ReplicationConfig::NotConfigured, _) => Classification::NotEligible,
        (ReplicationConfig::Configured, None) => {
            Classification::NotAssessed(NotAssessedReason::MissingReplicationScope)
        },
        (ReplicationConfig::Configured, Some(ReplicationScope::OtherDependencies)) => Classification::NotEligible,
        (ReplicationConfig::Configured, Some(ReplicationScope::RequiredForRecovery)) => Classification::NotEligible,
        (ReplicationConfig::Configured, Some(ReplicationScope::ReplicationOnly)) => {
            if ev.cleanup_protected || ev.retention_active {
                Classification::NotEligible
            } else {
                match (has_readers_spec(ev.object_billing), ev.days_unused, ev.destination_gib) {
                    (Err(reason), _, _) => Classification::NotAssessed(reason),
                    (Ok(true), _, _) => Classification::NoFinding(NoFindingReason::ConsumerExists),
                    (Ok(false), None, _) => Classification::NotAssessed(NotAssessedReason::MissingUnusedDays),
                    (Ok(false), Some(days), gib) => if days < 90 {
                        Classification::NoFinding(NoFindingReason::InsideLookback)
                    } else if gib is None {
                        Classification::NotAssessed(NotAssessedReason::MissingDestinationGib)
                    } else if monthly_cents > 0 {
                        Classification::Priced { monthly_cents }
                    } else {
                        Classification::WasteWithoutSavings { delta_cents: monthly_cents }
                    },
                }
            }
        },
    }
}

pub open spec fn classify_spec(check: CheckId, ev: BucketEvidence, monthly_cents: i128) -> Classification {
    if !quantities_valid_spec(ev) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match check {
            CheckId::SmallObjectTransitionOverhead => classify_transition_spec(ev, monthly_cents),
            CheckId::UnusedReplicationDestination => classify_replication_spec(ev, monthly_cents),
        }
    }
}

} // verus!

/// Stable check IDs, one per S3 lifecycle waste kind.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Small objects that a lifecycle rule moved to a tier billing them at a
    /// larger minimum size.
    SmallObjectTransitionOverhead,
    /// Replication destination nobody reads that is still billed.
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
    /// The destination has no writers beyond this replication rule.
    ReplicationOnly,
    /// Other dependencies exist; cleanup is not safe.
    OtherDependencies,
    /// The destination is a declared disaster-recovery copy.
    RequiredForRecovery,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingSmallObjectAge,
    MissingUnusedDays,
    MissingDestinationGib,
    MissingReplicationScope,
    MissingMinimumBillableSize,
    MissingObjectSizeEvidence,
    MissingAccessLogCoverage,
    IncompleteAccessLogCoverage,
    MissingReadEvidence,
    InvalidQuantity,
    ArithmeticOverflow,
}

/// Why complete evidence yields no finding.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    /// The objects or the destination have not been idle long enough.
    InsideLookback,
    /// Every object already reaches the tier's minimum billable size.
    NoSmallObjectPenaltyAtThreshold,
    /// The transition costs less overall despite the minimum billable size.
    TransitionLowersCost,
    /// The destination has a consumer or was read in the last 90 days.
    ConsumerExists,
}

/// The outcome for one (check, bucket) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Waste with a positive avoidable monthly charge.
    Priced { monthly_cents: i128 },
    /// Waste without a savings claim. `delta_cents` is the measured monthly
    /// extra cost, rounded down.
    WasteWithoutSavings { delta_cents: i128 },
    /// Complete evidence contradicts the check's predicate.
    NoFinding(NoFindingReason),
    /// Evidence insufficient — no finding and no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Bucket state does not match the check's eligible kind.
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    RemoveSmallObjectTransitionRule,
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

/// Object-size billing and destination access-log evidence.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectBillingEvidence {
    /// Destination-tier minimum billable size per object, in bytes.
    pub minimum_billable_size_bytes: Option<i128>,
    /// Completeness of access logs for the destination's 90-day window.
    pub access_log_coverage: AccessLogCoverage,
    /// Transitioned objects at or below the minimum billable size.
    pub small_object_count: Option<i128>,
    /// Stored bytes of the objects counted by `small_object_count`.
    pub small_object_bytes: Option<i128>,
    /// Consumer or policy references to the replication destination.
    pub consumer_count: Option<i128>,
    /// Read requests against the replication destination over 90 days.
    pub reads_90d: Option<i128>,
}

/// Proven per-bucket evidence. Absent fields mean unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub transition_rule: TransitionRule,
    /// Age in days of the oldest transitioned small object.
    pub oldest_small_object_age_days: Option<i128>,
    pub replication: ReplicationConfig,
    /// Who depends on the destination, when that is fully observed.
    pub replication_scope: Option<ReplicationScope>,
    /// Whether cleanup is blocked by bucket policy or explicit protection.
    pub cleanup_protected: bool,
    /// Whether retention/Object Lock blocks cleanup guidance.
    pub retention_active: bool,
    /// GiB stored at the replication destination, proven from metrics.
    pub destination_gib: Option<i128>,
    /// Days since the destination was last used.
    pub days_unused: Option<i128>,
    pub object_billing: ObjectBillingEvidence,
}

/// One row of the policy table: the full specification of a check ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckPolicy {
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub evidenced_signal: &'static str,
    pub signal_units: &'static str,
    pub lookback_days: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const TRANSITION_POLICY: CheckPolicy = CheckPolicy {
    check: CheckId::SmallObjectTransitionOverhead,
    eligible_kind: "s3.bucket.transition_rule_observed",
    aws_source: "s3:GetLifecycleConfiguration+s3:GetBucketInventory",
    evidenced_signal: "transitioned objects stored below the destination tier's minimum billable size and older than the lookback, whose transition does not lower the monthly cost",
    signal_units: "objects; stored bytes; minimum billable bytes per object; monthly USD cents",
    lookback_days: flux_core::TRANSITION_LOOKBACK_DAYS,
    exclusions: "buckets without a transition rule, and protected or retained buckets",
    remediation: "remove the transition rule for objects below the minimum billable size when it costs more each month",
};

#[cfg(not(inventory_verus))]
pub const REPLICATION_POLICY: CheckPolicy = CheckPolicy {
    check: CheckId::UnusedReplicationDestination,
    eligible_kind: "s3.bucket.replication_configured",
    aws_source: "s3:GetBucketReplication+s3:GetBucketMetrics+complete destination dependency inventory",
    evidenced_signal: "replication-only destination without consumers and without reads in complete 90-day access logs",
    signal_units: "consumers; reads per 90 days; destination GiB; monthly USD cents",
    lookback_days: flux_core::REPLICATION_LOOKBACK_DAYS,
    exclusions: "required disaster-recovery destinations, shared destinations, and protected or retained buckets",
    remediation: "confirm the replication intent with the owner, then remove or repurpose the destination",
};

#[cfg(not(inventory_verus))]
pub const fn policy_for(check: CheckId) -> &'static CheckPolicy {
    match check {
        CheckId::SmallObjectTransitionOverhead => &TRANSITION_POLICY,
        CheckId::UnusedReplicationDestination => &REPLICATION_POLICY,
    }
}

/// Normalize the numerator of an observed usage charge to the documented
/// 30-day billing month; the caller retains its checked rational denominator.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Some <==> fits_i128(observed_numerator * 30),
    result is Some ==> result->Some_0 == observed_numerator * 30,
))]
pub(crate) fn monthly_usage_numerator(observed_numerator: i128) -> Option<i128> {
    observed_numerator.checked_mul(30)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == negative_spec(value)))]
fn negative(value: Option<i128>) -> bool {
    match value {
        Some(value) => value < 0,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quantities_valid_spec(ev)))]
pub(crate) fn quantities_valid(ev: BucketEvidence) -> bool {
    !negative(ev.oldest_small_object_age_days)
        && !negative(ev.destination_gib)
        && !negative(ev.days_unused)
        && !negative(ev.object_billing.minimum_billable_size_bytes)
        && !negative(ev.object_billing.small_object_count)
        && !negative(ev.object_billing.small_object_bytes)
        && !negative(ev.object_billing.consumer_count)
        && !negative(ev.object_billing.reads_90d)
}

/// Bytes billed at the destination tier beyond the bytes actually stored.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match billing_penalty_spec(billing) {
        Ok(penalty) => result is Ok && result->Ok_0 == penalty,
        Err(reason) => result == Err::<i128, NotAssessedReason>(reason),
    },
))]
pub fn billing_penalty_bytes(billing: ObjectBillingEvidence) -> Result<i128, NotAssessedReason> {
    let Some(minimum) = billing.minimum_billable_size_bytes else {
        return Err(NotAssessedReason::MissingMinimumBillableSize);
    };
    let (Some(count), Some(bytes)) = (billing.small_object_count, billing.small_object_bytes)
    else {
        return Err(NotAssessedReason::MissingObjectSizeEvidence);
    };
    let Some(billed) = count.checked_mul(minimum) else {
        return Err(NotAssessedReason::ArithmeticOverflow);
    };
    match billed.checked_sub(bytes) {
        Some(penalty) => Ok(penalty),
        None => Err(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == has_readers_spec(billing)))]
fn has_readers(billing: ObjectBillingEvidence) -> Result<bool, NotAssessedReason> {
    match billing.access_log_coverage {
        AccessLogCoverage::Missing => Err(NotAssessedReason::MissingAccessLogCoverage),
        AccessLogCoverage::Incomplete => Err(NotAssessedReason::IncompleteAccessLogCoverage),
        AccessLogCoverage::Complete => match (billing.consumer_count, billing.reads_90d) {
            (Some(consumers), Some(reads)) => Ok(consumers > 0 || reads > 0),
            _ => Err(NotAssessedReason::MissingReadEvidence),
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_transition_spec(ev, monthly_cents)))]
fn classify_transition(ev: BucketEvidence, monthly_cents: i128) -> Classification {
    match ev.transition_rule {
        TransitionRule::NotObserved => return Classification::NotEligible,
        TransitionRule::Observed => {}
    }
    if !flux_core::cleanup_allowed(ev.cleanup_protected, ev.retention_active) {
        return Classification::NotEligible;
    }
    let penalty = match billing_penalty_bytes(ev.object_billing) {
        Ok(penalty) => penalty,
        Err(reason) => return Classification::NotAssessed(reason),
    };
    let Some(age) = ev.oldest_small_object_age_days else {
        return Classification::NotAssessed(NotAssessedReason::MissingSmallObjectAge);
    };
    if !flux_core::lookback_elapsed(age, flux_core::TRANSITION_LOOKBACK_DAYS) {
        return Classification::NoFinding(NoFindingReason::InsideLookback);
    }
    if !flux_core::penalty_applies(penalty) {
        return Classification::NoFinding(NoFindingReason::NoSmallObjectPenaltyAtThreshold);
    }
    if monthly_cents < 0 {
        return Classification::NoFinding(NoFindingReason::TransitionLowersCost);
    }
    Classification::WasteWithoutSavings {
        delta_cents: monthly_cents,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_replication_spec(ev, monthly_cents)))]
fn classify_replication(ev: BucketEvidence, monthly_cents: i128) -> Classification {
    match ev.replication {
        ReplicationConfig::NotConfigured => return Classification::NotEligible,
        ReplicationConfig::Configured => {}
    }
    match ev.replication_scope {
        None => return Classification::NotAssessed(NotAssessedReason::MissingReplicationScope),
        Some(ReplicationScope::OtherDependencies | ReplicationScope::RequiredForRecovery) => {
            return Classification::NotEligible;
        }
        Some(ReplicationScope::ReplicationOnly) => {}
    }
    if !flux_core::cleanup_allowed(ev.cleanup_protected, ev.retention_active) {
        return Classification::NotEligible;
    }
    match has_readers(ev.object_billing) {
        Err(reason) => return Classification::NotAssessed(reason),
        Ok(true) => return Classification::NoFinding(NoFindingReason::ConsumerExists),
        Ok(false) => {}
    }
    let Some(days) = ev.days_unused else {
        return Classification::NotAssessed(NotAssessedReason::MissingUnusedDays);
    };
    if !flux_core::lookback_elapsed(days, flux_core::REPLICATION_LOOKBACK_DAYS) {
        return Classification::NoFinding(NoFindingReason::InsideLookback);
    }
    if ev.destination_gib.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDestinationGib);
    }
    if flux_core::charge_is_positive(monthly_cents) {
        Classification::Priced { monthly_cents }
    } else {
        Classification::WasteWithoutSavings {
            delta_cents: monthly_cents,
        }
    }
}

/// Classify one bucket. `monthly_cents` is the resolved monthly charge of the
/// selected check: the transition's extra cost, or the destination's storage.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, monthly_cents)))]
pub fn classify(check: CheckId, ev: BucketEvidence, monthly_cents: i128) -> Classification {
    if !quantities_valid(ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match check {
        CheckId::SmallObjectTransitionOverhead => classify_transition(ev, monthly_cents),
        CheckId::UnusedReplicationDestination => classify_replication(ev, monthly_cents),
    }
}

/// Exact USD micros of a positive monthly charge; `None` when it is not
/// positive or does not fit.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Some <==> 0 < monthly_cents && monthly_cents * 10_000 <= u64::MAX,
    result is Some ==> result->Some_0 == monthly_cents * 10_000,
))]
pub fn savings_micros(monthly_cents: i128) -> Option<u64> {
    if !flux_core::charge_is_positive(monthly_cents) {
        return None;
    }
    match u64::try_from(monthly_cents) {
        Ok(cents) => cents.checked_mul(10_000),
        Err(_) => None,
    }
}

/// Cleanup guidance is named only when the bucket costs more each month.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Some <==> match classification {
        Classification::Priced { .. } => true,
        Classification::WasteWithoutSavings { delta_cents } => delta_cents > 0,
        _ => false,
    },
    result is Some ==> result->Some_0 == match check {
        CheckId::SmallObjectTransitionOverhead => Remediation::RemoveSmallObjectTransitionRule,
        CheckId::UnusedReplicationDestination => Remediation::RemoveUnusedReplicationDestination,
    },
))]
pub fn cleanup_guidance(classification: Classification, check: CheckId) -> Option<Remediation> {
    match classification {
        Classification::Priced { .. } => {}
        Classification::WasteWithoutSavings { delta_cents }
            if flux_core::charge_is_positive(delta_cents) => {}
        _ => return None,
    }
    Some(match check {
        CheckId::SmallObjectTransitionOverhead => Remediation::RemoveSmallObjectTransitionRule,
        CheckId::UnusedReplicationDestination => Remediation::RemoveUnusedReplicationDestination,
    })
}

/// Intake adapter from ID-bound S3 classifications to the published savings boundary.
#[cfg(not(any(inventory_verus, flux)))]
#[path = "ws305/intake.rs"]
pub mod intake;

#[cfg(test)]
mod tests {
    use super::*;

    fn transition() -> BucketEvidence {
        BucketEvidence {
            transition_rule: TransitionRule::Observed,
            oldest_small_object_age_days: Some(30),
            replication: ReplicationConfig::NotConfigured,
            replication_scope: None,
            cleanup_protected: false,
            retention_active: false,
            destination_gib: None,
            days_unused: None,
            object_billing: ObjectBillingEvidence {
                minimum_billable_size_bytes: Some(131_072),
                access_log_coverage: AccessLogCoverage::Missing,
                small_object_count: Some(1_000),
                small_object_bytes: Some(1_000 * 32_768),
                consumer_count: None,
                reads_90d: None,
            },
        }
    }

    fn replication() -> BucketEvidence {
        BucketEvidence {
            transition_rule: TransitionRule::NotObserved,
            oldest_small_object_age_days: None,
            replication: ReplicationConfig::Configured,
            replication_scope: Some(ReplicationScope::ReplicationOnly),
            cleanup_protected: false,
            retention_active: false,
            destination_gib: Some(50),
            days_unused: Some(90),
            object_billing: ObjectBillingEvidence {
                minimum_billable_size_bytes: None,
                access_log_coverage: AccessLogCoverage::Complete,
                small_object_count: None,
                small_object_bytes: None,
                consumer_count: Some(0),
                reads_90d: Some(0),
            },
        }
    }

    fn assert_transition(
        change: impl FnOnce(&mut BucketEvidence),
        monthly_cents: i128,
        expected: Classification,
    ) {
        let mut evidence = transition();
        change(&mut evidence);
        assert_eq!(
            classify(
                CheckId::SmallObjectTransitionOverhead,
                evidence,
                monthly_cents
            ),
            expected
        );
    }

    fn assert_replication(change: impl FnOnce(&mut BucketEvidence), expected: Classification) {
        let mut evidence = replication();
        change(&mut evidence);
        assert_eq!(
            classify(CheckId::UnusedReplicationDestination, evidence, 115),
            expected
        );
    }

    #[test]
    fn small_objects_that_cost_more_are_waste_without_a_savings_claim() {
        for monthly_cents in [0, 1, i128::MAX] {
            assert_transition(
                |_| {},
                monthly_cents,
                Classification::WasteWithoutSavings {
                    delta_cents: monthly_cents,
                },
            );
        }
        assert_transition(
            |_| {},
            -1,
            Classification::NoFinding(NoFindingReason::TransitionLowersCost),
        );
    }

    #[test]
    fn object_size_boundary_is_the_minimum_billable_size() {
        assert_transition(
            |ev| ev.object_billing.small_object_bytes = Some(1_000 * 131_072),
            1,
            Classification::NoFinding(NoFindingReason::NoSmallObjectPenaltyAtThreshold),
        );
        assert_transition(
            |ev| ev.object_billing.small_object_bytes = Some(1_000 * 131_072 - 1),
            1,
            Classification::WasteWithoutSavings { delta_cents: 1 },
        );
    }

    #[test]
    fn missing_transition_evidence_is_not_assessed() {
        assert_transition(
            |ev| ev.object_billing.minimum_billable_size_bytes = None,
            1,
            Classification::NotAssessed(NotAssessedReason::MissingMinimumBillableSize),
        );
        assert_transition(
            |ev| ev.object_billing.small_object_count = None,
            1,
            Classification::NotAssessed(NotAssessedReason::MissingObjectSizeEvidence),
        );
        assert_transition(
            |ev| ev.object_billing.small_object_bytes = None,
            1,
            Classification::NotAssessed(NotAssessedReason::MissingObjectSizeEvidence),
        );
        assert_transition(
            |ev| ev.oldest_small_object_age_days = None,
            1,
            Classification::NotAssessed(NotAssessedReason::MissingSmallObjectAge),
        );
        assert_transition(
            |ev| ev.object_billing.small_object_count = Some(i128::MAX),
            1,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        );
    }

    #[test]
    fn lookback_boundaries_are_inclusive() {
        assert_transition(
            |ev| ev.oldest_small_object_age_days = Some(29),
            1,
            Classification::NoFinding(NoFindingReason::InsideLookback),
        );
        assert_replication(|_| {}, Classification::Priced { monthly_cents: 115 });
        assert_replication(
            |ev| ev.days_unused = Some(89),
            Classification::NoFinding(NoFindingReason::InsideLookback),
        );
    }

    #[test]
    fn one_consumer_or_one_read_keeps_the_destination() {
        assert_replication(
            |ev| ev.object_billing.consumer_count = Some(1),
            Classification::NoFinding(NoFindingReason::ConsumerExists),
        );
        assert_replication(
            |ev| ev.object_billing.reads_90d = Some(1),
            Classification::NoFinding(NoFindingReason::ConsumerExists),
        );
    }

    #[test]
    fn missing_replication_evidence_is_not_assessed() {
        assert_replication(
            |ev| ev.replication_scope = None,
            Classification::NotAssessed(NotAssessedReason::MissingReplicationScope),
        );
        assert_replication(
            |ev| ev.object_billing.access_log_coverage = AccessLogCoverage::Incomplete,
            Classification::NotAssessed(NotAssessedReason::IncompleteAccessLogCoverage),
        );
        assert_replication(
            |ev| ev.object_billing.access_log_coverage = AccessLogCoverage::Missing,
            Classification::NotAssessed(NotAssessedReason::MissingAccessLogCoverage),
        );
        assert_replication(
            |ev| ev.object_billing.consumer_count = None,
            Classification::NotAssessed(NotAssessedReason::MissingReadEvidence),
        );
        assert_replication(
            |ev| ev.object_billing.reads_90d = None,
            Classification::NotAssessed(NotAssessedReason::MissingReadEvidence),
        );
        assert_replication(
            |ev| ev.days_unused = None,
            Classification::NotAssessed(NotAssessedReason::MissingUnusedDays),
        );
        assert_replication(
            |ev| ev.destination_gib = None,
            Classification::NotAssessed(NotAssessedReason::MissingDestinationGib),
        );
    }

    #[test]
    fn excluded_buckets_are_not_eligible() {
        for scope in [
            ReplicationScope::OtherDependencies,
            ReplicationScope::RequiredForRecovery,
        ] {
            assert_replication(
                |ev| ev.replication_scope = Some(scope),
                Classification::NotEligible,
            );
        }
        assert_replication(
            |ev| ev.replication = ReplicationConfig::NotConfigured,
            Classification::NotEligible,
        );
        assert_replication(|ev| ev.retention_active = true, Classification::NotEligible);
        assert_replication(
            |ev| ev.cleanup_protected = true,
            Classification::NotEligible,
        );
        assert_transition(
            |ev| ev.retention_active = true,
            1,
            Classification::NotEligible,
        );
        assert_transition(
            |ev| ev.cleanup_protected = true,
            1,
            Classification::NotEligible,
        );
        assert_transition(
            |ev| ev.transition_rule = TransitionRule::NotObserved,
            1,
            Classification::NotEligible,
        );
    }

    #[test]
    fn negative_quantities_are_invalid_for_either_check() {
        let invalid = Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        assert_transition(
            |ev| ev.object_billing.small_object_count = Some(-1),
            1,
            invalid,
        );
        assert_transition(|ev| ev.oldest_small_object_age_days = Some(-1), 1, invalid);
        assert_replication(|ev| ev.destination_gib = Some(-1), invalid);
        assert_replication(|ev| ev.object_billing.reads_90d = Some(-1), invalid);
    }

    #[test]
    fn savings_are_exact_and_positive_or_absent() {
        assert_eq!(savings_micros(1), Some(10_000));
        assert_eq!(savings_micros(0), None);
        assert_eq!(savings_micros(-1), None);
        assert_eq!(
            savings_micros(1_844_674_407_370_955),
            Some(18_446_744_073_709_550_000)
        );
        assert_eq!(savings_micros(1_844_674_407_370_956), None);
        assert_eq!(savings_micros(i128::MAX), None);
    }

    #[test]
    fn guidance_needs_a_positive_monthly_cost() {
        let check = CheckId::SmallObjectTransitionOverhead;
        assert_eq!(
            cleanup_guidance(
                Classification::WasteWithoutSavings { delta_cents: 1 },
                check
            ),
            Some(Remediation::RemoveSmallObjectTransitionRule)
        );
        assert_eq!(
            cleanup_guidance(
                Classification::WasteWithoutSavings { delta_cents: 0 },
                check
            ),
            None
        );
        assert_eq!(cleanup_guidance(Classification::NotEligible, check), None);
    }
}
