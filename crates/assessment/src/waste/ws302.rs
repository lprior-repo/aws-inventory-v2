//! ws302 — S3 versioning waste checks: stale noncurrent versions and expired
//! delete markers. Pure, deterministic, table-driven; no I/O. Each check ID is
//! isolated: a bucket only matches the check whose signal it satisfies. Pricing
//! joins only on proven quantities with resolved rates; missing evidence yields
//! [`Classification::NotAssessed`], never a zero, negative, or savings claim.
//! A hygiene flag alone never produces a billing claim — the priced component
//! is the computed monthly cost of the stale bytes / expired markers.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions (mirrored by the cargo definitions below).
// =====================================================================
#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StaleNoncurrentVersions,
    ExpiredDeleteMarkers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersioningState {
    Enabled,
    Suspended,
    Unversioned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketProtection {
    Unprotected,
    ObjectLockEnabled,
    LegalHoldActive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub versioning: VersioningState,
    pub protection: BucketProtection,
    pub noncurrent_gib: Option<i128>,
    pub oldest_noncurrent_age_days: Option<i128>,
    pub delete_marker_count: Option<i128>,
    pub oldest_marker_age_days: Option<i128>,
    pub marker_expire_days: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3Rates {
    pub noncurrent_per_gib_month: Option<i128>,
    pub marker_per_1000_month: Option<i128>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckPolicy {
    pub id: &'static str,
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub signal_units: &'static str,
    pub lookback_days: i128,
    pub threshold_cents: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingNoncurrentGib,
    MissingNoncurrentAge,
    MissingMarkerCount,
    MissingMarkerAge,
    MissingMarkerWindow,
    MissingStaleRate,
    MissingMarkerRate,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_cents: int },
    BelowThreshold { delta_cents: int },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Remediation {
    ExpireNoncurrentVersions,
    RemoveExpiredMarkers,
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

/// The single threshold decision: strictly positive at or above threshold flags.
pub open spec fn threshold_classification(amount: int, threshold: int) -> Classification {
    if amount > 0 && amount >= threshold {
        Classification::Priced { monthly_cents: amount }
    } else {
        Classification::BelowThreshold { delta_cents: amount }
    }
}

/// Stale noncurrent monthly cost = noncurrent GiB * per-GiB-month rate.
pub open spec fn stale_cents(ev: BucketEvidence, rate: i128) -> int {
    match ev.noncurrent_gib {
        Some(gib) => gib * rate,
        None => 0,
    }
}

/// Expired marker monthly cost = whole thousands * per-1000 rate; remainder unpriced.
pub open spec fn marker_cents(ev: BucketEvidence, rate: i128) -> int {
    match ev.delete_marker_count {
        Some(count) => (count / 1000) * rate,
        None => 0,
    }
}

/// Mirrors cargo `classify_with_policy` ordering exactly.
pub open spec fn classify(
    check: CheckId,
    ev: BucketEvidence,
    rates: S3Rates,
    policy: CheckPolicy,
) -> Classification {
    if ev.versioning != VersioningState::Enabled {
        return Classification::NotEligible;
    }
    match check {
        CheckId::StaleNoncurrentVersions => {
            match ev.oldest_noncurrent_age_days {
                None => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
                Some(age) => {
                    if !quantities_valid(ev) {
                        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
                    }
                    if age < policy.lookback_days {
                        return Classification::BelowThreshold { delta_cents: 0 };
                    }
                    match ev.noncurrent_gib {
                        None => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentGib),
                        Some(_) => match rates.noncurrent_per_gib_month {
                            None => Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
                            Some(rate) => {
                                if rate < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                } else {
                                    threshold_classification(stale_cents(ev, rate), policy.threshold_cents@)
                                }
                            }
                        },
                    }
                }
            }
        }
        CheckId::ExpiredDeleteMarkers => {
            match ev.oldest_marker_age_days {
                None => Classification::NotAssessed(NotAssessedReason::MissingMarkerAge),
                Some(age) => match ev.marker_expire_days {
                    None => Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow),
                    Some(window) => {
                        if !quantities_valid(ev) {
                            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
                        }
                        if age < window {
                            return Classification::BelowThreshold { delta_cents: 0 };
                        }
                        match ev.delete_marker_count {
                            None => Classification::NotAssessed(NotAssessedReason::MissingMarkerCount),
                            Some(_) => match rates.marker_per_1000_month {
                                None => Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
                                Some(rate) => {
                                if rate < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                } else {
                                    threshold_classification(marker_cents(ev, rate), policy.threshold_cents@)
                                }
                                }
                            },
                        }
                    }
                },
            }
        }
    }
}

