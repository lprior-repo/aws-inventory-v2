//! ws302 — S3 versioning waste checks: stale noncurrent versions and expired
//! delete markers.
//!
//! Pure, deterministic, table-driven; no I/O. Evidence sources are
//! `s3:GetBucketVersioning` + `s3:ListObjectVersions` (+
//! `s3:GetLifecycleConfiguration` for the marker
//! window): bucket versioning state, protection flags, noncurrent-version
//! bytes in whole GiB, ages in UTC days and the lifecycle
//! expire-delete-markers window. Candidate quantity units are whole GiB-months
//! and whole thousands of delete markers-months; partial marker thousands are
//! excluded. This leaf has no catalog resolver that binds an S3 quote to
//! source, offer, currency, region, unit and effective date, so even complete
//! positive evidence remains [`Classification::NotAssessed`] for pricing.
//! Missing required evidence also yields [`Classification::NotAssessed`],
//! never a zero or savings claim. A hygiene flag alone is never billable.
//!
//! Each check ID is isolated: the stale check only matches enabled-versioning
//! buckets with noncurrent versions past the lookback, the marker check only
//! matches enabled-versioning buckets with delete markers older than a proven
//! expire window, and only each check's own evidence component is evaluated.
//! No priced component is emitted while catalog authority is unavailable.
//!
//! Under `inventory_verus` every type and function is verified in place
//! (`verus_verify` / `verus_spec`), with the pure spec functions kept in one
//! `verus!` block inside this same file. Ordinary Rust uses the matching
//! native definitions in `ws302/native.rs`; the witnesses in
//! `specs/verus/proofAiws302.rs` assert against the verified core.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
mod native;
#[cfg(not(inventory_verus))]
pub use native::*;

// =====================================================================
// Pure specification functions — one `verus!` block for `inventory_verus`.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StaleNoncurrentVersions,
    ExpiredDeleteMarkers,
}

impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::StaleNoncurrentVersions => "ws302.stale_noncurrent_versions",
            CheckId::ExpiredDeleteMarkers => "ws302.expired_delete_markers",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersioningState {
    Enabled,
    Suspended,
    Unversioned,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketProtection {
    Unprotected,
    ObjectLockEnabled,
    LegalHoldActive,
}

/// Proven per-bucket evidence; absent means unknown, never zero.
/// `noncurrent_gib` is whole GiB of storage individually evidenced to have
/// remained noncurrent through the policy lookback; the oldest age alone does
/// not qualify unrelated bytes. `delete_marker_count` counts only markers
/// individually evidenced older than both the lifecycle window and minimum
/// lookback; the oldest marker age alone does not qualify unrelated markers.
/// `marker_expire_days` is the proven lifecycle expire-delete-markers window.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub versioning: VersioningState,
    pub protection: BucketProtection,
    /// Whole GiB of noncurrent storage individually evidenced to have
    /// remained noncurrent for at least the stale policy lookback; a bucket's
    /// unrelated or younger noncurrent bytes must not be included.
    pub noncurrent_gib: Option<i128>,
    /// Oldest age among the qualifying noncurrent storage represented above.
    pub oldest_noncurrent_age_days: Option<i128>,
    /// Number of delete markers individually evidenced older than both the
    /// configured expiration window and the marker policy minimum lookback.
    pub delete_marker_count: Option<i128>,
    /// Oldest age among the qualifying expired markers represented above.
    pub oldest_marker_age_days: Option<i128>,
    /// The proven bucket lifecycle expiration window for delete markers.
    pub marker_expire_days: Option<i128>,
}

/// Explicitly absent pricing dependency. It contains no rate, currency, or
/// offer fields, so no input can turn hygiene observations into monetary output.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3Rates;

