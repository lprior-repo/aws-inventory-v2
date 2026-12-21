//! ws302 — S3 versioning waste checks: stale noncurrent versions and expired
//! delete markers.
//!
//! Pure, deterministic, table-driven; no I/O. Evidence sources are
//! `s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration`:
//! bucket versioning state, protection flags, noncurrent-version bytes and
//! ages, plus the `ExpiredObjectDeleteMarker` lifecycle boolean and counts of
//! markers proven current with no remaining object versions.
//! Intended price units are whole GiB-months
//! and whole thousands of delete markers-months; partial marker thousands
//! are excluded. This leaf has no catalog resolver that binds an S3 quote to
//! source, offer, currency, region, unit and effective date, so even complete
//! positive evidence remains [`Classification::NotAssessed`] for pricing.
//! Missing required evidence also yields [`Classification::NotAssessed`],
//! never a zero or savings claim. A hygiene flag alone is never billable.
//!
//! Each check ID is isolated: stale versions must individually meet their
//! lookback; marker eligibility requires both the configured boolean lifecycle
//! action and evidence of current delete markers with no remaining versions.
//! S3's `ExpiredObjectDeleteMarker` action is boolean, not a day interval.
//!
//! Under `inventory_verus` every type and function is verified in place
//! (`verus_verify` / `verus_spec`), with the pure spec functions kept in one
//! `verus!` block inside this same file. Ordinary Rust uses the matching
//! native definitions in `ws302/native.rs`; the witnesses in
//! `specs/verus/proofAiws302.rs` assert against the verified core.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
mod flux_core;

#[cfg(not(inventory_verus))]
mod native;
#[cfg(not(inventory_verus))]
pub use native::*;

// =====================================================================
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyFinding {
    /// Typed WS302 outcome and the exact count/age evidence used to derive it.
    assessment: Assessment,
    /// Generic fact derived from the same policy observation input.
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

/// Derive the typed WS302 assessment and generic stored finding from one
/// evidence input, retaining the exact policy reason beside its linked fact.
#[cfg(not(inventory_verus))]
pub fn assess_observation(
    input: PolicyObservationInput<'_>,
) -> Result<PolicyFinding, crate::evidence::fact::FactError> {
    use crate::evidence::fact::{AmountBasis, CoverageClass, Envelope, Finding, ReasonCode};

    let assessment = assess(input.check, input.evidence, input.rates);
    let reason_code = ReasonCode::FieldAbsent;
    let envelope = Envelope::new(
        input.context,
        CoverageClass::NoCoverage,
        reason_code,
        input.observed_at_ms,
        input.confidence_permille,
        AmountBasis::Absent,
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

/// Report-side association between a canonical redacted finding row and its
/// typed WS302 policy result. The generic report schema remains unchanged.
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

/// WS302's private typed sidecar for canonical public report rows.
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

/// Attach each typed WS302 result to its exact canonical redacted report row.
/// This preserves missing-evidence and missing-price reasons without changing
/// the shared finding or report schema.
#[cfg(not(inventory_verus))]
pub fn project_policy_findings<'a>(
    view: &crate::evidence::view::AssessmentView<'_>,
    safe_report: &'a crate::report::redaction::ShareSafeReport<'_>,
    policy_findings: &'a [PolicyFinding],
) -> Result<PolicyFindingReportProjection<'a>, PolicyFindingReportError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(policy_findings.len())
        .map_err(|_| PolicyFindingReportError::Allocation)?;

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
        if assessment.outcome == AssessmentOutcome::Unpriced(UnpricedReason::NotEligible) {
            return Err(PolicyFindingReportError::IneligibleFinding);
        }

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
        for row in safe_report.findings() {
            let Some(report_local_id) = row.report_local_id() else {
                continue;
            };
            if safe_report.finding_matches(
                report_local_id,
                finding_view.finding(),
                finding_view.resource(),
                finding_view.rank(),
            ) && row.period() == Some(policy_finding.finding.period())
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
            projected.row.report_local_id() == row.report_local_id()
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
/// not qualify unrelated bytes. `expired_delete_marker_count` is the count of
/// markers whose current-version and no-remaining-object-versions state was
/// proven from `ListObjectVersions`, matching S3's expired-marker condition.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub versioning: VersioningState,
    pub protection: BucketProtection,
    pub noncurrent_gib: Option<i128>,
    pub oldest_noncurrent_age_days: Option<i128>,
    pub expired_delete_marker_count: Option<i128>,
    pub expired_delete_marker_lifecycle_enabled: Option<bool>,
}

/// Explicitly absent pricing dependency. This unit type carries no rate or
/// asserted currency; the S3 catalog resolver is not integrated in this leaf.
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
    MissingMarkerLifecycle,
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

/// The cleanup guidance a priced, unblocked classification names.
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
        evidenced_signal: "at least 1,000 expired delete markers individually evidenced by the current-marker and no-remaining-object-versions condition, with lifecycle action enabled",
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
        && opt_nonneg(ev.expired_delete_marker_count)
}

pub open spec fn stale_quantities_valid(ev: BucketEvidence) -> bool {
    opt_nonneg(ev.noncurrent_gib) && opt_nonneg(ev.oldest_noncurrent_age_days)
}

pub open spec fn marker_quantities_valid(ev: BucketEvidence) -> bool {
    opt_nonneg(ev.expired_delete_marker_count)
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
                            Some(gib) if age < policy.lookback_days || gib < policy.minimum_billable_quantity =>
                                Classification::NotEligible,
                            Some(_) => Classification::NotAssessed(NotAssessedReason::MissingStaleRate),
                        }
                    }
                }
            }
        }
        CheckId::ExpiredDeleteMarkers => {
            if !marker_quantities_valid(ev) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else {
                match ev.expired_delete_marker_lifecycle_enabled {
                    None => Classification::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
                    Some(false) => Classification::NotEligible,
                    Some(true) => match ev.expired_delete_marker_count {
                        None => Classification::NotAssessed(NotAssessedReason::MissingMarkerCount),
                        Some(count) if count < policy.minimum_billable_quantity =>
                            Classification::NotEligible,
                        Some(_) => Classification::NotAssessed(NotAssessedReason::MissingMarkerRate),
                    },
                }
            }
        }
    }
}