/// Cleanup guidance blocked for stale noncurrent versions on protected buckets;
/// markers guidance-eligible once priced; never for non-priced.
pub open spec fn guidance(
    classification: Classification,
    ev: BucketEvidence,
    check: CheckId,
) -> Option<Remediation> {
    match classification {
        Classification::Priced { .. } => match check {
            CheckId::StaleNoncurrentVersions => match ev.protection {
                BucketProtection::Unprotected => Some(Remediation::ExpireNoncurrentVersions),
                _ => None,
            },
            CheckId::ExpiredDeleteMarkers => Some(Remediation::RemoveExpiredMarkers),
        },
        _ => None,
    }
}

/// Either-side invariant: Priced iff amount >= threshold and savings == amount.
pub open spec fn either_side(amount: int, threshold: int) -> bool {
    match threshold_classification(amount, threshold) {
        Classification::Priced { monthly_cents } => {
            monthly_cents == amount && amount > 0 && amount >= threshold
        }
        Classification::BelowThreshold { delta_cents: d } => {
            d == amount && (amount <= 0 || amount < threshold)
        }
        _ => false,
    }
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per S3 versioning waste signal.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StaleNoncurrentVersions,
    ExpiredDeleteMarkers,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::StaleNoncurrentVersions => "ws302.stale_noncurrent_versions",
            CheckId::ExpiredDeleteMarkers => "ws302.expired_delete_markers",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersioningState {
    Enabled,
    Suspended,
    Unversioned,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketProtection {
    Unprotected,
    ObjectLockEnabled,
    LegalHoldActive,
}

/// Proven per-bucket evidence; absent means unknown, never zero. `noncurrent_gib`
/// is whole GiB; `marker_expire_days` is the lifecycle expire-delete-markers window.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub versioning: VersioningState,
    pub protection: BucketProtection,
    pub noncurrent_gib: Option<i128>,
    pub oldest_noncurrent_age_days: Option<i128>,
    pub delete_marker_count: Option<i128>,
    pub oldest_marker_age_days: Option<i128>,
    pub marker_expire_days: Option<i128>,
}

/// Resolved monthly rates proven from the price list; `None` means unresolved,
/// that bucket is not-assessed, never priced at a guess.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3Rates {
    /// Cents per noncurrent GiB per month.
    pub noncurrent_per_gib_month: Option<i128>,
    /// Cents per 1000 delete markers per month; only whole thousands priced.
    pub marker_per_1000_month: Option<i128>,
}

/// One row of the policy table: the full specification of a check ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckPolicy {
    pub id: &'static str,
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub signal_units: &'static str,
    pub lookback_days: i128,
    pub threshold_cents: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

/// The table-driven policy: every check ID's full specification in one place.
#[cfg(not(inventory_verus))]
pub const POLICY_TABLE: [CheckPolicy; 2] = [
    CheckPolicy {
        id: "ws302.stale_noncurrent_versions",
        check: CheckId::StaleNoncurrentVersions,
        eligible_kind: "s3.bucket.versioning_enabled",
        aws_source: "s3:ListObjectVersions",
        signal_units: "days",
        lookback_days: 90,
        threshold_cents: 400,
        exclusions: "object-lock/legal-hold buckets block cleanup guidance",
        remediation: "lifecycle transition or expire noncurrent versions past the lookback",
    },
    CheckPolicy {
        id: "ws302.expired_delete_markers",
        check: CheckId::ExpiredDeleteMarkers,
        eligible_kind: "s3.bucket.versioning_enabled",
        aws_source: "s3:ListObjectVersions+s3:GetLifecycleConfiguration",
        signal_units: "days",
        lookback_days: 30,
        threshold_cents: 50,
        exclusions: "buckets without a proven expire-delete-markers window are not assessed",
        remediation: "remove delete markers older than the lifecycle window",
    },
];

