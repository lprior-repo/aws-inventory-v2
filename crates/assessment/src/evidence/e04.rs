use super::e01::{
    AbsenceDecision, AbsenceEvidence, AbsenceQuery, AbsenceReason, FreshnessWindow,
    classify_absence,
};
use inventory_core::{
    inventory::{
        EpochMillis, MAX_TAG_KEY_CHARS, MAX_TAG_VALUE_CHARS, ResourceKey, ScopeKey, ScopeOutcome,
        TagCoverage, TagObservation, TagSource,
    },
    record::{FieldId, RecordRead, ValueRef},
};
use thiserror::Error;

mod decision;

pub use crate::evidence_types::{FindingStatus, ResourceEligibility};

pub const MAX_INPUT_RESOURCES: usize = 100_000;
pub const MAX_INPUT_EXCLUSIONS: usize = 100_000;
pub const MAX_INPUT_SCOPES: usize = 4_096;
pub const MAX_REASON_COUNTS: usize =
    MAX_INPUT_RESOURCES + 2 * MAX_INPUT_EXCLUSIONS + MAX_INPUT_SCOPES + 14;
pub const MAX_SUPPRESSION_ALLOWANCES: usize = 32;
pub const MAX_TAGS_PER_RESOURCE: usize = 100;
pub const MAX_AGE_WINDOW_MS: u64 = 31_536_000_000;
pub const DEFAULT_MINIMUM_AGE_MS: u64 = 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgePolicy {
    minimum_age_ms: u64,
}

impl AgePolicy {
    pub fn new(minimum_age_ms: u64) -> Result<Self, IntakeError> {
        if minimum_age_ms > MAX_AGE_WINDOW_MS {
            return Err(IntakeError::InvalidAgePolicy);
        }
        Ok(Self { minimum_age_ms })
    }

    #[must_use]
    pub fn minimum_age_ms(self) -> u64 {
        self.minimum_age_ms
    }
}

