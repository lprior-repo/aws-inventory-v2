#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
mod flux_core;

#[cfg(not(inventory_verus))]
mod native;
#[cfg(not(inventory_verus))]
pub use native::*;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyObservationInput<'a> {
    pub check: CheckId,
    pub evidence: BucketEvidence,
    pub rates: S3Rates,
    pub rule_version: &'a [u8],
    pub subject_key: &'a [u8],
    pub evidence_reference: crate::evidence::fact::EvidenceReference,
    pub period: u64,
    pub context: crate::evidence::fact::EvidenceContext,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolicyFinding {
    assessment: Assessment,
    finding: crate::evidence::fact::Finding,
}

#[cfg(not(inventory_verus))]
impl PolicyFinding {
    pub fn assessment(&self) -> &Assessment {
        &self.assessment
    }

    pub fn finding(&self) -> &crate::evidence::fact::Finding {
        &self.finding
    }
}

#[cfg(not(inventory_verus))]
pub fn assess_observation(
    input: PolicyObservationInput<'_>,
) -> Result<PolicyFinding, crate::evidence::fact::FactError> {
    use crate::evidence::fact::{AmountBasis, CoverageClass, Envelope, Finding, ReasonCode};

    let assessment = assess(input.check, input.evidence, input.rates);
    let (coverage, reason, basis) = match assessment.outcome {
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate | NotAssessedReason::MissingMarkerRate,
        )) if input.context.eligibility == crate::evidence::fact::Eligibility::Eligible
            && matches!(
                input.context.scope,
                crate::evidence::fact::ResourceScope::Known(_)
            ) =>
        {
            (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Uncertain { usd_micros: 0 },
            )
        }
        _ => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
    };
    let envelope = Envelope::new(
        input.context,
        coverage,
        reason,
        input.observed_at_ms,
        input.confidence_permille,
        basis,
    )?;
    let finding = Finding::new(
        assessment.id.as_bytes(),
        input.rule_version,
        input.subject_key,
        policy_for(input.check).aws_source.as_bytes(),
        input.evidence_reference,
        input.period,
        envelope,
    )?;
    Ok(PolicyFinding {
        assessment,
        finding,
    })
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct PolicyFindingReportRow<'a> {
    row: crate::report::redaction::SafeFindingRow<'a>,
    policy_finding: &'a PolicyFinding,
}

#[cfg(not(inventory_verus))]
impl<'a> PolicyFindingReportRow<'a> {
    pub fn row(&self) -> crate::report::redaction::SafeFindingRow<'a> {
        self.row
    }

    pub fn policy_finding(&self) -> &'a PolicyFinding {
        self.policy_finding
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug)]
pub struct PolicyFindingReportProjection<'a> {
    rows: Vec<PolicyFindingReportRow<'a>>,
}

#[cfg(not(inventory_verus))]
impl<'a> PolicyFindingReportProjection<'a> {
    pub fn rows(&self) -> &[PolicyFindingReportRow<'a>] {
        &self.rows
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PolicyFindingReportError {
    #[error("WS302 policy result does not match its finding rule")]
    InvalidPolicyBinding,
    #[error("WS302 policy finding is not present in the assessment view")]
    FindingNotInView,
    #[error("WS302 policy finding matches multiple assessment rows")]
    AmbiguousFinding,
    #[error("WS302 policy result is not eligible for a report match")]
    IneligibleFinding,
    #[error("WS302 finding has no canonical public report row")]
    FindingNotInReport,
    #[error("WS302 report projection allocation failed")]
    Allocation,
}

#[cfg(not(inventory_verus))]
pub fn project_policy_findings<'a>(
    view: &crate::evidence::view::AssessmentView<'_>,
    safe_report: &'a crate::report::redaction::ShareSafeReport<'_>,
    policy_findings: &'a [PolicyFinding],
) -> Result<PolicyFindingReportProjection<'a>, PolicyFindingReportError> {
    for policy_finding in policy_findings {
        let assessment = policy_finding.assessment;
        if assessment.check.as_str() != assessment.id
            || assessment != assess(assessment.check, assessment.evidence, S3Rates::unresolved())
            || policy_finding.finding.rule_id() != assessment.id.as_bytes()
            || policy_finding.finding.evidence_source()
                != policy_for(assessment.check).aws_source.as_bytes()
        {
            return Err(PolicyFindingReportError::InvalidPolicyBinding);
        }
    }
    if policy_findings.iter().any(|policy_finding| {
        policy_finding.assessment.outcome
            == AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    }) {
        return Err(PolicyFindingReportError::IneligibleFinding);
    }