impl S3Rates {
    pub const fn unresolved() -> Self {
        Self
    }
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
    pub priced_quantity_units: &'static str,
    pub pricing_unit_authority: &'static str,
    pub pricing_authority: &'static str,
    pub pricing_source: &'static str,
    pub pricing_effective_date: &'static str,
    pub pricing_scope: &'static str,
    pub pricing_currency: &'static str,
    pub minimum_billable_quantity: i128,
    pub lookback_days: i128,
    pub threshold: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    MissingNoncurrentGib,
    MissingNoncurrentAge,
    MissingMarkerCount,
    MissingMarkerAge,
    MissingMarkerWindow,
    MissingStaleRate,
    MissingMarkerRate,
}

/// The outcome for one (check, bucket) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Versioning is disabled, a required lookback is not met, or there is no
    /// positive quantity in the check's complete published price unit.
    NotEligible,
}

/// The cleanup guidance a supported classification could name. Currently none
/// is emitted while this leaf has no authoritative catalog pricing path.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ExpireNoncurrentVersions,
    RemoveExpiredMarkers,
}

/// Why a boundary result has no priced component.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    NotAssessed(NotAssessedReason),
    NotEligible,
}

/// The public, ID-bound result consumed by assessment callers.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssessmentOutcome {
    Unpriced(UnpricedReason),
}

/// One deployed bucket's evidence and outcome for exactly one stable check ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub check: CheckId,
    pub id: &'static str,
    pub evidence: BucketEvidence,
    pub outcome: AssessmentOutcome,
    pub remediation: Option<Remediation>,
}

/// The table-driven policy: every check ID's full specification in one place.
#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICY_TABLE: [CheckPolicy; 2] = [
    CheckPolicy {
        id: "ws302.stale_noncurrent_versions",
        check: CheckId::StaleNoncurrentVersions,
        eligible_kind: "s3.bucket.versioning_enabled",
        aws_source: "s3:GetBucketVersioning+s3:ListObjectVersions",
        evidenced_signal: "at least one whole GiB of noncurrent storage individually evidenced past the lookback",
        priced_quantity_units: "GiB-month",
        pricing_unit_authority: "unresolved: catalog unit not established",
        pricing_authority: "unresolved: no integrated S3 catalog resolver",
        pricing_source: "unresolved: no exact S3 offer resolved",
        pricing_effective_date: "unresolved",
        pricing_scope: "unresolved: region, offer and tier not bound",
        pricing_currency: "unresolved",
        minimum_billable_quantity: 1,
        lookback_days: 90,
        threshold: "unresolved: price threshold requires an authoritative catalog quote",
        exclusions: "object-lock/legal-hold buckets block cleanup guidance",
        remediation: "lifecycle transition or expire noncurrent versions past the lookback; currently withheld without an authoritative catalog quote",
    },
    CheckPolicy {
        id: "ws302.expired_delete_markers",
        check: CheckId::ExpiredDeleteMarkers,
        eligible_kind: "s3.bucket.versioning_enabled",
        aws_source: "s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration",
        evidenced_signal: "at least 1,000 delete markers individually evidenced older than both the proven lifecycle window and 30-day minimum",
        priced_quantity_units: "1,000 delete markers-month",
        pricing_unit_authority: "unresolved: catalog unit not established",
        pricing_authority: "unresolved: no integrated S3 catalog resolver",
        pricing_source: "unresolved: no exact S3 offer resolved",
        pricing_effective_date: "unresolved",
        pricing_scope: "unresolved: region, offer and tier not bound",
        pricing_currency: "unresolved",
        minimum_billable_quantity: 1000,
        lookback_days: 30,
        threshold: "unresolved: price threshold requires an authoritative catalog quote",
        exclusions: "buckets without a proven expire-delete-markers window are not assessed",
        remediation: "remove delete markers older than the lifecycle window; currently withheld without an authoritative catalog quote",
    },
];

/// The policy row for a check ID; the single source of thresholds and lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(row => ensures
    row@ == if check is StaleNoncurrentVersions {
        POLICY_TABLE@[0int]
    } else {
        POLICY_TABLE@[1int]
    },
))]
pub const fn policy_for(check: CheckId) -> &'static CheckPolicy {
    match check {
        CheckId::StaleNoncurrentVersions => &POLICY_TABLE[0],
        CheckId::ExpiredDeleteMarkers => &POLICY_TABLE[1],
    }
}

pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

pub open spec fn quantities_valid(ev: BucketEvidence) -> bool {
    opt_nonneg(ev.noncurrent_gib)
        && opt_nonneg(ev.oldest_noncurrent_age_days)
        && opt_nonneg(ev.delete_marker_count)
        && opt_nonneg(ev.oldest_marker_age_days)
        && opt_nonneg(ev.marker_expire_days)
}

pub open spec fn stale_quantities_valid(ev: BucketEvidence) -> bool {
    opt_nonneg(ev.noncurrent_gib) && opt_nonneg(ev.oldest_noncurrent_age_days)
}

pub open spec fn marker_quantities_valid(ev: BucketEvidence) -> bool {
    opt_nonneg(ev.delete_marker_count)
        && opt_nonneg(ev.oldest_marker_age_days)
        && opt_nonneg(ev.marker_expire_days)
}


pub open spec fn classify_spec(
    check: CheckId,
    ev: BucketEvidence,
    _rates: S3Rates,
    policy: CheckPolicy,
) -> Classification {
    if policy != *policy_for(check) {
        return Classification::NotEligible;
    }
    if ev.versioning != VersioningState::Enabled {
        return Classification::NotEligible;
    }
    match check {
        CheckId::StaleNoncurrentVersions => match ev.oldest_noncurrent_age_days {
            None => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
            Some(_age) if !stale_quantities_valid(ev) =>
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            Some(age) => match ev.noncurrent_gib {
                None => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentGib),
                Some(gib) if age < policy.lookback_days || gib < policy.minimum_billable_quantity =>
                    Classification::NotEligible,
                Some(_) => Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
            },
        },
        CheckId::ExpiredDeleteMarkers => match ev.oldest_marker_age_days {
            None => Classification::NotAssessed(NotAssessedReason::MissingMarkerAge),
            Some(age) => match ev.marker_expire_days {
                None => Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow),
                Some(_window) if !marker_quantities_valid(ev) =>
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                Some(window) => match ev.delete_marker_count {
                    None => Classification::NotAssessed(NotAssessedReason::MissingMarkerCount),
                    Some(count)
                        if age < window
                            || age < policy.lookback_days
                            || count < policy.minimum_billable_quantity =>
                    {
                        Classification::NotEligible
                    }
                    Some(_) => Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
                },
            },
        },
    }
}

/// Cleanup guidance is withheld for all checks until an authoritative rate
/// path supports a priced finding.
pub open spec fn guidance(
    _classification: Classification,
    _ev: BucketEvidence,
    _check: CheckId,
) -> Option<Remediation> {
    None
}

pub open spec fn assess_spec(
    check: CheckId,
    ev: BucketEvidence,
    rates: S3Rates,
) -> Assessment {
    let classification = classify_spec(check, ev, rates, *policy_for(check));
    let outcome = match classification {
        Classification::NotAssessed(reason) =>
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(reason)),
        Classification::NotEligible => AssessmentOutcome::Unpriced(UnpricedReason::NotEligible),
    };
    Assessment {
        check,
        id: check.as_str(),
        evidence: ev,
        outcome,
        remediation: guidance(classification, ev, check),
    }
}


} // verus!

