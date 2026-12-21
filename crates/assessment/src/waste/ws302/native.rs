//! Cargo-native definitions for the WS302 pure assessment boundary.
//!
//! The Verus build uses the corresponding definitions in `ws302.rs`; these
//! definitions keep the same public API available to ordinary Rust callers.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StaleNoncurrentVersions,
    ExpiredDeleteMarkers,
}

impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::StaleNoncurrentVersions => "ws302.stale_noncurrent_versions",
            CheckId::ExpiredDeleteMarkers => "ws302.expired_delete_markers",
        }
    }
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

/// Proven per-bucket evidence; absent means unknown, never zero.
/// `noncurrent_gib` is whole GiB individually evidenced to have remained
/// noncurrent through the policy lookback; unrelated or younger bytes do not
/// qualify. `delete_marker_count` counts only markers individually evidenced
/// older than both the lifecycle window and minimum lookback.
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

/// Marker for the absent S3 catalog resolver; it carries no synthetic rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3Rates;

impl S3Rates {
    pub const fn unresolved() -> Self {
        Self
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ExpireNoncurrentVersions,
    RemoveExpiredMarkers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssessmentOutcome {
    Unpriced(UnpricedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub check: CheckId,
    pub id: &'static str,
    pub evidence: BucketEvidence,
    pub outcome: AssessmentOutcome,
    pub remediation: Option<Remediation>,
}

pub const POLICY_TABLE: [CheckPolicy; 2] = [
    CheckPolicy {
        id: "ws302.stale_noncurrent_versions",
        check: CheckId::StaleNoncurrentVersions,
        eligible_kind: "s3.bucket.versioning_enabled",
        aws_source: "s3:GetBucketVersioning+s3:ListObjectVersions",
        evidenced_signal: "at least 1 whole GiB of noncurrent storage individually evidenced past the lookback",
        priced_quantity_units: "GiB-month",
        pricing_unit_authority: "unresolved: catalog unit not established",
        pricing_authority: "unresolved: no integrated S3 catalog resolver",
        pricing_source: "unresolved: no exact S3 offer resolved",
        pricing_effective_date: "unresolved",
        pricing_scope: "unresolved: region, offer and tier not bound",
        pricing_currency: "unresolved",
        minimum_billable_quantity: 1,
        lookback_days: 90,
        threshold: "unresolved: no authoritative S3 quote to establish a cost threshold",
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
        threshold: "unresolved: no authoritative S3 quote to establish a cost threshold",
        exclusions: "buckets without a proven expire-delete-markers window are not assessed",
        remediation: "remove delete markers older than the lifecycle window; currently withheld without an authoritative catalog quote",
    },
];

pub const fn policy_for(check: CheckId) -> &'static CheckPolicy {
    match check {
        CheckId::StaleNoncurrentVersions => &POLICY_TABLE[0],
        CheckId::ExpiredDeleteMarkers => &POLICY_TABLE[1],
    }
}

pub fn classify(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Classification {
    classify_with_policy(check, ev, rates, *policy_for(check))
}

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
        CheckId::StaleNoncurrentVersions => {
            let age = match ev.oldest_noncurrent_age_days {
                Some(value) => value,
                None => {
                    return Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge);
                }
            };
            if age < 0 || ev.noncurrent_gib.is_some_and(|gib| gib < 0) {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            let gib = match ev.noncurrent_gib {
                Some(value) => value,
                None => {
                    return Classification::NotAssessed(NotAssessedReason::MissingNoncurrentGib);
                }
            };
            if age < policy.lookback_days || gib < policy.minimum_billable_quantity {
                return Classification::NotEligible;
            }
            Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
        }
        CheckId::ExpiredDeleteMarkers => {
            let policy_lookback = match policy.lookback_days {
                value if value >= 0 => value,
                _ => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            };
            let age = match ev.oldest_marker_age_days {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerAge),
            };
            let window = match ev.marker_expire_days {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerWindow),
            };
            if age < 0 || window < 0 || ev.delete_marker_count.is_some_and(|count| count < 0) {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            let count = match ev.delete_marker_count {
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerCount),
            };
            if age < window || age < policy_lookback {
                return Classification::NotEligible;
            }
            if count < policy.minimum_billable_quantity {
                return Classification::NotEligible;
            }
            Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
        }
    }
}

pub fn cleanup_guidance(
    classification: Classification,
    ev: BucketEvidence,
    check: CheckId,
) -> Option<Remediation> {
    match classification {
        Classification::NotAssessed(_) | Classification::NotEligible => None,
    }
}

/// This policy leaf has no integrated catalog resolver. Public callers cannot
/// construct rates from arbitrary cents, so assessment honestly remains
/// not-assessed for otherwise qualifying quantities.
pub const fn assess(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Assessment {
    let classification = classify(check, ev, rates);
    let outcome = match classification {
        Classification::NotAssessed(reason) => {
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(reason))
        }
        Classification::NotEligible => AssessmentOutcome::Unpriced(UnpricedReason::NotEligible),
    };
    Assessment {
        check,
        id: check.as_str(),
        evidence: ev,
        outcome,
        remediation: cleanup_guidance(classification, ev, check),
    }
}