    let mut rows = Vec::new();
    rows.try_reserve_exact(
        policy_findings
            .len()
            .min(crate::evidence::view::MAX_FINDINGS),
    )
    .map_err(|_| PolicyFindingReportError::Allocation)?;

    for policy_finding in policy_findings {
        let assessment = policy_finding.assessment;
        let mut matched_view = None;
        for finding_view in view.findings() {
            if finding_view.finding() == &policy_finding.finding {
                if matched_view.is_some() {
                    return Err(PolicyFindingReportError::AmbiguousFinding);
                }
                matched_view = Some(finding_view);
            }
        }
        let finding_view = matched_view.ok_or(PolicyFindingReportError::FindingNotInView)?;

        let mut matched_row = None;
        for (ordinal, row) in safe_report.findings().enumerate() {
            let report_local_id =
                u32::try_from(ordinal).map_err(|_| PolicyFindingReportError::FindingNotInReport)?;
            if row.report_local_id().is_none_or(|id| id == report_local_id)
                && safe_report.finding_matches(
                    report_local_id,
                    finding_view.finding(),
                    finding_view.resource(),
                    finding_view.rank(),
                )
                && row.period() == Some(policy_finding.finding.period())
            {
                if matched_row.is_some() {
                    return Err(PolicyFindingReportError::AmbiguousFinding);
                }
                matched_row = Some(row);
            }
        }
        let row = matched_row.ok_or(PolicyFindingReportError::FindingNotInReport)?;
        if rows.iter().any(|projected: &PolicyFindingReportRow<'_>| {
            projected.policy_finding.assessment == policy_finding.assessment
                && projected.policy_finding.finding == policy_finding.finding
        }) {
            continue;
        }
        if rows.iter().any(|projected: &PolicyFindingReportRow<'_>| {
            projected
                .row
                .report_local_id()
                .zip(row.report_local_id())
                .is_some_and(|(projected_id, row_id)| projected_id == row_id)
                || std::ptr::eq(projected.policy_finding.finding(), policy_finding.finding())
        }) {
            return Err(PolicyFindingReportError::AmbiguousFinding);
        }
        rows.push(PolicyFindingReportRow {
            row,
            policy_finding,
        });
    }

    Ok(PolicyFindingReportProjection { rows })
}

#[cfg(inventory_verus)]
verus! {

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StaleNoncurrentVersions,
    ExpiredDeleteMarkers,
}