/// Catalog-linked S3 offer resolution is not implemented in this leaf.
/// Consequently public assessment accepts only [`S3Rates::unresolved`], which
/// forces fully evidenced positive candidates to `NotAssessed` rather than
/// presenting caller-supplied prices as authoritative. Currency, amount basis,
/// source, scope and effective date remain unresolved; no USD assumption is
/// emitted.
/// Classify one bucket against one check using the policy table row for that
/// check. Verified in place against [`classify`].
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, rates, *policy_for(check)),
))]
pub fn classify(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Classification {
    classify_with_policy(check, ev, rates, *policy_for(check))
}

/// Apply the table's policy row selected for this check ID. Pricing and
/// classifications are strictly bound to that ID's fixed policy.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, rates, *policy_for(check)),
))]
pub fn classify_with_policy(
    check: CheckId,
    ev: BucketEvidence,
    rates: S3Rates,
    policy: CheckPolicy,
) -> Classification {
    if policy != *policy_for(check) {
        return Classification::NotEligible;
    }
    if ev.versioning != VersioningState::Enabled {
        return Classification::NotEligible;
    }
    match check {
        CheckId::StaleNoncurrentVersions => classify_stale(ev, rates, policy),
        CheckId::ExpiredDeleteMarkers => classify_markers(ev, rates, policy),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == stale_quantities_valid(ev),
))]
fn stale_quantities_valid_exec(ev: BucketEvidence) -> bool {
    opt_nonneg_exec(ev.noncurrent_gib) && opt_nonneg_exec(ev.oldest_noncurrent_age_days)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == marker_quantities_valid(ev),
))]
fn marker_quantities_valid_exec(ev: BucketEvidence) -> bool {
    opt_nonneg_exec(ev.delete_marker_count)
        && opt_nonneg_exec(ev.oldest_marker_age_days)
        && opt_nonneg_exec(ev.marker_expire_days)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(CheckId::StaleNoncurrentVersions, ev, S3Rates::unresolved(), policy),
))]
fn classify_stale(ev: BucketEvidence, _rates: S3Rates, policy: CheckPolicy) -> Classification {
    let age = match ev.oldest_noncurrent_age_days {
        Some(age) => age,
        None => return Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
    };
    if !stale_quantities_valid_exec(ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let gib = match ev.noncurrent_gib {
        Some(gib) => gib,
        None => return Classification::NotAssessed(NotAssessedReason::MissingNoncurrentGib),
    };
    if age < policy.lookback_days || gib < policy.minimum_billable_quantity {
        return Classification::NotEligible;
    }
    Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(CheckId::ExpiredDeleteMarkers, ev, S3Rates::unresolved(), policy),
))]
fn classify_markers(ev: BucketEvidence, _rates: S3Rates, policy: CheckPolicy) -> Classification {
    let age = match ev.oldest_marker_age_days {
        Some(age) => age,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerAge),
    };
    let window = match ev.marker_expire_days {
        Some(window) => window,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow),
    };
    if !marker_quantities_valid_exec(ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let count = match ev.delete_marker_count {
        Some(count) => count,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerCount),
    };
    if age < window || age < policy.lookback_days || count < policy.minimum_billable_quantity {
        return Classification::NotEligible;
    }
    Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
}

/// Executable mirror of [`quantities_valid`], one source, verified equal.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid(ev),
))]
fn quantities_valid_exec(ev: BucketEvidence) -> bool {
    opt_nonneg_exec(ev.noncurrent_gib)
        && opt_nonneg_exec(ev.oldest_noncurrent_age_days)
        && opt_nonneg_exec(ev.delete_marker_count)
        && opt_nonneg_exec(ev.oldest_marker_age_days)
        && opt_nonneg_exec(ev.marker_expire_days)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == opt_nonneg(value),
))]
fn opt_nonneg_exec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}


/// Cleanup guidance is currently withheld for every classification because
/// this leaf has no authoritative rate path. Verified in place against
/// [`guidance`].
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == guidance(classification, ev, check),
))]
pub fn cleanup_guidance(
    classification: Classification,
    ev: BucketEvidence,
    check: CheckId,
) -> Option<Remediation> {
    match classification {
        Classification::NotAssessed(_) | Classification::NotEligible => None,
    }
}

/// Assess one bucket through the public ID-bound boundary. Pricing is derived
/// only by `classify`; every other result is explicitly unpriced.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == assess_spec(check, ev, rates),
))]
pub fn assess(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Assessment {
    let classification = classify(check, ev, rates);
    let outcome = match classification {
        Classification::NotAssessed(reason) => {
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(reason))
        }
        Classification::NotEligible => {
            AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
        }
    };
    Assessment {
        check,
        id: check.as_str(),
        evidence: ev,
        outcome,
        remediation: cleanup_guidance(classification, ev, check),
    }
}

#[cfg(test)]
mod tests;