/// Remediation is withheld when this policy has no authoritative S3 price path.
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
/// presenting caller-supplied cents as authoritative prices.
/// Classify one bucket against one check using the policy table row for that
/// check. Verified in place against [`classify`].
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, rates, *policy_for(check)),
))]
pub fn classify(check: CheckId, ev: BucketEvidence, rates: S3Rates) -> Classification {
    classify_with_policy(check, ev, rates, *policy_for(check))
}

/// Apply the table's policy row selected for this check ID. Pricing and
/// classifications are strictly bound to that ID's fixed policy.
#[cfg(inventory_verus)]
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

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == stale_quantities_valid(ev),
))]
fn stale_quantities_valid_exec(ev: BucketEvidence) -> bool {
    opt_nonneg_exec(ev.noncurrent_gib) && opt_nonneg_exec(ev.oldest_noncurrent_age_days)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == marker_quantities_valid(ev),
))]
fn marker_quantities_valid_exec(ev: BucketEvidence) -> bool {
    opt_nonneg_exec(ev.expired_delete_marker_count)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(CheckId::StaleNoncurrentVersions, ev, rates, policy),
))]
fn classify_stale(ev: BucketEvidence, rates: S3Rates, policy: CheckPolicy) -> Classification {
    let age = match ev.oldest_noncurrent_age_days {
        Some(age) => age,
        None => return Classification::NotAssessed(NotAssessedReason::MissingNoncurrentAge),
    };
    if !stale_quantities_valid_exec(ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if ev.noncurrent_gib.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingNoncurrentGib);
    }
    if age < policy.lookback_days
        || ev
            .noncurrent_gib
            .is_none_or(|gib| gib < policy.minimum_billable_quantity)
    {
        return Classification::NotEligible;
    }
    Classification::NotAssessed(NotAssessedReason::MissingStaleRate)
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(CheckId::ExpiredDeleteMarkers, ev, rates, policy),
))]
fn classify_markers(ev: BucketEvidence, rates: S3Rates, policy: CheckPolicy) -> Classification {
    if !marker_quantities_valid_exec(ev) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    match ev.expired_delete_marker_lifecycle_enabled {
        None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
        Some(false) => return Classification::NotEligible,
        Some(true) => {}
    }
    let count = match ev.expired_delete_marker_count {
        Some(count) => count,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMarkerCount),
    };
    if count < policy.minimum_billable_quantity {
        return Classification::NotEligible;
    }
    Classification::NotAssessed(NotAssessedReason::MissingMarkerRate)
}

/// Executable mirror of [`quantities_valid`], one source, verified equal.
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

/// Cleanup guidance for a classification; blocked on protected buckets for the
/// stale check, always named for priced marker cleanup, never for non-priced.
/// Verified in place against [`guidance`].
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

/// Assess one bucket through the public ID-bound boundary. Pricing is derived
/// only by `classify`; every other result is explicitly unpriced.
#[cfg(inventory_verus)]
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