impl CheckId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == check_id_spec(*self),
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::StaleNoncurrentVersions => "ws302.stale_noncurrent_versions",
            CheckId::ExpiredDeleteMarkers => "ws302.expired_delete_markers",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersioningState {
    Enabled,
    Suspended,
    Unversioned,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BucketProtection {
    Unprotected,
    ObjectLockEnabled,
    LegalHoldActive,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3Rates;

impl S3Rates {
    pub const fn unresolved() -> Self {
        Self
    }
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    MissingNoncurrentGib,
    MissingNoncurrentAge,
    MissingAgeQualifiedNoncurrentGib,
    MissingStaleRate,
    MissingMarkerCount,
    MissingMarkerLifecycle,
    MissingMarkerCurrentStatus,
    MissingRemainingObjectVersions,
    MissingMarkerRate,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ExpireNoncurrentVersions,
    RemoveExpiredMarkers,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssessmentOutcome {
    Unpriced(UnpricedReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub check: CheckId,
    pub id: &'static str,
    pub evidence: BucketEvidence,
    pub outcome: AssessmentOutcome,
    pub remediation: Option<Remediation>,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICY_TABLE: [CheckPolicy; 2] = [
    CheckPolicy {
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
    },
    CheckPolicy {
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
    },
];

pub open spec fn policy_for_spec(check: CheckId) -> CheckPolicy {
    match check {
        CheckId::StaleNoncurrentVersions => POLICY_TABLE[0],
        CheckId::ExpiredDeleteMarkers => POLICY_TABLE[1],
    }
}

pub open spec fn policy_matches_spec(policy: CheckPolicy, check: CheckId) -> bool {
    let expected = policy_for_spec(check);
    policy.id@ == expected.id@
        && policy.check == expected.check
        && policy.eligible_kind@ == expected.eligible_kind@
        && policy.aws_source@ == expected.aws_source@
        && policy.evidenced_signal@ == expected.evidenced_signal@
        && policy.priced_quantity_units@ == expected.priced_quantity_units@
        && policy.pricing_unit_authority@ == expected.pricing_unit_authority@
        && policy.pricing_authority@ == expected.pricing_authority@
        && policy.pricing_source@ == expected.pricing_source@
        && policy.pricing_effective_date@ == expected.pricing_effective_date@
        && policy.pricing_scope@ == expected.pricing_scope@
        && policy.pricing_currency@ == expected.pricing_currency@
        && policy.minimum_billable_quantity == expected.minimum_billable_quantity
        && policy.lookback_days == expected.lookback_days
        && policy.threshold@ == expected.threshold@
        && policy.exclusions@ == expected.exclusions@
        && policy.remediation@ == expected.remediation@
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(row => ensures
    policy_matches_spec(*row, check),
))]
pub const fn policy_for(check: CheckId) -> &'static CheckPolicy {
    match check {
        CheckId::StaleNoncurrentVersions => &POLICY_TABLE[0],
        CheckId::ExpiredDeleteMarkers => &POLICY_TABLE[1],
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(policy => ensures
    policy_matches_spec(policy, check),
))]
pub fn policy_for_verified(check: CheckId) -> CheckPolicy {
    *policy_for(check)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == policy_matches_spec(policy, check),
))]
fn policy_matches_exec(policy: CheckPolicy, check: CheckId) -> bool {
    let expected = policy_for_verified(check);
    let result = policy.id == expected.id
        && policy.check == expected.check
        && policy.eligible_kind == expected.eligible_kind
        && policy.aws_source == expected.aws_source
        && policy.evidenced_signal == expected.evidenced_signal
        && policy.priced_quantity_units == expected.priced_quantity_units
        && policy.pricing_unit_authority == expected.pricing_unit_authority
        && policy.pricing_authority == expected.pricing_authority
        && policy.pricing_source == expected.pricing_source
        && policy.pricing_effective_date == expected.pricing_effective_date
        && policy.pricing_scope == expected.pricing_scope
        && policy.pricing_currency == expected.pricing_currency
        && policy.minimum_billable_quantity == expected.minimum_billable_quantity
        && policy.lookback_days == expected.lookback_days
        && policy.threshold == expected.threshold
        && policy.exclusions == expected.exclusions
        && policy.remediation == expected.remediation;
    proof! {
        reveal(policy_matches_spec);
        reveal(policy_for_spec);
        assert(expected.id@ == policy_for_spec(check).id@);
        assert(expected.check == policy_for_spec(check).check);
        assert(expected.eligible_kind@ == policy_for_spec(check).eligible_kind@);
        assert(expected.aws_source@ == policy_for_spec(check).aws_source@);
        assert(expected.evidenced_signal@ == policy_for_spec(check).evidenced_signal@);
        assert(expected.priced_quantity_units@ == policy_for_spec(check).priced_quantity_units@);
        assert(expected.pricing_unit_authority@ == policy_for_spec(check).pricing_unit_authority@);
        assert(expected.pricing_authority@ == policy_for_spec(check).pricing_authority@);
        assert(expected.pricing_source@ == policy_for_spec(check).pricing_source@);
        assert(expected.pricing_effective_date@ == policy_for_spec(check).pricing_effective_date@);
        assert(expected.pricing_scope@ == policy_for_spec(check).pricing_scope@);
        assert(expected.pricing_currency@ == policy_for_spec(check).pricing_currency@);
        assert(expected.minimum_billable_quantity == policy_for_spec(check).minimum_billable_quantity);
        assert(expected.lookback_days == policy_for_spec(check).lookback_days);
        assert(expected.threshold@ == policy_for_spec(check).threshold@);
        assert(expected.exclusions@ == policy_for_spec(check).exclusions@);
        assert(expected.remediation@ == policy_for_spec(check).remediation@);
        assert(result == policy_matches_spec(policy, check));
    }
    result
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
        && opt_nonneg(ev.expired_delete_marker_count)
}


pub open spec fn stale_quantities_valid(ev: BucketEvidence) -> bool {
    opt_nonneg(ev.noncurrent_gib)
        && opt_nonneg(ev.age_qualified_noncurrent_gib)
        && opt_nonneg(ev.oldest_noncurrent_age_days)
        && match (ev.noncurrent_gib, ev.age_qualified_noncurrent_gib) {
            (Some(total), Some(qualified)) => qualified <= total,
            _ => true,
        }
}

pub open spec fn marker_quantities_valid(ev: BucketEvidence) -> bool {
    opt_nonneg(ev.expired_delete_marker_count)
        && opt_nonneg(ev.individually_qualified_expired_delete_marker_count)
        && match (ev.expired_delete_marker_count, ev.individually_qualified_expired_delete_marker_count) {
            (Some(total), Some(qualified)) => qualified <= total,
            _ => true,
        }
}

pub open spec fn marker_evidence_eligible(ev: BucketEvidence, minimum: i128) -> bool {
    ev.expired_delete_marker_lifecycle_enabled == Some(true)
        && ev.expired_markers_are_current == Some(true)
        && ev.no_remaining_object_versions == Some(true)
        && opt_nonneg(ev.expired_delete_marker_count)
        && opt_nonneg(ev.individually_qualified_expired_delete_marker_count)
        && match (ev.expired_delete_marker_count, ev.individually_qualified_expired_delete_marker_count) {
            (Some(total), Some(qualified)) => qualified >= minimum && qualified <= total,
            _ => false,
        }
}
pub open spec fn classify_spec(
    check: CheckId,
    ev: BucketEvidence,
    _rates: S3Rates,
) -> Classification {
    classify_with_policy_spec(check, ev, policy_for_spec(check))
}

pub open spec fn classify_with_policy_spec(
    check: CheckId,
    ev: BucketEvidence,
    policy: CheckPolicy,
) -> Classification {
    if !policy_matches_spec(policy, check) || ev.versioning != VersioningState::Enabled {
        Classification::NotEligible
    } else {
        match check {
            CheckId::StaleNoncurrentVersions => {
                match ev.oldest_noncurrent_age_days {
                    None => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
                    Some(age) => {
                        if !stale_quantities_valid(ev) {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else {
                            match ev.noncurrent_gib {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::MissingNoncurrentGib,
                                ),
                                Some(gib)
                                    if age < policy.lookback_days
                                        || gib < policy.minimum_billable_quantity =>
                                {
                                    Classification::NotEligible
                                }
                                Some(_) => match ev.age_qualified_noncurrent_gib {
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::MissingAgeQualifiedNoncurrentGib,
                                    ),
                                    Some(qualified)
                                        if qualified >= policy.minimum_billable_quantity =>
                                    {
                                        Classification::NotAssessed(
                                            NotAssessedReason::MissingStaleRate,
                                        )
                                    }
                                    Some(_) => Classification::NotEligible,
                                },
                            }
                        }
                    }
                }
            }
            CheckId::ExpiredDeleteMarkers => {
                if !marker_quantities_valid(ev) {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else {
                    match (
                        ev.expired_delete_marker_count,
                        ev.individually_qualified_expired_delete_marker_count,
                    ) {
                        (None, _) | (_, None) => {
                            Classification::NotAssessed(NotAssessedReason::MissingMarkerCount)
                        }
                        (Some(_), Some(qualified)) => {
                            match ev.expired_delete_marker_lifecycle_enabled {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::MissingMarkerLifecycle,
                                ),
                                Some(false) => Classification::NotEligible,
                                Some(true) => match ev.expired_markers_are_current {
                                    None => Classification::NotAssessed(
                                        NotAssessedReason::MissingMarkerCurrentStatus,
                                    ),
                                    Some(false) => Classification::NotEligible,
                                    Some(true) => match ev.no_remaining_object_versions {
                                        None => Classification::NotAssessed(
                                            NotAssessedReason::MissingRemainingObjectVersions,
                                        ),
                                        Some(false) => Classification::NotEligible,
                                        Some(true) if qualified < policy.minimum_billable_quantity => {
                                            Classification::NotEligible
                                        }
                                        Some(true)
                                            if marker_evidence_eligible(ev, policy.minimum_billable_quantity) =>
                                        {
                                            Classification::NotAssessed(
                                                NotAssessedReason::MissingMarkerRate,
                                            )
                                        }
                                        Some(true) => Classification::NotEligible,
                                    },
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

pub open spec fn guidance(
    _classification: Classification,
    _ev: BucketEvidence,
    _check: CheckId,
) -> Option<Remediation> {
    None
}

pub open spec fn check_id_spec(check: CheckId) -> &'static str {
    match check {
        CheckId::StaleNoncurrentVersions => "ws302.stale_noncurrent_versions",
        CheckId::ExpiredDeleteMarkers => "ws302.expired_delete_markers",
    }
}

pub open spec fn assess_spec(
    check: CheckId,
    ev: BucketEvidence,
    rates: S3Rates,
) -> Assessment {
    let classification = classify_spec(check, ev, rates);
    let outcome = match classification {
        Classification::NotAssessed(reason) =>
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(reason)),
        Classification::NotEligible => AssessmentOutcome::Unpriced(UnpricedReason::NotEligible),
    };
    Assessment {
        check,
        id: check_id_spec(check),
        evidence: ev,
        outcome,
        remediation: guidance(classification, ev, check),
    }
}

pub open spec fn assessment_matches_spec(
    assessment: Assessment,
    check: CheckId,
    ev: BucketEvidence,
    rates: S3Rates,
) -> bool {
    let expected = assess_spec(check, ev, rates);
    assessment.check == expected.check
        && assessment.id@ == expected.id@
        && assessment.evidence == expected.evidence
        && assessment.outcome == expected.outcome
        && assessment.remediation == expected.remediation
}


}
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, rates),
))]
pub fn classify(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Classification {
    let policy = policy_for_verified(check);
    classify_with_policy(check, ev, rates, policy)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !policy_matches_spec(policy, check) {
        Classification::NotEligible
    } else {
        classify_with_policy_spec(check, ev, policy)
    },
))]
pub fn classify_with_policy(
    check: CheckId,
    ev: BucketEvidence,
    rates: S3Rates,
    policy: CheckPolicy,
) -> Classification {
    let policy_matches = policy_matches_exec(policy, check);
    let result = if !policy_matches {
        Classification::NotEligible
    } else if ev.versioning != VersioningState::Enabled {
        proof! {
            assert(policy_matches_spec(policy, check));
        }
        Classification::NotEligible
    } else {
        proof! {
            assert(policy_matches_spec(policy, check));
        }
        match check {
            CheckId::StaleNoncurrentVersions => classify_stale(ev, policy),
            CheckId::ExpiredDeleteMarkers => classify_markers(ev, policy),
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(policy_matches == policy_matches_spec(policy, check));
        assert(result == if policy_matches {
            classify_with_policy_spec(check, ev, policy)
        } else {
            Classification::NotEligible
        }) by {
            reveal(classify_with_policy_spec);
            reveal(policy_for_spec);
        }
    }
    result
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == stale_quantities_valid(ev),
))]
fn stale_quantities_valid_exec(ev: BucketEvidence) -> bool {
    let gib_valid = opt_nonneg_exec(ev.noncurrent_gib);
    let qualified_gib_valid = opt_nonneg_exec(ev.age_qualified_noncurrent_gib);
    let age_valid = opt_nonneg_exec(ev.oldest_noncurrent_age_days);
    let within_total = match (ev.noncurrent_gib, ev.age_qualified_noncurrent_gib) {
        (Some(total), Some(qualified)) => qualified <= total,
        _ => true,
    };
    let result = gib_valid && qualified_gib_valid && age_valid && within_total;
    proof! {
        assert(gib_valid == opt_nonneg(ev.noncurrent_gib));
        assert(qualified_gib_valid == opt_nonneg(ev.age_qualified_noncurrent_gib));
        assert(age_valid == opt_nonneg(ev.oldest_noncurrent_age_days));
        reveal(stale_quantities_valid);
        assert(result == stale_quantities_valid(ev));
    }
    result
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == marker_evidence_eligible(ev, minimum),
))]
pub fn marker_evidence_eligible_exec(ev: BucketEvidence, minimum: i128) -> bool {
    let lifecycle = ev.expired_delete_marker_lifecycle_enabled == Some(true);
    let current = ev.expired_markers_are_current == Some(true);
    let no_remaining = ev.no_remaining_object_versions == Some(true);
    let counts_nonnegative = opt_nonneg_exec(ev.expired_delete_marker_count)
        && opt_nonneg_exec(ev.individually_qualified_expired_delete_marker_count);
    let count_qualified = counts_nonnegative
        && match (
            ev.expired_delete_marker_count,
            ev.individually_qualified_expired_delete_marker_count,
        ) {
            (Some(total), Some(qualified)) => qualified >= minimum && qualified <= total,
            _ => false,
        };
    let result = lifecycle && current && no_remaining && count_qualified;
    proof! {
        assert(lifecycle == (ev.expired_delete_marker_lifecycle_enabled == Some(true)));
        assert(current == (ev.expired_markers_are_current == Some(true)));
        assert(no_remaining == (ev.no_remaining_object_versions == Some(true)));
        assert(counts_nonnegative == (opt_nonneg(ev.expired_delete_marker_count)
            && opt_nonneg(ev.individually_qualified_expired_delete_marker_count)));
        assert(count_qualified == (counts_nonnegative && match (
            ev.expired_delete_marker_count,
            ev.individually_qualified_expired_delete_marker_count,
        ) {
            (Some(total), Some(qualified)) => qualified >= minimum && qualified <= total,
            _ => false,
        }));
        reveal(marker_evidence_eligible);
        assert(result == marker_evidence_eligible(ev, minimum));
    }
    result
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == marker_quantities_valid(ev),
))]
pub fn marker_quantities_valid_exec(ev: BucketEvidence) -> bool {
    let total_valid = opt_nonneg_exec(ev.expired_delete_marker_count);
    let qualified_valid = opt_nonneg_exec(ev.individually_qualified_expired_delete_marker_count);
    let within_total = match (
        ev.expired_delete_marker_count,
        ev.individually_qualified_expired_delete_marker_count,
    ) {
        (Some(total), Some(qualified)) => qualified <= total,
        _ => true,
    };
    let result = total_valid && qualified_valid && within_total;
    proof! {
        assert(total_valid == opt_nonneg(ev.expired_delete_marker_count));
        assert(qualified_valid == opt_nonneg(ev.individually_qualified_expired_delete_marker_count));
        reveal(marker_quantities_valid);
        assert(result == marker_quantities_valid(ev));
    }
    result
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    policy_matches_spec(policy, CheckId::StaleNoncurrentVersions),
    ev.versioning == VersioningState::Enabled,
    ensures result == classify_with_policy_spec(CheckId::StaleNoncurrentVersions, ev, policy),
))]
fn classify_stale(ev: BucketEvidence, policy: CheckPolicy) -> Classification {
    let age = ev.oldest_noncurrent_age_days;
    let quantities_valid = stale_quantities_valid_exec(ev);
    let result = match (age, ev.noncurrent_gib) {
        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
        (Some(_), _) if !quantities_valid => {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        }
        (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingNoncurrentGib),
        (Some(age), Some(gib))
            if age < policy.lookback_days || gib < policy.minimum_billable_quantity =>
        {
            Classification::NotEligible
        }
        (Some(_), Some(_)) => match ev.age_qualified_noncurrent_gib {
            None => {
                Classification::NotAssessed(NotAssessedReason::MissingAgeQualifiedNoncurrentGib)
            }
            Some(qualified) if qualified >= policy.minimum_billable_quantity => {
                Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
            }
            Some(_) => Classification::NotEligible,
        },
    };
    #[cfg(inventory_verus)]
    result
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    policy_matches_spec(policy, CheckId::ExpiredDeleteMarkers),
    ev.versioning == VersioningState::Enabled,
    ensures result == classify_with_policy_spec(CheckId::ExpiredDeleteMarkers, ev, policy),
))]
fn classify_markers(ev: BucketEvidence, policy: CheckPolicy) -> Classification {
    let quantities_valid = marker_quantities_valid_exec(ev);
    let total = ev.expired_delete_marker_count;
    let qualified = ev.individually_qualified_expired_delete_marker_count;
    let source_eligible = marker_evidence_eligible_exec(ev, policy.minimum_billable_quantity);
    let result = if !quantities_valid {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match (total, qualified) {
            (None, _) | (_, None) => {
                Classification::NotAssessed(NotAssessedReason::MissingMarkerCount)
            }
            (Some(_), Some(qualified)) => match ev.expired_delete_marker_lifecycle_enabled {
                None => Classification::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
                Some(false) => Classification::NotEligible,
                Some(true) => match ev.expired_markers_are_current {
                    None => {
                        Classification::NotAssessed(NotAssessedReason::MissingMarkerCurrentStatus)
                    }
                    Some(false) => Classification::NotEligible,
                    Some(true) => match ev.no_remaining_object_versions {
                        None => Classification::NotAssessed(
                            NotAssessedReason::MissingRemainingObjectVersions,
                        ),
                        Some(false) => Classification::NotEligible,
                        Some(true) if qualified < policy.minimum_billable_quantity => {
                            Classification::NotEligible
                        }
                        Some(true) if source_eligible => {
                            Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
                        }
                        Some(true) => Classification::NotEligible,
                    },
                },
            },
        }
    };
    result
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == quantities_valid(ev),
))]
fn quantities_valid_exec(ev: BucketEvidence) -> bool {
    opt_nonneg_exec(ev.noncurrent_gib)
        && opt_nonneg_exec(ev.oldest_noncurrent_age_days)
        && opt_nonneg_exec(ev.expired_delete_marker_count)
}

#[cfg(inventory_verus)]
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

#[cfg(inventory_verus)]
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

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(assess_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    assessment_matches_spec(result, check, ev, rates),
))]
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

#[cfg(test)]
mod tests;