impl Default for AgePolicy {
    fn default() -> Self {
        Self {
            minimum_age_ms: DEFAULT_MINIMUM_AGE_MS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgeEvidence {
    pub created_at_ms: Option<i64>,
    pub evaluated_at_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoldReason {
    MissingTimestamp,
    InvalidTimestamp,
    ClockBeforeCreation,
    WithinGracePeriod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeDecision {
    Eligible {
        created_at_ms: i64,
        evaluated_at_ms: i64,
    },
    Held {
        reason: HoldReason,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuppressionAllowance<'a> {
    pub tag_key: &'a str,
    pub tag_value: &'a str,
    pub reason: &'a str,
    pub expires_at_ms: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TagEvidence<'a> {
    NotApplicable,
    Unobserved,
    Observed(&'a TagObservation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceInput<'a> {
    pub key: &'a ResourceKey,
    pub eligibility: ResourceEligibility,
    pub age: AgeEvidence,
    pub source_scope: &'a ScopeKey,
    pub tags: TagEvidence<'a>,
    pub absence: Option<&'a AbsenceEvidence<'a>>,
    pub maximum_field_age_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeEvidence<'a> {
    pub scope: &'a ScopeKey,
    pub outcome: ScopeOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding<'a> {
    pub key: &'a ResourceKey,
    pub eligibility: ResourceEligibility,
    pub status: FindingStatus,
    pub source_scope: &'a ScopeKey,
    pub tag_source: Option<TagSource>,
    pub reason: FindingReason<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingReason<'a> {
    None,
    Age(HoldReason),
    Suppression(&'a str),
    SuppressionExpired,
    Scope(ScopeOutcome),
    MissingScope,
    ConflictingScope,
    PartialTags,
    FailedTags,
    UnobservedTags,
    ScopeMismatch,
    Deployment(AbsenceReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExcludedResource<'a> {
    pub key: &'a ResourceKey,
    pub reason: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExclusionFinding<'a> {
    pub key: &'a ResourceKey,
    pub eligibility: ResourceEligibility,
    pub source_scope: &'a ScopeKey,
    pub scope_status: ScopeStatus,
    pub tag_source: Option<TagSource>,
    pub reason: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeStatus {
    Complete,
    Unknown(ScopeOutcome),
    Missing,
    Conflicting,
    Mismatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeFinding<'a> {
    pub scope: &'a ScopeKey,
    pub status: ScopeStatus,
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct IntakePlan<'a> {
        findings: Vec<Finding<'a>> => borrow &[Finding<'a>],
        exclusions: Vec<ExclusionFinding<'a>> => borrow &[ExclusionFinding<'a>],
        scopes: Vec<ScopeFinding<'a>> => borrow &[ScopeFinding<'a>],
        reason_counts: Vec<ReasonCount<'a>> => borrow &[ReasonCount<'a>],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReasonCategory {
    Age,
    Suppression,
    SuppressionExpiry,
    Exclusion,
    TagEvidence,
    Scope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReasonCount<'a> {
    pub category: ReasonCategory,
    pub reason: &'a str,
    pub count: usize,
}

impl<'a> IntakePlan<'a> {
    pub fn reason_count(&self, reason: &str) -> Option<usize> {
        self.reason_counts
            .iter()
            .filter(|entry| entry.reason == reason)
            .map(|entry| entry.count)
            .reduce(usize::saturating_add)
    }

    #[must_use]
    pub fn reason_count_by_category(
        &self,
        category: ReasonCategory,
        reason: &str,
    ) -> Option<usize> {
        self.reason_counts
            .iter()
            .find(|entry| entry.category == category && entry.reason == reason)
            .map(|entry| entry.count)
    }
    #[must_use]
    pub fn finding_for(&self, key: &ResourceKey) -> Option<&Finding<'a>> {
        self.findings
            .binary_search_by(|finding| finding.key.cmp(key))
            .ok()
            .and_then(|index| self.findings.get(index))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum IntakeError {
    #[error("minimum age policy exceeds its supported bound")]
    InvalidAgePolicy,
    #[error("input exceeds a configured resource, exclusion, or scope bound")]
    InputLimit,
    #[error("duplicate resource or exclusion input")]
    DuplicateInput,
    #[error("exclusion names an unselected resource")]
    UnknownExclusion,
    #[error("exclusion reason is empty or too long")]
    InvalidExclusionReason,
    #[error("suppression allowlist is malformed")]
    InvalidSuppression,
    #[error("duplicate suppression tag pair")]
    DuplicateSuppression,
    #[error("suppression allowlist exceeds its configured bound")]
    SuppressionLimit,
    #[error("resource tag evidence does not match the resource or exceeds its bound")]
    InvalidTagEvidence,
    #[error("deployed-subject evidence is missing or exceeds its bound")]
    InvalidDeploymentEvidence,
    #[error("intake-plan allocation failed")]
    Allocation,
}

#[must_use]
pub fn check_age(policy: AgePolicy, evidence: AgeEvidence) -> AgeDecision {
    match (
        decision::classify_age(
            policy.minimum_age_ms,
            evidence.created_at_ms,
            evidence.evaluated_at_ms,
        ),
        evidence.created_at_ms,
    ) {
        (decision::AgeResult::Eligible, Some(created_at_ms)) => AgeDecision::Eligible {
            created_at_ms,
            evaluated_at_ms: evidence.evaluated_at_ms,
        },
        (decision::AgeResult::Eligible, None) | (decision::AgeResult::MissingTimestamp, _) => {
            AgeDecision::Held {
                reason: HoldReason::MissingTimestamp,
            }
        }
        (decision::AgeResult::InvalidTimestamp, _) => AgeDecision::Held {
            reason: HoldReason::InvalidTimestamp,
        },
        (decision::AgeResult::ClockBeforeCreation, _) => AgeDecision::Held {
            reason: HoldReason::ClockBeforeCreation,
        },
        (decision::AgeResult::WithinGracePeriod, _) => AgeDecision::Held {
            reason: HoldReason::WithinGracePeriod,
        },
    }
}

pub fn compile_intake<'a>(
    policy: AgePolicy,
    resources: &[ResourceInput<'a>],
    exclusions: &[ExcludedResource<'a>],
    suppressions: &[SuppressionAllowance<'a>],
    scopes: &[ScopeEvidence<'a>],
) -> Result<IntakePlan<'a>, IntakeError> {
    let (sorted_resources, sorted_exclusions, sorted_scopes) =
        validate_inputs(policy, resources, exclusions, suppressions, scopes)?;
    let scope_findings = collect_scope_findings(&sorted_scopes)?;
    let mut exclusion_findings =
        crate::try_vec_exact(sorted_exclusions.len(), IntakeError::Allocation)?;
    for exclusion in &sorted_exclusions {
        let Some(resource_index) = sorted_resources
            .binary_search_by(|resource| resource.key.cmp(exclusion.key))
            .ok()
        else {
            return Err(IntakeError::UnknownExclusion);
        };
        let Some(resource) = sorted_resources.get(resource_index) else {
            return Err(IntakeError::UnknownExclusion);
        };
        exclusion_findings.push(ExclusionFinding {
            key: exclusion.key,
            eligibility: resource.eligibility,
            source_scope: resource.source_scope,
            scope_status: scope_status(scope_outcome(resource, &scope_findings)),
            tag_source: match resource.tags {
                TagEvidence::Observed(observation) => Some(observation.source()),
                TagEvidence::NotApplicable | TagEvidence::Unobserved => None,
            },
            reason: exclusion.reason,
        });
    }
    let mut findings = crate::try_vec_exact(resources.len(), IntakeError::Allocation)?;
    for resource in sorted_resources {
        if sorted_exclusions
            .binary_search_by(|excluded| excluded.key.cmp(resource.key))
            .is_ok()
        {
            continue;
        }
        let (status, reason) = match scope_outcome(resource, &scope_findings) {
            ScopeResult::Missing => (FindingStatus::Unknown, FindingReason::MissingScope),
            ScopeResult::Conflicting => (FindingStatus::Unknown, FindingReason::ConflictingScope),
            ScopeResult::Mismatch => (FindingStatus::Unknown, FindingReason::ScopeMismatch),
            ScopeResult::Outcome(ScopeOutcome::Complete) => {
                evaluate_resource(policy, resource, suppressions, &sorted_scopes)
            }
            ScopeResult::Outcome(outcome) => {
                (FindingStatus::Unknown, FindingReason::Scope(outcome))
            }
        };
        findings.push(Finding {
            key: resource.key,
            eligibility: resource.eligibility,
            status,
            source_scope: resource.source_scope,
            tag_source: match resource.tags {
                TagEvidence::Observed(observation) => Some(observation.source()),
                TagEvidence::NotApplicable | TagEvidence::Unobserved => None,
            },
            reason,
        });
    }
    let reason_counts = count_reasons(&findings, &exclusion_findings, &scope_findings)?;
    Ok(IntakePlan {
        findings,
        exclusions: exclusion_findings,
        scopes: scope_findings,
        reason_counts,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeResult {
    Missing,
    Conflicting,
    Mismatch,
    Outcome(ScopeOutcome),
}

fn evaluate_resource<'a>(
    policy: AgePolicy,
    resource: &ResourceInput<'a>,
    suppressions: &[SuppressionAllowance<'a>],
    scopes: &[&ScopeEvidence<'a>],
) -> (FindingStatus, FindingReason<'a>) {
    if let AgeDecision::Held { reason } = check_age(policy, resource.age) {
        return (FindingStatus::Held, FindingReason::Age(reason));
    }
    let observation = match resource.tags {
        TagEvidence::NotApplicable => {
            if suppressions.iter().any(|allowance| {
                allowance
                    .expires_at_ms
                    .is_none_or(|expiry| resource.age.evaluated_at_ms < expiry)
            }) {
                return (FindingStatus::Unknown, FindingReason::UnobservedTags);
            }
            return selected_status(resource.eligibility);
        }
        TagEvidence::Unobserved => {
            return (FindingStatus::Unknown, FindingReason::UnobservedTags);
        }
        TagEvidence::Observed(observation) => observation,
    };
    if observation.tags().is_empty()
        && (observation.coverage() == TagCoverage::Complete || resource.absence.is_some())
    {
        return absence_decision(resource, observation, scopes);
    }
    match observation.coverage() {
        TagCoverage::Complete => {
            match matching_suppression(observation, suppressions, resource.age.evaluated_at_ms) {
                SuppressionMatch::Active(reason) => (
                    FindingStatus::Suppressed,
                    FindingReason::Suppression(reason),
                ),
                SuppressionMatch::Expired => (
                    selected_status(resource.eligibility).0,
                    FindingReason::SuppressionExpired,
                ),
                SuppressionMatch::None => selected_status(resource.eligibility),
            }
        }
        TagCoverage::Partial => (FindingStatus::Unknown, FindingReason::PartialTags),
        TagCoverage::Failed => (FindingStatus::Unknown, FindingReason::FailedTags),
        TagCoverage::Unobserved => (FindingStatus::Unknown, FindingReason::UnobservedTags),
    }
}

fn absence_decision<'a>(
    resource: &ResourceInput<'a>,
    observation: &TagObservation,
    scopes: &[&ScopeEvidence<'a>],
) -> (FindingStatus, FindingReason<'a>) {
    match classify_absence(AbsenceQuery {
        eligibility: resource.eligibility,
        resource: resource.key,
        observation,
        expected_scope: resource.source_scope,
        scopes,
        evidence: resource.absence,
        freshness: match FreshnessWindow::new(
            resource.age.evaluated_at_ms,
            resource.maximum_field_age_ms,
        ) {
            Ok(window) => window,
            Err(reason) => return (FindingStatus::Unknown, FindingReason::Deployment(reason)),
        },
    }) {
        AbsenceDecision::Permit => selected_status(resource.eligibility),
        AbsenceDecision::Unknown(reason) => {
            (FindingStatus::Unknown, FindingReason::Deployment(reason))
        }
    }
}

fn selected_status(eligibility: ResourceEligibility) -> (FindingStatus, FindingReason<'static>) {
    let status = match eligibility {
        ResourceEligibility::Eligible => FindingStatus::SelectedEligible,
        ResourceEligibility::Default => FindingStatus::SelectedDefault,
    };
    (status, FindingReason::None)
}

enum SuppressionMatch<'a> {
    None,
    Active(&'a str),
    Expired,
}

fn matching_suppression<'a>(
    observation: &TagObservation,
    suppressions: &[SuppressionAllowance<'a>],
    evaluated_at_ms: i64,
) -> SuppressionMatch<'a> {
    let mut active: Option<&SuppressionAllowance<'a>> = None;
    let mut expired = false;
    for allowance in suppressions {
        let matches = observation
            .tags()
            .binary_search_by(|tag| tag.key().cmp(allowance.tag_key))
            .ok()
            .and_then(|index| observation.tags().get(index))
            .is_some_and(|tag| tag.value() == allowance.tag_value);
        if !matches {
            continue;
        }
        if allowance
            .expires_at_ms
            .is_some_and(|expiry| evaluated_at_ms >= expiry)
        {
            expired = true;
            continue;
        }
        if active.is_none_or(|current| {
            (allowance.tag_key, allowance.tag_value) < (current.tag_key, current.tag_value)
        }) {
            active = Some(allowance);
        }
    }
    match active {
        Some(allowance) => SuppressionMatch::Active(allowance.reason),
        None if expired => SuppressionMatch::Expired,
        None => SuppressionMatch::None,
    }
}

fn scope_outcome(resource: &ResourceInput<'_>, evidence: &[ScopeFinding<'_>]) -> ScopeResult {
    let scope = resource.source_scope;
    if scope.account() != &resource.key.account || scope.region() != &resource.key.region {
        return ScopeResult::Mismatch;
    }
    let Some(finding) = evidence
        .binary_search_by(|finding| finding.scope.cmp(scope))
        .ok()
        .and_then(|index| evidence.get(index))
    else {
        return ScopeResult::Missing;
    };
    match finding.status {
        ScopeStatus::Complete => ScopeResult::Outcome(ScopeOutcome::Complete),
        ScopeStatus::Unknown(outcome) => ScopeResult::Outcome(outcome),
        ScopeStatus::Conflicting => ScopeResult::Conflicting,
        ScopeStatus::Missing => ScopeResult::Missing,
        ScopeStatus::Mismatch => ScopeResult::Mismatch,
    }
}

fn scope_status(result: ScopeResult) -> ScopeStatus {
    match result {
        ScopeResult::Missing => ScopeStatus::Missing,
        ScopeResult::Conflicting => ScopeStatus::Conflicting,
        ScopeResult::Mismatch => ScopeStatus::Mismatch,
        ScopeResult::Outcome(ScopeOutcome::Complete) => ScopeStatus::Complete,
        ScopeResult::Outcome(outcome) => ScopeStatus::Unknown(outcome),
    }
}

fn collect_scope_findings<'a>(
    evidence: &[&ScopeEvidence<'a>],
) -> Result<Vec<ScopeFinding<'a>>, IntakeError> {
    let mut findings = crate::try_vec_exact(evidence.len(), IntakeError::Allocation)?;
    for group in evidence.chunk_by(|left, right| left.scope == right.scope) {
        let Some((entry, rest)) = group.split_first() else {
            continue;
        };
        let outcome = entry.outcome;
        let conflicting = rest.iter().any(|next| next.outcome != outcome);
        let status = if conflicting {
            ScopeStatus::Conflicting
        } else {
            scope_outcome_status(outcome)
        };
        findings.push(ScopeFinding {
            scope: entry.scope,
            status,
        });
    }
    Ok(findings)
}

fn scope_outcome_status(outcome: ScopeOutcome) -> ScopeStatus {
    if outcome == ScopeOutcome::Complete {
        return ScopeStatus::Complete;
    }
    ScopeStatus::Unknown(outcome)
}

fn absence_reason_category(reason: AbsenceReason) -> ReasonCategory {
    match reason {
        AbsenceReason::ScopeMismatch
        | AbsenceReason::MissingScope
        | AbsenceReason::MissingScopeObservation
        | AbsenceReason::UnboundObservation
        | AbsenceReason::SweepMismatch
        | AbsenceReason::ConflictingScope
        | AbsenceReason::IncompleteScope(_) => ReasonCategory::Scope,
        AbsenceReason::IneligibleSubject
        | AbsenceReason::MissingDeployment
        | AbsenceReason::SubjectMismatch
        | AbsenceReason::ExcludedSubject
        | AbsenceReason::UnknownDeployment
        | AbsenceReason::DeploymentMismatch
        | AbsenceReason::MissingFieldSource
        | AbsenceReason::ConflictingFieldSources
        | AbsenceReason::FieldMismatch
        | AbsenceReason::UnrelatedFieldSource
        | AbsenceReason::TooManyFieldSources
        | AbsenceReason::ObservationMismatch
        | AbsenceReason::ItemPresent
        | AbsenceReason::PartialField
        | AbsenceReason::FailedField
        | AbsenceReason::UnobservedField
        | AbsenceReason::StaleField
        | AbsenceReason::InvalidTime => ReasonCategory::TagEvidence,
    }
}
fn absence_reason_label(reason: AbsenceReason) -> &'static str {
    match reason {
        AbsenceReason::IneligibleSubject => "absence_subject_ineligible",
        AbsenceReason::MissingDeployment => "absence_deployment_missing",
        AbsenceReason::SubjectMismatch => "absence_subject_mismatch",
        AbsenceReason::ExcludedSubject => "absence_subject_excluded",
        AbsenceReason::UnknownDeployment => "absence_deployment_unknown",
        AbsenceReason::DeploymentMismatch => "absence_deployment_mismatch",
        AbsenceReason::MissingFieldSource => "absence_field_source_missing",
        AbsenceReason::ConflictingFieldSources => "absence_field_source_conflict",
        AbsenceReason::FieldMismatch => "absence_field_mismatch",
        AbsenceReason::UnboundObservation => "absence_provenance_unbound",
        AbsenceReason::SweepMismatch => "absence_sweep_mismatch",
        AbsenceReason::UnrelatedFieldSource => "absence_field_source_unrelated",
        AbsenceReason::TooManyFieldSources => "absence_field_source_limit",
        AbsenceReason::ObservationMismatch => "absence_observation_mismatch",
        AbsenceReason::ScopeMismatch => "scope_mismatch",
        AbsenceReason::MissingScope => "scope_missing",
        AbsenceReason::MissingScopeObservation => "scope_observation_missing",
        AbsenceReason::ConflictingScope => "scope_conflict",
        AbsenceReason::IncompleteScope(ScopeOutcome::Complete) => "scope_complete",
        AbsenceReason::IncompleteScope(ScopeOutcome::Partial) => "scope_partial",
        AbsenceReason::IncompleteScope(ScopeOutcome::Inaccessible) => "scope_inaccessible",
        AbsenceReason::IncompleteScope(ScopeOutcome::Unsupported) => "scope_unsupported",
        AbsenceReason::IncompleteScope(ScopeOutcome::Failed) => "scope_failed",
        AbsenceReason::IncompleteScope(ScopeOutcome::Unobserved) => "scope_unobserved",
        AbsenceReason::ItemPresent => "absence_item_present",
        AbsenceReason::PartialField => "absence_field_partial",
        AbsenceReason::FailedField => "absence_field_failed",
        AbsenceReason::UnobservedField => "absence_field_unobserved",
        AbsenceReason::StaleField => "absence_field_stale",
        AbsenceReason::InvalidTime => "absence_time_invalid",
    }
}
fn count_reasons<'a>(
    findings: &[Finding<'a>],
    exclusions: &[ExclusionFinding<'a>],
    scopes: &[ScopeFinding<'a>],
) -> Result<Vec<ReasonCount<'a>>, IntakeError> {
    let capacity = findings
        .len()
        .checked_add(
            exclusions
                .len()
                .checked_mul(2)
                .ok_or(IntakeError::InputLimit)?,
        )
        .and_then(|count| count.checked_add(scopes.len()))
        .ok_or(IntakeError::InputLimit)?
        .min(MAX_REASON_COUNTS);
    let mut counts = crate::try_vec_exact(capacity, IntakeError::Allocation)?;
    append_finding_reasons(&mut counts, findings);
    append_exclusion_reasons(&mut counts, exclusions);
    append_scope_reasons(&mut counts, scopes);
    Ok(merge_reason_counts(counts))
}

fn append_finding_reasons<'a>(counts: &mut Vec<ReasonCount<'a>>, findings: &[Finding<'a>]) {
    for finding in findings {
        if let Some((category, reason)) = finding_reason_count(finding.reason) {
            counts.push(ReasonCount {
                category,
                reason,
                count: 1,
            });
        }
    }
}

fn finding_reason_count<'a>(reason: FindingReason<'a>) -> Option<(ReasonCategory, &'a str)> {
    match reason {
        FindingReason::None | FindingReason::Scope(_) | FindingReason::ConflictingScope => None,
        FindingReason::Age(HoldReason::MissingTimestamp) => {
            Some((ReasonCategory::Age, "missing_timestamp"))
        }
        FindingReason::Age(HoldReason::InvalidTimestamp) => {
            Some((ReasonCategory::Age, "invalid_timestamp"))
        }
        FindingReason::Age(HoldReason::ClockBeforeCreation) => {
            Some((ReasonCategory::Age, "clock_before_creation"))
        }
        FindingReason::Age(HoldReason::WithinGracePeriod) => {
            Some((ReasonCategory::Age, "within_grace_period"))
        }
        FindingReason::Suppression(reason) => Some((ReasonCategory::Suppression, reason)),
        FindingReason::SuppressionExpired => {
            Some((ReasonCategory::SuppressionExpiry, "suppression_expired"))
        }
        FindingReason::MissingScope => Some((ReasonCategory::Scope, "scope_missing")),
        FindingReason::PartialTags => {
            Some((ReasonCategory::TagEvidence, "tag_evidence_incomplete"))
        }
        FindingReason::FailedTags => Some((ReasonCategory::TagEvidence, "tag_evidence_failed")),
        FindingReason::UnobservedTags => {
            Some((ReasonCategory::TagEvidence, "tag_evidence_unobserved"))
        }
        FindingReason::ScopeMismatch => Some((ReasonCategory::Scope, "scope_mismatch")),
        FindingReason::Deployment(reason) => Some((
            absence_reason_category(reason),
            absence_reason_label(reason),
        )),
    }
}

fn append_exclusion_reasons<'a>(
    counts: &mut Vec<ReasonCount<'a>>,
    exclusions: &[ExclusionFinding<'a>],
) {
    for exclusion in exclusions {
        counts.push(ReasonCount {
            category: ReasonCategory::Exclusion,
            reason: exclusion.reason,
            count: 1,
        });
        if let Some(reason) = exclusion_scope_reason(exclusion.scope_status) {
            counts.push(ReasonCount {
                category: ReasonCategory::Scope,
                reason,
                count: 1,
            });
        }
    }
}

fn append_scope_reasons<'a>(counts: &mut Vec<ReasonCount<'a>>, scopes: &[ScopeFinding<'a>]) {
    for scope in scopes {
        if let Some(reason) = scope_reason(scope.status) {
            counts.push(ReasonCount {
                category: ReasonCategory::Scope,
                reason,
                count: 1,
            });
        }
    }
}

fn scope_reason(status: ScopeStatus) -> Option<&'static str> {
    match status {
        ScopeStatus::Complete
        | ScopeStatus::Missing
        | ScopeStatus::Mismatch
        | ScopeStatus::Unknown(ScopeOutcome::Complete) => None,
        ScopeStatus::Unknown(ScopeOutcome::Partial) => Some("scope_partial"),
        ScopeStatus::Unknown(ScopeOutcome::Inaccessible) => Some("scope_inaccessible"),
        ScopeStatus::Unknown(ScopeOutcome::Unsupported) => Some("scope_unsupported"),
        ScopeStatus::Unknown(ScopeOutcome::Failed) => Some("scope_failed"),
        ScopeStatus::Unknown(ScopeOutcome::Unobserved) => Some("scope_unobserved"),
        ScopeStatus::Conflicting => Some("scope_conflicting"),
    }
}

fn merge_reason_counts<'a>(mut counts: Vec<ReasonCount<'a>>) -> Vec<ReasonCount<'a>> {
    counts.sort_unstable_by(|left, right| {
        (left.category, left.reason).cmp(&(right.category, right.reason))
    });
    counts.dedup_by(|next, previous| {
        if next.category != previous.category || next.reason != previous.reason {
            return false;
        }
        previous.count = previous.count.saturating_add(next.count);
        true
    });
    counts
}

fn exclusion_scope_reason(status: ScopeStatus) -> Option<&'static str> {
    match status {
        ScopeStatus::Missing => Some("scope_missing"),
        ScopeStatus::Mismatch => Some("scope_mismatch"),
        ScopeStatus::Complete | ScopeStatus::Unknown(_) | ScopeStatus::Conflicting => None,
    }
}

type OrderedInputs<'s, 'a> = (
    Vec<&'s ResourceInput<'a>>,
    Vec<&'s ExcludedResource<'a>>,
    Vec<&'s ScopeEvidence<'a>>,
);

fn validate_inputs<'s, 'a>(
    policy: AgePolicy,
    resources: &'s [ResourceInput<'a>],
    exclusions: &'s [ExcludedResource<'a>],
    suppressions: &[SuppressionAllowance<'_>],
    scopes: &'s [ScopeEvidence<'a>],
) -> Result<OrderedInputs<'s, 'a>, IntakeError> {
    if policy.minimum_age_ms > MAX_AGE_WINDOW_MS
        || resources.len() > MAX_INPUT_RESOURCES
        || exclusions.len() > MAX_INPUT_EXCLUSIONS
        || scopes.len() > MAX_INPUT_SCOPES
    {
        return Err(IntakeError::InputLimit);
    }
    if suppressions.len() > MAX_SUPPRESSION_ALLOWANCES {
        return Err(IntakeError::SuppressionLimit);
    }
    let sorted_resources = validate_resources(resources)?;
    let sorted_exclusions = validate_exclusions(exclusions, &sorted_resources)?;
    validate_suppressions(suppressions)?;
    let mut sorted_scopes: Vec<&ScopeEvidence<'_>> =
        crate::try_vec_exact(scopes.len(), IntakeError::Allocation)?;
    sorted_scopes.extend(scopes.iter());
    sorted_scopes.sort_unstable_by(|left, right| left.scope.cmp(right.scope));
    Ok((sorted_resources, sorted_exclusions, sorted_scopes))
}

fn validate_resources<'s, 'a>(
    resources: &'s [ResourceInput<'a>],
) -> Result<Vec<&'s ResourceInput<'a>>, IntakeError> {
    let mut sorted: Vec<&'s ResourceInput<'a>> =
        crate::try_vec_exact(resources.len(), IntakeError::Allocation)?;
    sorted.extend(resources.iter());
    sorted.sort_unstable_by(|left, right| left.key.cmp(right.key));
    if sorted
        .array_windows::<2>()
        .any(|[left, right]| left.key == right.key)
    {
        return Err(IntakeError::DuplicateInput);
    }
    for resource in resources {
        if resource
            .absence
            .is_some_and(|absence| absence.field_sources.len() > super::e01::MAX_FIELD_SOURCES)
        {
            return Err(IntakeError::InvalidDeploymentEvidence);
        }
        if let TagEvidence::Observed(tags) = resource.tags
            && (tags.resource() != resource.key || tags.tags().len() > MAX_TAGS_PER_RESOURCE)
        {
            return Err(IntakeError::InvalidTagEvidence);
        }
    }
    Ok(sorted)
}

fn validate_exclusions<'s, 'a>(
    exclusions: &'s [ExcludedResource<'a>],
    resources: &[&ResourceInput<'a>],
) -> Result<Vec<&'s ExcludedResource<'a>>, IntakeError> {
    let mut sorted: Vec<&'s ExcludedResource<'a>> =
        crate::try_vec_exact(exclusions.len(), IntakeError::Allocation)?;
    sorted.extend(exclusions.iter());
    sorted.sort_unstable_by(|left, right| left.key.cmp(right.key));
    if sorted
        .array_windows::<2>()
        .any(|[left, right]| left.key == right.key)
    {
        return Err(IntakeError::DuplicateInput);
    }
    for excluded in exclusions {
        if excluded.reason.is_empty() || excluded.reason.len() > 256 {
            return Err(IntakeError::InvalidExclusionReason);
        }
        if resources
            .binary_search_by(|resource| resource.key.cmp(excluded.key))
            .is_err()
        {
            return Err(IntakeError::UnknownExclusion);
        }
    }
    Ok(sorted)
}

fn validate_suppressions(suppressions: &[SuppressionAllowance<'_>]) -> Result<(), IntakeError> {
    for (index, allowance) in suppressions.iter().enumerate() {
        if invalid_suppression(allowance) {
            return Err(IntakeError::InvalidSuppression);
        }
        if suppressions.iter().take(index).any(|previous| {
            previous.tag_key == allowance.tag_key && previous.tag_value == allowance.tag_value
        }) {
            return Err(IntakeError::DuplicateSuppression);
        }
    }
    Ok(())
}

fn invalid_suppression(allowance: &SuppressionAllowance<'_>) -> bool {
    allowance.tag_key.is_empty()
        || allowance
            .tag_key
            .chars()
            .take(MAX_TAG_KEY_CHARS + 1)
            .count()
            > MAX_TAG_KEY_CHARS
        || allowance
            .tag_value
            .chars()
            .take(MAX_TAG_VALUE_CHARS + 1)
            .count()
            > MAX_TAG_VALUE_CHARS
        || allowance.reason.is_empty()
        || allowance.reason.len() > 256
        || allowance.tag_key.chars().any(char::is_control)
        || allowance.tag_value.contains('\0')
        || allowance.expires_at_ms.is_some_and(|expiry| expiry < 0)
}

pub fn read_creation_time(
    record: &impl RecordRead,
    field: FieldId,
) -> Result<Option<EpochMillis>, IntakeError> {
    let root = record.root();
    let Some(value) = root
        .get_field(field)
        .map_err(|_| IntakeError::InvalidTagEvidence)?
    else {
        return Ok(None);
    };
    let ValueRef::Time(timestamp) = value else {
        return Ok(None);
    };
    if timestamp.seconds() < 0 {
        return Err(IntakeError::InvalidTagEvidence);
    }
    let next_value = timestamp
        .seconds()
        .checked_mul(1_000)
        .and_then(|ms| ms.checked_add(i64::from(timestamp.nanoseconds().div_ceil(1_000_000))))
        .ok_or(IntakeError::InvalidTagEvidence)?;
    EpochMillis::new(next_value)
        .map(Some)
        .map_err(|_| IntakeError::InvalidTagEvidence)
}
