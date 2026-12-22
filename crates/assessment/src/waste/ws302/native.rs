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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub versioning: VersioningState,
    pub protection: BucketProtection,
    pub noncurrent_gib: Option<i128>,
    pub age_qualified_noncurrent_gib: Option<i128>,
    pub oldest_noncurrent_age_days: Option<i128>,
    pub expired_delete_marker_count: Option<i128>,
    pub individually_qualified_expired_delete_marker_count: Option<i128>,
    pub expired_delete_marker_lifecycle_enabled: Option<bool>,
    pub expired_markers_are_current: Option<bool>,
    pub no_remaining_object_versions: Option<bool>,
}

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
    MissingMarkerLifecycle,
    MissingMarkerCurrentStatus,
    MissingRemainingObjectVersions,
    MissingAgeQualifiedNoncurrentGib,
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

const STALE_NONCURRENT_POLICY: CheckPolicy = CheckPolicy {
    id: "ws302.stale_noncurrent_versions",
    check: CheckId::StaleNoncurrentVersions,
    eligible_kind: "s3.bucket.versioning_enabled",
    aws_source: "s3:GetBucketVersioning+s3:ListObjectVersions",
    evidenced_signal: "at least 1 whole GiB individually evidenced as noncurrent for at least the lookback",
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
};

const EXPIRED_MARKER_POLICY: CheckPolicy = CheckPolicy {
    id: "ws302.expired_delete_markers",
    check: CheckId::ExpiredDeleteMarkers,
    eligible_kind: "s3.bucket.versioning_enabled",
    aws_source: "s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration",
    evidenced_signal: "at least 1,000 delete markers individually evidenced as current, with no remaining object versions and lifecycle action enabled",
    priced_quantity_units: "1,000 delete markers-month",
    pricing_unit_authority: "unresolved: catalog unit not established",
    pricing_authority: "unresolved: no integrated S3 catalog resolver",
    pricing_source: "unresolved: no exact S3 offer resolved",
    pricing_effective_date: "unresolved",
    pricing_scope: "unresolved: region, offer and tier not bound",
    pricing_currency: "unresolved",
    minimum_billable_quantity: 1000,
    lookback_days: 0,
    threshold: "unresolved: no authoritative S3 quote to establish a cost threshold",
    exclusions: "only expired markers proven by S3's current-marker and no-remaining-object-versions condition with lifecycle action enabled qualify",
    remediation: "remove expired delete markers; currently withheld without an authoritative catalog quote",
};

pub const POLICY_TABLE: [CheckPolicy; 2] = [STALE_NONCURRENT_POLICY, EXPIRED_MARKER_POLICY];

pub const fn policy_for(check: CheckId) -> &'static CheckPolicy {
    match check {
        CheckId::StaleNoncurrentVersions => &STALE_NONCURRENT_POLICY,
        CheckId::ExpiredDeleteMarkers => &EXPIRED_MARKER_POLICY,
    }
}

pub fn classify(check: CheckId, ev: BucketEvidence, _rates: S3Rates) -> Classification {
    classify_with_policy(check, ev, _rates, *policy_for(check))
}

pub fn classify_with_policy(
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
            let age_qualified_gib = match ev.age_qualified_noncurrent_gib {
                Some(value) if value < 0 => {
                    return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
                }
                value => value,
            };
            if age_qualified_gib.is_some_and(|value| value > gib) {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            if age < policy.lookback_days || gib < policy.minimum_billable_quantity {
                return Classification::NotEligible;
            }
            let qualified_gib = match age_qualified_gib {
                Some(value) => value,
                None => {
                    return Classification::NotAssessed(
                        NotAssessedReason::MissingAgeQualifiedNoncurrentGib,
                    );
                }
            };
            if !super::flux_core::stale_evidence_eligible(super::flux_core::StaleEvidenceInput {
                age_present: ev.oldest_noncurrent_age_days.is_some(),
                age_days: age,
                gib_present: ev.noncurrent_gib.is_some(),
                noncurrent_gib: gib,
                qualified_gib_present: ev.age_qualified_noncurrent_gib.is_some(),
                age_qualified_gib: qualified_gib,
                lookback_days: policy.lookback_days,
                minimum_gib: policy.minimum_billable_quantity,
            }) {
                return Classification::NotEligible;
            }
            Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
        }
        CheckId::ExpiredDeleteMarkers => {
            let total_count = match ev.expired_delete_marker_count {
                Some(value) if value < 0 => {
                    return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
                }
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerCount),
            };
            let qualified_count = match ev.individually_qualified_expired_delete_marker_count {
                Some(value) if value < 0 || value > total_count => {
                    return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
                }
                Some(value) => value,
                None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerCount),
            };
            match ev.expired_delete_marker_lifecycle_enabled {
                None => {
                    return Classification::NotAssessed(NotAssessedReason::MissingMarkerLifecycle);
                }
                Some(false) => return Classification::NotEligible,
                Some(true) => {}
            }
            match ev.expired_markers_are_current {
                None => {
                    return Classification::NotAssessed(
                        NotAssessedReason::MissingMarkerCurrentStatus,
                    );
                }
                Some(false) => return Classification::NotEligible,
                Some(true) => {}
            }
            match ev.no_remaining_object_versions {
                None => {
                    return Classification::NotAssessed(
                        NotAssessedReason::MissingRemainingObjectVersions,
                    );
                }
                Some(false) => return Classification::NotEligible,
                Some(true) => {}
            }
            if !super::flux_core::marker_evidence_eligible(super::flux_core::MarkerEvidenceInput {
                lifecycle_present: ev.expired_delete_marker_lifecycle_enabled.is_some(),
                lifecycle_enabled: ev.expired_delete_marker_lifecycle_enabled == Some(true),
                count_present: ev.expired_delete_marker_count.is_some(),
                count: total_count,
                qualified_count_present: ev
                    .individually_qualified_expired_delete_marker_count
                    .is_some(),
                qualified_count,
                minimum_count: policy.minimum_billable_quantity,
                current_present: ev.expired_markers_are_current.is_some(),
                current: ev.expired_markers_are_current == Some(true),
                no_remaining_present: ev.no_remaining_object_versions.is_some(),
                no_remaining: ev.no_remaining_object_versions == Some(true),
            }) {
                return Classification::NotEligible;
            }
            Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
        }
    }
}

pub fn cleanup_guidance(
    _classification: Classification,
    _ev: BucketEvidence,
    _check: CheckId,
) -> Option<Remediation> {
    None
}

pub fn assess(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Assessment {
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