/// The policy row for a check ID; the single source of thresholds and lookback.
#[cfg(not(inventory_verus))]
pub const fn policy_for(check: CheckId) -> &'static CheckPolicy {
    match check {
        CheckId::StaleNoncurrentVersions => &POLICY_TABLE[0],
        CheckId::ExpiredDeleteMarkers => &POLICY_TABLE[1],
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingNoncurrentGib,
    MissingNoncurrentAge,
    MissingMarkerCount,
    MissingMarkerAge,
    MissingMarkerWindow,
    MissingStaleRate,
    MissingMarkerRate,
    ArithmeticOverflow,
}

/// The outcome for one (check, bucket) pair.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly cents attributable to this check's signal.
    Priced { monthly_cents: i128 },
    /// Signal computed but below the flag threshold (or not stale/expired).
    BelowThreshold { delta_cents: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Bucket versioning state does not match the check's eligible kind.
    NotEligible,
}

/// The cleanup guidance a priced, unblocked classification names.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ExpireNoncurrentVersions,
    RemoveExpiredMarkers,
}

/// Every proven quantity must be non-negative; absent means unknown, not zero.
#[cfg(not(inventory_verus))]
fn validate_quantities(ev: BucketEvidence) -> Result<(), NotAssessedReason> {
    if ev.noncurrent_gib.is_some_and(|gib| gib < 0)
        || ev.oldest_noncurrent_age_days.is_some_and(|age| age < 0)
        || ev.delete_marker_count.is_some_and(|count| count < 0)
        || ev.oldest_marker_age_days.is_some_and(|age| age < 0)
        || ev.marker_expire_days.is_some_and(|window| window < 0)
    {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}

/// Stale noncurrent monthly cents = noncurrent GiB * per-GiB-month rate.
#[cfg(not(inventory_verus))]
pub fn stale_noncurrent_cents(
    ev: BucketEvidence,
    rate_per_gib_month: i128,
) -> Result<i128, NotAssessedReason> {
    validate_quantities(ev)?;
    if rate_per_gib_month < 0 {
        return Err(NotAssessedReason::InvalidRate);
    }
    let gib = ev
        .noncurrent_gib
        .ok_or(NotAssessedReason::MissingNoncurrentGib)?;
    gib.checked_mul(rate_per_gib_month)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// Expired marker monthly cents = whole thousands * per-1000 rate; remainder unpriced.
#[cfg(not(inventory_verus))]
pub fn expired_marker_cents(
    ev: BucketEvidence,
    rate_per_1000_month: i128,
) -> Result<i128, NotAssessedReason> {
    validate_quantities(ev)?;
    if rate_per_1000_month < 0 {
        return Err(NotAssessedReason::InvalidRate);
    }
    let count = ev
        .delete_marker_count
        .ok_or(NotAssessedReason::MissingMarkerCount)?;
    (count / 1000)
        .checked_mul(rate_per_1000_month)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// The single threshold decision: strictly positive at or above threshold flags.
#[cfg(not(inventory_verus))]
pub fn threshold_classification(amount: i128, threshold: i128) -> Classification {
    if amount > 0 && amount >= threshold {
        Classification::Priced {
            monthly_cents: amount,
        }
    } else {
        Classification::BelowThreshold {
            delta_cents: amount,
        }
    }
}

/// Classify one bucket against one check using the policy table row for that check.
#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Classification {
    classify_with_policy(check, ev, rates, *policy_for(check))
}

/// Same as [`classify`] with an explicit policy row for threshold overrides.
#[cfg(not(inventory_verus))]
#[allow(clippy::collapsible_if)]
pub fn classify_with_policy(
    check: CheckId,
    ev: BucketEvidence,
    rates: S3Rates,
    policy: CheckPolicy,
) -> Classification {
    if ev.versioning != VersioningState::Enabled {
        return Classification::NotEligible;
    }
    match check {
        CheckId::StaleNoncurrentVersions => classify_stale(ev, rates, policy),
        CheckId::ExpiredDeleteMarkers => classify_markers(ev, rates, policy),
    }
}

#[cfg(not(inventory_verus))]
fn classify_stale(ev: BucketEvidence, rates: S3Rates, policy: CheckPolicy) -> Classification {
    let age = match ev.oldest_noncurrent_age_days {
        Some(age) => age,
        None => return Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
    };
    if let Err(reason) = validate_quantities(ev) {
        return Classification::NotAssessed(reason);
    }
    if age < policy.lookback_days {
        return Classification::BelowThreshold { delta_cents: 0 };
    }
    if ev.noncurrent_gib.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingNoncurrentGib);
    }
    let rate = match rates.noncurrent_per_gib_month {
        Some(rate) => rate,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
    };
    match stale_noncurrent_cents(ev, rate) {
        Ok(amount) => threshold_classification(amount, policy.threshold_cents),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg(not(inventory_verus))]
fn classify_markers(ev: BucketEvidence, rates: S3Rates, policy: CheckPolicy) -> Classification {
    let age = match ev.oldest_marker_age_days {
        Some(age) => age,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerAge),
    };
    let window = match ev.marker_expire_days {
        Some(window) => window,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow),
    };
    if let Err(reason) = validate_quantities(ev) {
        return Classification::NotAssessed(reason);
    }
    if age < window {
        return Classification::BelowThreshold { delta_cents: 0 };
    }
    if ev.delete_marker_count.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingMarkerCount);
    }
    let rate = match rates.marker_per_1000_month {
        Some(rate) => rate,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
    };
    match expired_marker_cents(ev, rate) {
        Ok(amount) => threshold_classification(amount, policy.threshold_cents),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

/// Cleanup guidance for a classification; blocked on protected buckets for the
/// stale check, always named for priced marker cleanup, never for non-priced.
#[cfg(not(inventory_verus))]
pub fn cleanup_guidance(
    classification: Classification,
    ev: BucketEvidence,
    check: CheckId,
) -> Option<Remediation> {
    match classification {
        Classification::Priced { .. } => match check {
            CheckId::StaleNoncurrentVersions => match ev.protection {
                BucketProtection::Unprotected => Some(Remediation::ExpireNoncurrentVersions),
                BucketProtection::ObjectLockEnabled | BucketProtection::LegalHoldActive => None,
            },
            CheckId::ExpiredDeleteMarkers => Some(Remediation::RemoveExpiredMarkers),
        },
        Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(gib: Option<i128>, age: Option<i128>) -> BucketEvidence {
        BucketEvidence {
            versioning: VersioningState::Enabled,
            protection: BucketProtection::Unprotected,
            noncurrent_gib: gib,
            oldest_noncurrent_age_days: age,
            delete_marker_count: None,
            oldest_marker_age_days: None,
            marker_expire_days: None,
        }
    }

    fn marker_ev(count: Option<i128>, age: Option<i128>, window: Option<i128>) -> BucketEvidence {
        BucketEvidence {
            versioning: VersioningState::Enabled,
            protection: BucketProtection::Unprotected,
            noncurrent_gib: None,
            oldest_noncurrent_age_days: None,
            delete_marker_count: count,
            oldest_marker_age_days: age,
            marker_expire_days: window,
        }
    }

    fn rates() -> S3Rates {
        S3Rates {
            noncurrent_per_gib_month: Some(5),
            marker_per_1000_month: Some(30),
        }
    }

    #[test]
    fn stale_priced_at_default_threshold() {
        // 100 GiB @5 = 500 >= 400 => Priced(500), stale ID only.
        let e = ev(Some(100), Some(95));
        let c = classify(CheckId::StaleNoncurrentVersions, e, rates());
        assert_eq!(c, Classification::Priced { monthly_cents: 500 });
        assert_eq!(
            cleanup_guidance(c, e, CheckId::StaleNoncurrentVersions),
            Some(Remediation::ExpireNoncurrentVersions)
        );
    }

    #[test]
    fn marker_whole_thousands_only() {
        // 2500 markers => 2 whole thousands * 30 = 60 >= 50 => Priced(60).
        let e = marker_ev(Some(2500), Some(40), Some(30));
        let c = classify(CheckId::ExpiredDeleteMarkers, e, rates());
        assert_eq!(c, Classification::Priced { monthly_cents: 60 });
        assert_eq!(
            cleanup_guidance(c, e, CheckId::ExpiredDeleteMarkers),
            Some(Remediation::RemoveExpiredMarkers)
        );
        // 999 markers => 0 whole thousands => BelowThreshold{0}, not priced at a guess.
        let c2 = classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(999), Some(40), Some(30)),
            rates(),
        );
        assert_eq!(c2, Classification::BelowThreshold { delta_cents: 0 });
    }

    #[test]
    fn threshold_exact_equality_flags_one_below_does_not() {
        // 80 GiB @5 = 400 == threshold => Priced; 79 GiB => 395 < 400.
        assert_eq!(
            classify(
                CheckId::StaleNoncurrentVersions,
                ev(Some(80), Some(95)),
                rates()
            ),
            Classification::Priced { monthly_cents: 400 }
        );
        assert_eq!(
            classify(
                CheckId::StaleNoncurrentVersions,
                ev(Some(79), Some(95)),
                rates()
            ),
            Classification::BelowThreshold { delta_cents: 395 }
        );
        assert_eq!(
            classify(
                CheckId::StaleNoncurrentVersions,
                ev(Some(81), Some(95)),
                rates()
            ),
            Classification::Priced { monthly_cents: 405 }
        );
    }

    #[test]
    fn marker_threshold_exact_equality_flags() {
        // 2000 markers * 25/1000 = 50 == threshold 50.
        let r = S3Rates {
            marker_per_1000_month: Some(25),
            ..rates()
        };
        let c = classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(2000), Some(31), Some(30)),
            r,
        );
        assert_eq!(c, Classification::Priced { monthly_cents: 50 });
    }

    // ---- signal boundary: lookback exactness ----

    #[test]
    fn lookback_boundary_exact_either_side() {
        // age 90 == lookback 90 => fires => Priced(500); age 89 => BelowThreshold{0}.
        let at = classify(
            CheckId::StaleNoncurrentVersions,
            ev(Some(100), Some(90)),
            rates(),
        );
        let below = classify(
            CheckId::StaleNoncurrentVersions,
            ev(Some(100), Some(89)),
            rates(),
        );
        assert_eq!(at, Classification::Priced { monthly_cents: 500 });
        assert_eq!(below, Classification::BelowThreshold { delta_cents: 0 });
        // Marker window boundary: age 30 == window 30 => priced; age 29 => not.
        let at_m = classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(5000), Some(30), Some(30)),
            rates(),
        );
        let below_m = classify(
            CheckId::ExpiredDeleteMarkers,
            marker_ev(Some(5000), Some(29), Some(30)),
            rates(),
        );
        assert_eq!(at_m, Classification::Priced { monthly_cents: 150 });
        assert_eq!(below_m, Classification::BelowThreshold { delta_cents: 0 });
    }

    #[test]
    fn non_enabled_versioning_is_not_eligible() {
        let mut e = ev(Some(100), Some(95));
        e.versioning = VersioningState::Unversioned;
        assert_eq!(
            classify(CheckId::StaleNoncurrentVersions, e, rates()),
            Classification::NotEligible
        );
        let mut m = marker_ev(Some(5000), Some(40), Some(30));
        m.versioning = VersioningState::Suspended;
        assert_eq!(
            classify(CheckId::ExpiredDeleteMarkers, m, rates()),
            Classification::NotEligible
        );
    }

    #[test]
    fn one_check_per_bucket_no_double_counting() {
        // Same bucket evaluated by both IDs: each yields exactly one classification,
        // and duplicate evidence through the same ID is idempotent.
        let e = BucketEvidence {
            noncurrent_gib: Some(100),
            oldest_noncurrent_age_days: Some(95),
            ..marker_ev(Some(2500), Some(40), Some(30))
        };
        let stale = classify(CheckId::StaleNoncurrentVersions, e, rates());
        let markers = classify(CheckId::ExpiredDeleteMarkers, e, rates());
        assert_eq!(stale, Classification::Priced { monthly_cents: 500 });
        assert_eq!(markers, Classification::Priced { monthly_cents: 60 });
        assert_eq!(
            classify(CheckId::StaleNoncurrentVersions, e, rates()),
            stale
        );
        assert_eq!(classify(CheckId::ExpiredDeleteMarkers, e, rates()), markers);
    }

    // ---- adverse: missing required fields => not assessed, no savings ----

    #[test]
    fn missing_stale_fields_are_not_assessed() {
        assert_eq!(
            classify(
                CheckId::StaleNoncurrentVersions,
                ev(Some(100), None),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge)
        );
        assert_eq!(
            classify(
                CheckId::StaleNoncurrentVersions,
                ev(None, Some(95)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingNoncurrentGib)
        );
        let r = S3Rates {
            noncurrent_per_gib_month: None,
            ..rates()
        };
        assert_eq!(
            classify(CheckId::StaleNoncurrentVersions, ev(Some(100), Some(95)), r),
            Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
        );
    }

    #[test]
    fn missing_marker_fields_are_not_assessed() {
        // The observation interval (lifecycle window) removed => marker ID unknown.
        assert_eq!(
            classify(
                CheckId::ExpiredDeleteMarkers,
                marker_ev(Some(5000), Some(40), None),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow)
        );
        assert_eq!(
            classify(
                CheckId::ExpiredDeleteMarkers,
                marker_ev(Some(5000), None, Some(30)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingMarkerAge)
        );
        assert_eq!(
            classify(
                CheckId::ExpiredDeleteMarkers,
                marker_ev(None, Some(40), Some(30)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::MissingMarkerCount)
        );
        let r = S3Rates {
            marker_per_1000_month: None,
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::ExpiredDeleteMarkers,
                marker_ev(Some(5000), Some(40), Some(30)),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
        );
    }

    // ---- adverse: invalid values, overflow, non-positive thresholds ----

    #[test]
    fn negative_values_are_invalid_quantity() {
        assert_eq!(
            classify(
                CheckId::StaleNoncurrentVersions,
                ev(Some(100), Some(-1)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::StaleNoncurrentVersions,
                ev(Some(-50), Some(95)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::ExpiredDeleteMarkers,
                marker_ev(Some(5000), Some(40), Some(-1)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(
            classify(
                CheckId::ExpiredDeleteMarkers,
                marker_ev(Some(-5000), Some(40), Some(30)),
                rates()
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rate_is_invalid_rate_not_savings() {
        let r = S3Rates {
            noncurrent_per_gib_month: Some(-5),
            ..rates()
        };
        assert_eq!(
            classify(CheckId::StaleNoncurrentVersions, ev(Some(100), Some(95)), r),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
        let r = S3Rates {
            marker_per_1000_month: Some(-30),
            ..rates()
        };
        assert_eq!(
            classify(
                CheckId::ExpiredDeleteMarkers,
                marker_ev(Some(5000), Some(40), Some(30)),
                r
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        let c = classify(
            CheckId::StaleNoncurrentVersions,
            ev(Some(i128::MAX), Some(95)),
            S3Rates {
                noncurrent_per_gib_month: Some(i128::MAX),
                ..rates()
            },
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero() {
        // amount 0 with threshold 0 => BelowThreshold, not Priced.
        let zero_rate = S3Rates {
            noncurrent_per_gib_month: Some(0),
            ..rates()
        };
        let c = classify_with_policy(
            CheckId::StaleNoncurrentVersions,
            ev(Some(100), Some(95)),
            zero_rate,
            CheckPolicy {
                threshold_cents: 0,
                ..*policy_for(CheckId::StaleNoncurrentVersions)
            },
        );
        assert_eq!(c, Classification::BelowThreshold { delta_cents: 0 });
        // Negative amount with negative threshold => BelowThreshold.
        assert_eq!(
            threshold_classification(-200, -1000),
            Classification::BelowThreshold { delta_cents: -200 }
        );
        assert_eq!(
            threshold_classification(1, 0),
            Classification::Priced { monthly_cents: 1 }
        );
    }

    // ---- protection blocks cleanup guidance ----

    #[test]
    fn protection_blocks_stale_guidance_but_not_pricing() {
        let mut e = ev(Some(100), Some(95));
        e.protection = BucketProtection::ObjectLockEnabled;
        let c = classify(CheckId::StaleNoncurrentVersions, e, rates());
        assert_eq!(c, Classification::Priced { monthly_cents: 500 });
        assert_eq!(
            cleanup_guidance(c, e, CheckId::StaleNoncurrentVersions),
            None
        );
        e.protection = BucketProtection::LegalHoldActive;
        let c2 = classify(CheckId::StaleNoncurrentVersions, e, rates());
        assert_eq!(
            cleanup_guidance(c2, e, CheckId::StaleNoncurrentVersions),
            None
        );
        // Marker guidance is never blocked by protection.
        let mut m = marker_ev(Some(5000), Some(40), Some(30));
        m.protection = BucketProtection::LegalHoldActive;
        let mc = classify(CheckId::ExpiredDeleteMarkers, m, rates());
        assert_eq!(
            cleanup_guidance(mc, m, CheckId::ExpiredDeleteMarkers),
            Some(Remediation::RemoveExpiredMarkers)
        );
    }

    #[test]
    fn guidance_only_for_priced_classifications() {
        let below = classify(
            CheckId::StaleNoncurrentVersions,
            ev(Some(10), Some(95)),
            rates(),
        );
        assert_eq!(below, Classification::BelowThreshold { delta_cents: 50 });
        let e10 = ev(Some(10), Some(95));
        assert_eq!(
            cleanup_guidance(below, e10, CheckId::StaleNoncurrentVersions),
            None
        );
        let e_missing = ev(Some(100), None);
        let na = classify(CheckId::StaleNoncurrentVersions, e_missing, rates());
        assert_eq!(
            cleanup_guidance(na, e_missing, CheckId::StaleNoncurrentVersions),
            None
        );
    }

    #[test]
    fn policy_table_matches_ids_and_specifies_every_field() {
        assert_eq!(
            CheckId::StaleNoncurrentVersions.as_str(),
            "ws302.stale_noncurrent_versions"
        );
        assert_eq!(
            CheckId::ExpiredDeleteMarkers.as_str(),
            "ws302.expired_delete_markers"
        );
        for policy in POLICY_TABLE {
            assert_eq!(policy.id, policy.check.as_str());
            assert!(policy.lookback_days > 0);
            assert!(policy.threshold_cents > 0);
            assert!(!policy.aws_source.is_empty());
            assert!(!policy.exclusions.is_empty());
            assert!(!policy.remediation.is_empty());
            assert_eq!(policy.eligible_kind, "s3.bucket.versioning_enabled");
        }
    }

    #[test]
    fn policy_override_changes_threshold_behavior() {
        // Same bucket, raised threshold => BelowThreshold instead of Priced.
        let c = classify_with_policy(
            CheckId::StaleNoncurrentVersions,
            ev(Some(80), Some(95)),
            rates(),
            CheckPolicy {
                threshold_cents: 501,
                ..*policy_for(CheckId::StaleNoncurrentVersions)
            },
        );
        assert_eq!(c, Classification::BelowThreshold { delta_cents: 400 });
    }
}

#[cfg(kani)]
mod kani_proofs;
