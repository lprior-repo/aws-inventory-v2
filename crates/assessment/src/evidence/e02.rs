#[cfg(inventory_verus)]
use vstd::prelude::*;

use inventory_core::{
    inventory::{Kind, Region, ResourceKey, ScopeKey, ScopeOutcome},
    record::FieldId,
};
use thiserror::Error;

mod decision;

pub use decision::BulkEvidenceState;

pub const MAX_RULES: usize = 256;
pub const MAX_RULE_ID_BYTES: usize = 256;
pub const MAX_FIELDS: usize = 4096;
pub const MAX_OPERATIONS: usize = 4096;
pub const MAX_RESOURCES: usize = 100_000;
pub const MAX_SCOPE_EVIDENCE: usize = 4096;
pub const MAX_BULK_FIELDS: usize = 100_000;
pub const MAX_DETAIL_NEEDS: usize = 100_000;
pub const MAX_FIELD_REQUIREMENTS: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceEligibility {
    Eligible,
    Default,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkFieldStatus {
    Verified,
    Partial,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectedResource<'a> {
    pub key: &'a ResourceKey,
    pub eligibility: ResourceEligibility,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FieldRequirement {
    pub kind: Kind,
    pub field: FieldId,
}

impl FieldRequirement {
    #[must_use]
    pub const fn new(kind: Kind, field: FieldId) -> Self {
        Self { kind, field }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BulkField<'a> {
    pub resource: &'a ResourceKey,
    pub field: FieldId,
    pub status: BulkFieldStatus,
    pub source_scope: &'a ScopeKey,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeEvidence<'a> {
    pub scope: &'a ScopeKey,
    pub outcome: ScopeOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BulkConflictReason {
    ConflictingStatuses,
    ConflictingScopeEvidence,
    ConflictingStatusesAndScopeEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BulkFieldAssessment<'a> {
    pub resource: &'a ResourceKey,
    pub field: FieldId,
    pub state: BulkEvidenceState,
    pub source_scope: &'a ScopeKey,
    pub source_evidence: Option<&'a ScopeEvidence<'a>>,
    pub conflicting_source_evidence: bool,
    pub conflict_reason: Option<BulkConflictReason>,
    pub conflicting_evidence: Vec<&'a BulkField<'a>>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldCoverageAssessment<'a> {
    pub resource: &'a ResourceKey,
    pub field: FieldId,
    pub state: BulkEvidenceState,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailNeed<'a> {
    pub rule_id: &'a str,
    pub resource: &'a ResourceKey,
    pub field: FieldId,
    pub operation: &'a ScopeKey,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleRequirements<'a> {
    pub rule_id: &'a str,
    pub fields: &'a [FieldRequirement],
    pub operations: &'a [ScopeKey],
    pub details: &'a [DetailNeed<'a>],
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    Partial,
    Unsupported,
    Inaccessible,
    Failed,
    Unobserved,
    ConflictingScopeEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeState<'a> {
    Pending,
    Verified,
    Unknown {
        reason: UnknownReason,
        source: &'a ScopeKey,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeAssessment<'a> {
    pub scope: &'a ScopeKey,
    pub state: ScopeState<'a>,
    pub outcome: Option<ScopeOutcome>,
    pub evidence: Option<&'a ScopeEvidence<'a>>,
    pub conflicting_evidence: Option<&'a ScopeEvidence<'a>>,
    pub conflicting_observations: Vec<&'a ScopeEvidence<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TargetedRequest<'a> {
    pub resource: &'a ResourceKey,
    pub field: FieldId,
    pub operation: &'a ScopeKey,
    pub source_rules: Vec<&'a str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublicationState {
    Ready,
    Pending,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub struct EvidenceRequestPlan<'a> {
    pub fields: Vec<FieldRequirement>,
    pub operations: Vec<&'a ScopeKey>,
    pub resources: &'a [SelectedResource<'a>],
    pub bulk_fields: Vec<BulkFieldAssessment<'a>>,
    pub field_coverage: Vec<FieldCoverageAssessment<'a>>,
    pub scopes: Vec<ScopeAssessment<'a>>,
    pub targeted: Vec<TargetedRequest<'a>>,
    pub publication: PublicationState,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum PlanError {
    #[error("{kind} input exceeds limit {limit}")]
    Limit { kind: &'static str, limit: usize },
    #[error("request planning allocation failed")]
    Allocation,
    #[error("detail input refers to a resource outside the selected inventory")]
    UnselectedResource,
    #[error("detail input refers to a field not required by any selected rule")]
    UnrequiredField,
    #[error("detail input refers to an operation not requested by any selected rule")]
    UnrequestedOperation,
    #[error("bulk evidence refers to a resource outside the selected inventory")]
    UnselectedBulkResource,
    #[error("bulk evidence refers to a field not required by any selected rule")]
    UnrequiredBulkField,
    #[error("bulk evidence refers to an operation not requested by any selected rule")]
    UnrequestedBulkOperation,
    #[error("detail input pairs a resource with an incompatible operation scope")]
    IncompatibleDetailScope,
    #[error("bulk evidence pairs a resource with an incompatible source scope")]
    IncompatibleBulkScope,
    #[error("scope evidence refers to an operation not requested by any selected rule")]
    UnrequestedScopeEvidence,
    #[error("selected rule identity is empty or exceeds its byte limit")]
    InvalidRuleId,
    #[error("detail input names a different rule than its requirements")]
    DetailRuleMismatch,
}

map_failure!(std::collections::TryReserveError => PlanError::Allocation);

pub trait OperationKinds {
    fn supports(&self, scope: &ScopeKey, kind: &Kind) -> bool;
}

impl OperationKinds for inventory_core::catalog::runtime::RuntimeCatalog<'_> {
    fn supports(&self, scope: &ScopeKey, kind: &Kind) -> bool {
        let Some(plan) = self.lookup(scope.service().as_str(), scope.operation().as_str()) else {
            return false;
        };
        let branch = if plan.branches().is_empty() {
            if scope.branch().is_some() {
                return false;
            }
            None
        } else {
            let Some(name) = scope.branch() else {
                return false;
            };
            let Some(branch) = plan
                .branches()
                .iter()
                .find(|branch| branch.discriminator == name)
            else {
                return false;
            };
            Some(branch)
        };
        plan.effective_emission(branch) == inventory_core::catalog::runtime::Emission::EmitMetadata
            && plan
                .resource_emissions()
                .iter()
                .any(|emission| emission.emits_kind(kind))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> forall |rule_index: int, field_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= field_index < rules@[rule_index].fields@.len()
        ==> exists |output_index: int|
            0 <= output_index < result.unwrap().fields@.len()
            && result.unwrap().fields@[output_index] == rules@[rule_index].fields@[field_index],
    result.is_ok() ==> forall |output_index: int|
        0 <= output_index < result.unwrap().fields@.len()
        ==> exists |rule_index: int, field_index: int|
            0 <= rule_index < rules@.len()
            && 0 <= field_index < rules@[rule_index].fields@.len()
            && result.unwrap().fields@[output_index] == rules@[rule_index].fields@[field_index],
    result.is_ok() ==> forall |left: int, right: int|
        0 <= left < right < result.unwrap().fields@.len()
        ==> result.unwrap().fields@[left] != result.unwrap().fields@[right],
    result.is_ok() ==> forall |rule_index: int, operation_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= operation_index < rules@[rule_index].operations@.len()
        ==> exists |output_index: int|
            0 <= output_index < result.unwrap().operations@.len()
            && result.unwrap().operations@[output_index]
                == &rules@[rule_index].operations@[operation_index],
    result.is_ok() ==> forall |output_index: int|
        0 <= output_index < result.unwrap().operations@.len()
        ==> exists |rule_index: int, operation_index: int|
            0 <= rule_index < rules@.len()
            && 0 <= operation_index < rules@[rule_index].operations@.len()
            && result.unwrap().operations@[output_index]
                == &rules@[rule_index].operations@[operation_index],
    result.is_ok() ==> forall |left: int, right: int|
        0 <= left < right < result.unwrap().operations@.len()
        ==> result.unwrap().operations@[left] != result.unwrap().operations@[right],
    result.is_ok() ==> forall |rule_index: int, detail_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= detail_index < rules@[rule_index].details@.len()
        ==> exists |scope_index: int|
            0 <= scope_index < result.unwrap().scopes@.len()
            && result.unwrap().scopes@[scope_index].scope
                == rules@[rule_index].details@[detail_index].operation,
    result.is_ok() ==> forall |rule_index: int, operation_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= operation_index < rules@[rule_index].operations@.len()
        ==> exists |scope_index: int|
            0 <= scope_index < result.unwrap().scopes@.len()
            && result.unwrap().scopes@[scope_index].scope
                == &rules@[rule_index].operations@[operation_index],
    result.is_ok() ==> forall |evidence_index: int|
        0 <= evidence_index < scope_evidence@.len()
        ==> exists |rule_index: int, operation_index: int|
                0 <= rule_index < rules@.len()
                && 0 <= operation_index < rules@[rule_index].operations@.len()
                && scope_evidence@[evidence_index].scope
                    == &rules@[rule_index].operations@[operation_index]
            || exists |rule_index: int, detail_index: int|
                0 <= rule_index < rules@.len()
                && 0 <= detail_index < rules@[rule_index].details@.len()
                && scope_evidence@[evidence_index].scope
                    == rules@[rule_index].details@[detail_index].operation,
    result.is_ok() ==> forall |rule_index: int, detail_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= detail_index < rules@[rule_index].details@.len()
        ==> exists |resource_index: int|
            0 <= resource_index < resources@.len()
            && resources@[resource_index].key
                == rules@[rule_index].details@[detail_index].resource,
    result.is_ok() ==> forall |rule_index: int, detail_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= detail_index < rules@[rule_index].details@.len()
        ==> rules@[rule_index].details@[detail_index].rule_id
            == rules@[rule_index].rule_id,
    result.is_ok() ==> forall |rule_index: int, detail_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= detail_index < rules@[rule_index].details@.len()
        ==> exists |field_index: int|
            0 <= field_index < rules@[rule_index].fields@.len()
            && rules@[rule_index].fields@[field_index].kind
                == rules@[rule_index].details@[detail_index].resource.kind
            && rules@[rule_index].fields@[field_index].field
                == rules@[rule_index].details@[detail_index].field,
    result.is_ok() ==> forall |bulk_index: int|
        0 <= bulk_index < bulk_fields@.len()
        ==> exists |resource_index: int|
            0 <= resource_index < resources@.len()
            && resources@[resource_index].key == bulk_fields@[bulk_index].resource,
    result.is_ok() ==> forall |bulk_index: int|
        0 <= bulk_index < bulk_fields@.len()
        ==> exists |rule_index: int, field_index: int|
            0 <= rule_index < rules@.len()
            && 0 <= field_index < rules@[rule_index].fields@.len()
            && rules@[rule_index].fields@[field_index].kind
                == bulk_fields@[bulk_index].resource.kind
            && rules@[rule_index].fields@[field_index].field
                == bulk_fields@[bulk_index].field,
    result.is_ok() ==> forall |bulk_index: int|
        0 <= bulk_index < bulk_fields@.len()
        ==> exists |rule_index: int, operation_index: int|
                0 <= rule_index < rules@.len()
                && 0 <= operation_index < rules@[rule_index].operations@.len()
                && bulk_fields@[bulk_index].source_scope
                    == &rules@[rule_index].operations@[operation_index]
            || exists |rule_index: int, detail_index: int|
                0 <= rule_index < rules@.len()
                && 0 <= detail_index < rules@[rule_index].details@.len()
                && bulk_fields@[bulk_index].source_scope
                    == rules@[rule_index].details@[detail_index].operation,
    result.is_ok() ==> forall |scope_index: int|
        0 <= scope_index < result.unwrap().scopes@.len()
        ==> exists |rule_index: int, operation_index: int|
                0 <= rule_index < rules@.len()
                && 0 <= operation_index < rules@[rule_index].operations@.len()
                && result.unwrap().scopes@[scope_index].scope
                    == &rules@[rule_index].operations@[operation_index]
            || exists |rule_index: int, detail_index: int|
                0 <= rule_index < rules@.len()
                && 0 <= detail_index < rules@[rule_index].details@.len()
                && result.unwrap().scopes@[scope_index].scope
                    == rules@[rule_index].details@[detail_index].operation,
    result.is_ok() ==> forall |left: int, right: int|
        0 <= left < right < result.unwrap().scopes@.len()
        ==> result.unwrap().scopes@[left].scope != result.unwrap().scopes@[right].scope,
    result.is_ok() ==> result.unwrap().publication == PublicationState::Ready
        ==> result.unwrap().targeted@.len() == 0,
    result.is_ok() ==> result.unwrap().publication == PublicationState::Ready
        ==> forall |coverage_index: int|
            0 <= coverage_index < result.unwrap().field_coverage@.len()
            ==> result.unwrap().field_coverage@[coverage_index].state
                == BulkEvidenceState::Verified,
    result.is_ok() ==> forall |coverage_index: int|
        0 <= coverage_index < result.unwrap().field_coverage@.len()
        ==> exists |resource_index: int, field_index: int|
            0 <= resource_index < resources@.len()
            && resources@[resource_index].eligibility == ResourceEligibility::Eligible
            && result.unwrap().field_coverage@[coverage_index].resource
                == resources@[resource_index].key
            && 0 <= field_index < result.unwrap().fields@.len()
            && result.unwrap().fields@[field_index].kind
                == resources@[resource_index].key.kind
            && result.unwrap().fields@[field_index].field
                == result.unwrap().field_coverage@[coverage_index].field,
    result.is_ok() ==> forall |left: int, right: int|
        0 <= left < right < result.unwrap().field_coverage@.len()
        ==> result.unwrap().field_coverage@[left].resource
                != result.unwrap().field_coverage@[right].resource
            || result.unwrap().field_coverage@[left].field
                != result.unwrap().field_coverage@[right].field,
    result.is_ok() ==> forall |coverage_index: int|
        0 <= coverage_index < result.unwrap().field_coverage@.len()
        && result.unwrap().field_coverage@[coverage_index].state == BulkEvidenceState::Verified
        ==> exists |bulk_index: int|
            0 <= bulk_index < result.unwrap().bulk_fields@.len()
            && result.unwrap().bulk_fields@[bulk_index].resource
                == result.unwrap().field_coverage@[coverage_index].resource
            && result.unwrap().bulk_fields@[bulk_index].field
                == result.unwrap().field_coverage@[coverage_index].field
            && result.unwrap().bulk_fields@[bulk_index].state == BulkEvidenceState::Verified,
    result.is_ok() ==> result.unwrap().publication == PublicationState::Ready
        ==> forall |rule_index: int, operation_index: int|
            0 <= rule_index < rules@.len()
            && 0 <= operation_index < rules@[rule_index].operations@.len()
            ==> exists |scope_index: int|
                0 <= scope_index < result.unwrap().scopes@.len()
                && result.unwrap().scopes@[scope_index].scope
                    == &rules@[rule_index].operations@[operation_index]
                && result.unwrap().scopes@[scope_index].state == ScopeState::Verified,
    result.is_ok()
        && (forall |rule_index: int, operation_index: int|
            0 <= rule_index < rules@.len()
            && 0 <= operation_index < rules@[rule_index].operations@.len()
            ==> exists |scope_index: int|
                0 <= scope_index < result.unwrap().scopes@.len()
                && result.unwrap().scopes@[scope_index].scope
                    == &rules@[rule_index].operations@[operation_index]
                && result.unwrap().scopes@[scope_index].state == ScopeState::Verified)
        && (forall |coverage_index: int|
            0 <= coverage_index < result.unwrap().field_coverage@.len()
            ==> result.unwrap().field_coverage@[coverage_index].state
                == BulkEvidenceState::Verified)
        && result.unwrap().targeted@.len() == 0
        ==> result.unwrap().publication == PublicationState::Ready,
    result.is_ok() ==> forall |target_index: int|
        0 <= target_index < result.unwrap().targeted@.len()
        ==> exists |rule_index: int, detail_index: int|
            0 <= rule_index < rules@.len()
            && 0 <= detail_index < rules@[rule_index].details@.len()
            && rules@[rule_index].details@[detail_index].resource
                == result.unwrap().targeted@[target_index].resource
            && rules@[rule_index].details@[detail_index].field
                == result.unwrap().targeted@[target_index].field
            && rules@[rule_index].details@[detail_index].operation
                == result.unwrap().targeted@[target_index].operation,
    result.is_ok() ==> forall |target_index: int|
        0 <= target_index < result.unwrap().targeted@.len()
        ==> exists |coverage_index: int|
            0 <= coverage_index < result.unwrap().field_coverage@.len()
            && result.unwrap().field_coverage@[coverage_index].resource
                == result.unwrap().targeted@[target_index].resource
            && result.unwrap().field_coverage@[coverage_index].field
                == result.unwrap().targeted@[target_index].field
            && result.unwrap().field_coverage@[coverage_index].state
                != BulkEvidenceState::Verified,
    result.is_ok() ==> forall |scope_index: int, rule_index: int, operation_index: int|
        0 <= scope_index < scope_evidence@.len()
        && scope_evidence@[scope_index].outcome == ScopeOutcome::Unsupported
        && 0 <= rule_index < rules@.len()
        && 0 <= operation_index < rules@[rule_index].operations@.len()
        && scope_evidence@[scope_index].scope == &rules@[rule_index].operations@[operation_index]
        ==> exists |assessment_index: int|
            0 <= assessment_index < result.unwrap().scopes@.len()
            && result.unwrap().scopes@[assessment_index].scope
                == &rules@[rule_index].operations@[operation_index]
            && (match result.unwrap().scopes@[assessment_index].state {
                ScopeState::Unknown { reason: UnknownReason::Unsupported, source } =>
                    source == &rules@[rule_index].operations@[operation_index],
                _ => false,
            })
            && result.unwrap().publication == PublicationState::Unknown
    , result.is_ok() ==> forall |bulk_index: int|
        0 <= bulk_index < bulk_fields@.len()
        && bulk_fields@[bulk_index].status == BulkFieldStatus::Verified
        && exists |scope_index: int|
            0 <= scope_index < scope_evidence@.len()
            && scope_evidence@[scope_index].scope == bulk_fields@[bulk_index].source_scope
            && scope_evidence@[scope_index].outcome == ScopeOutcome::Complete
        && (forall |other_bulk_index: int|
            0 <= other_bulk_index < bulk_fields@.len()
            && bulk_fields@[other_bulk_index].resource
                == bulk_fields@[bulk_index].resource
            && bulk_fields@[other_bulk_index].field == bulk_fields@[bulk_index].field
            && bulk_fields@[other_bulk_index].source_scope
                == bulk_fields@[bulk_index].source_scope
            ==> bulk_fields@[other_bulk_index].status
                == bulk_fields@[bulk_index].status)
        && (forall |scope_index: int|
            0 <= scope_index < scope_evidence@.len()
            && scope_evidence@[scope_index].scope
                == bulk_fields@[bulk_index].source_scope
            ==> scope_evidence@[scope_index].outcome == ScopeOutcome::Complete)
        ==> exists |assessment_index: int|
            0 <= assessment_index < result.unwrap().bulk_fields@.len()
            && result.unwrap().bulk_fields@[assessment_index].resource
                == bulk_fields@[bulk_index].resource
            && result.unwrap().bulk_fields@[assessment_index].field
                == bulk_fields@[bulk_index].field
            && result.unwrap().bulk_fields@[assessment_index].source_scope
                == bulk_fields@[bulk_index].source_scope
            && result.unwrap().bulk_fields@[assessment_index].state
                == BulkEvidenceState::Verified,
    result.is_ok() ==> forall |bulk_index: int, other_bulk_index: int|
        0 <= bulk_index < bulk_fields@.len()
        && 0 <= other_bulk_index < bulk_fields@.len()
        && bulk_fields@[bulk_index].resource == bulk_fields@[other_bulk_index].resource
        && bulk_fields@[bulk_index].field == bulk_fields@[other_bulk_index].field
        && bulk_fields@[bulk_index].source_scope
            == bulk_fields@[other_bulk_index].source_scope
        && bulk_fields@[bulk_index].status != bulk_fields@[other_bulk_index].status
        ==> exists |assessment_index: int|
            0 <= assessment_index < result.unwrap().bulk_fields@.len()
            && result.unwrap().bulk_fields@[assessment_index].resource
                == bulk_fields@[bulk_index].resource
            && result.unwrap().bulk_fields@[assessment_index].field
                == bulk_fields@[bulk_index].field
            && result.unwrap().bulk_fields@[assessment_index].source_scope
                == bulk_fields@[bulk_index].source_scope
            && result.unwrap().bulk_fields@[assessment_index].state
                == BulkEvidenceState::Unknown,
    result.is_ok() ==> forall |bulk_index: int, left_scope_index: int, right_scope_index: int|
        0 <= bulk_index < bulk_fields@.len()
        && 0 <= left_scope_index < scope_evidence@.len()
        && 0 <= right_scope_index < scope_evidence@.len()
        && scope_evidence@[left_scope_index].scope
            == bulk_fields@[bulk_index].source_scope
        && scope_evidence@[right_scope_index].scope
            == bulk_fields@[bulk_index].source_scope
        && scope_evidence@[left_scope_index].outcome
            != scope_evidence@[right_scope_index].outcome
        ==> exists |assessment_index: int|
            0 <= assessment_index < result.unwrap().bulk_fields@.len()
            && result.unwrap().bulk_fields@[assessment_index].resource
                == bulk_fields@[bulk_index].resource
            && result.unwrap().bulk_fields@[assessment_index].field
                == bulk_fields@[bulk_index].field
            && result.unwrap().bulk_fields@[assessment_index].source_scope
                == bulk_fields@[bulk_index].source_scope
            && result.unwrap().bulk_fields@[assessment_index].state
                == BulkEvidenceState::Unknown,
))]
pub fn compile_requests<'a>(
    catalog: &impl OperationKinds,
    rules: &'a [RuleRequirements<'a>],
    resources: &'a [SelectedResource<'a>],
    scope_evidence: &'a [ScopeEvidence<'a>],
    bulk_fields: &'a [BulkField<'a>],
) -> Result<EvidenceRequestPlan<'a>, PlanError> {
    validate_limits(rules, resources, scope_evidence, bulk_fields)?;
    let (fields, operations, required_operations) = union_requirements(rules)?;
    let membership = Membership::new(resources, &fields, &operations)?;
    validate_evidence_inputs(catalog, rules, &membership, scope_evidence, bulk_fields)?;
    let eligible_resources = eligible_resources(resources)?;
    let coverage_capacity = field_coverage_capacity(&eligible_resources, &fields)?;
    let scopes = assess_scopes(&operations, scope_evidence)?;
    let resolved_bulk_fields = assess_bulk_fields(bulk_fields, &scopes)?;
    let field_coverage = assess_field_coverage(
        &eligible_resources,
        &fields,
        &resolved_bulk_fields,
        coverage_capacity,
    )?;
    let (targeted, blocked) =
        detail_requests(rules, &eligible_resources, &field_coverage, &scopes)?;
    let publication = publication_state(
        &required_operations,
        &scopes,
        &field_coverage,
        !targeted.is_empty(),
        blocked,
    );
    Ok(EvidenceRequestPlan {
        fields,
        operations: required_operations,
        resources,
        bulk_fields: resolved_bulk_fields,
        field_coverage,
        scopes,
        targeted,
        publication,
    })
}

fn validate_limits(
    rules: &[RuleRequirements<'_>],
    resources: &[SelectedResource<'_>],
    scope_evidence: &[ScopeEvidence<'_>],
    bulk_fields: &[BulkField<'_>],
) -> Result<(), PlanError> {
    for (length, limit, kind) in [
        (rules.len(), MAX_RULES, "rules"),
        (resources.len(), MAX_RESOURCES, "resources"),
        (scope_evidence.len(), MAX_SCOPE_EVIDENCE, "scope evidence"),
        (bulk_fields.len(), MAX_BULK_FIELDS, "bulk fields"),
    ] {
        if length > limit {
            return Err(PlanError::Limit { kind, limit });
        }
    }
    let mut fields = 0usize;
    let mut operations = 0usize;
    let mut details = 0usize;
    for rule in rules {
        fields = fields
            .checked_add(rule.fields.len())
            .ok_or(PlanError::Limit {
                kind: "fields",
                limit: MAX_FIELDS,
            })?;
        operations = operations
            .checked_add(rule.operations.len())
            .ok_or(PlanError::Limit {
                kind: "operations",
                limit: MAX_OPERATIONS,
            })?;
        details = details
            .checked_add(rule.details.len())
            .ok_or(PlanError::Limit {
                kind: "detail needs",
                limit: MAX_DETAIL_NEEDS,
            })?;
    }
    for (length, limit, kind) in [
        (fields, MAX_FIELDS, "fields"),
        (operations, MAX_OPERATIONS, "operations"),
        (details, MAX_DETAIL_NEEDS, "detail needs"),
    ] {
        if length > limit {
            return Err(PlanError::Limit { kind, limit });
        }
    }
    Ok(())
}

type Requirements<'a> = (Vec<FieldRequirement>, Vec<&'a ScopeKey>, Vec<&'a ScopeKey>);

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> forall |rule_index: int, field_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= field_index < rules@[rule_index].fields@.len()
        ==> exists |output_index: int|
            0 <= output_index < result.unwrap().0@.len()
            && result.unwrap().0@[output_index] == rules@[rule_index].fields@[field_index],
    result.is_ok() ==> forall |output_index: int|
        0 <= output_index < result.unwrap().0@.len()
        ==> exists |rule_index: int, field_index: int|
            0 <= rule_index < rules@.len()
            && 0 <= field_index < rules@[rule_index].fields@.len()
            && result.unwrap().0@[output_index] == rules@[rule_index].fields@[field_index],
    result.is_ok() ==> forall |left: int, right: int|
        0 <= left < right < result.unwrap().0@.len()
        ==> result.unwrap().0@[left] != result.unwrap().0@[right],
    result.is_ok() ==> forall |rule_index: int, operation_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= operation_index < rules@[rule_index].operations@.len()
        ==> exists |output_index: int|
            0 <= output_index < result.unwrap().1@.len()
            && result.unwrap().1@[output_index] == &rules@[rule_index].operations@[operation_index],
    result.is_ok() ==> forall |rule_index: int, detail_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= detail_index < rules@[rule_index].details@.len()
        ==> exists |output_index: int|
            0 <= output_index < result.unwrap().1@.len()
            && result.unwrap().1@[output_index]
                == rules@[rule_index].details@[detail_index].operation,
    result.is_ok() ==> forall |output_index: int|
        0 <= output_index < result.unwrap().1@.len()
        ==> (exists |rule_index: int, operation_index: int|
                0 <= rule_index < rules@.len()
                && 0 <= operation_index < rules@[rule_index].operations@.len()
                && result.unwrap().1@[output_index]
                    == &rules@[rule_index].operations@[operation_index])
            || (exists |rule_index: int, detail_index: int|
                0 <= rule_index < rules@.len()
                && 0 <= detail_index < rules@[rule_index].details@.len()
                && result.unwrap().1@[output_index]
                    == rules@[rule_index].details@[detail_index].operation),
    result.is_ok() ==> forall |left: int, right: int|
        0 <= left < right < result.unwrap().1@.len()
        ==> result.unwrap().1@[left] != result.unwrap().1@[right],
    result.is_ok() ==> forall |rule_index: int, operation_index: int|
        0 <= rule_index < rules@.len()
        && 0 <= operation_index < rules@[rule_index].operations@.len()
        ==> exists |output_index: int|
            0 <= output_index < result.unwrap().2@.len()
            && result.unwrap().2@[output_index] == &rules@[rule_index].operations@[operation_index],
    result.is_ok() ==> forall |output_index: int|
        0 <= output_index < result.unwrap().2@.len()
        ==> exists |rule_index: int, operation_index: int|
            0 <= rule_index < rules@.len()
            && 0 <= operation_index < rules@[rule_index].operations@.len()
            && result.unwrap().2@[output_index] == &rules@[rule_index].operations@[operation_index],
    result.is_ok() ==> forall |left: int, right: int|
        0 <= left < right < result.unwrap().2@.len()
        ==> result.unwrap().2@[left] != result.unwrap().2@[right],
))]
fn union_requirements<'a>(
    rules: &'a [RuleRequirements<'a>],
) -> Result<Requirements<'a>, PlanError> {
    let field_capacity = rules
        .iter()
        .try_fold(0usize, |n, rule| n.checked_add(rule.fields.len()))
        .ok_or(PlanError::Limit {
            kind: "fields",
            limit: MAX_FIELDS,
        })?;
    let required_operation_capacity = rules
        .iter()
        .try_fold(0usize, |n, rule| n.checked_add(rule.operations.len()))
        .ok_or(PlanError::Limit {
            kind: "operations",
            limit: MAX_OPERATIONS,
        })?;
    let operation_capacity = rules
        .iter()
        .try_fold(0usize, |n, rule| {
            n.checked_add(rule.operations.len())?
                .checked_add(rule.details.len())
        })
        .ok_or(PlanError::Limit {
            kind: "operations",
            limit: MAX_OPERATIONS,
        })?;
    let mut field_candidates = Vec::new();
    let mut operations = Vec::new();
    let mut required_operations = Vec::new();
    field_candidates.try_reserve_exact(field_capacity)?;
    operations.try_reserve_exact(operation_capacity)?;
    required_operations.try_reserve_exact(required_operation_capacity)?;
    for rule in rules {
        field_candidates.extend(rule.fields.iter());
        operations.extend(rule.operations.iter());
        operations.extend(rule.details.iter().map(|need| need.operation));
        required_operations.extend(rule.operations.iter());
    }
    sort_dedup_fields(&mut field_candidates);
    let mut fields = crate::try_vec_exact(field_candidates.len(), PlanError::Allocation)?;
    fields.extend(field_candidates.iter().map(|field| (*field).clone()));
    operations.sort_unstable();
    operations.dedup();
    required_operations.sort_unstable();
    required_operations.dedup();
    if operations.len() > MAX_OPERATIONS {
        return Err(PlanError::Limit {
            kind: "operations",
            limit: MAX_OPERATIONS,
        });
    }
    Ok((fields, operations, required_operations))
}

struct Membership<'a> {
    resources: Vec<&'a ResourceKey>,
    fields: &'a [FieldRequirement],
    operations: &'a [&'a ScopeKey],
}

impl<'a> Membership<'a> {
    fn new(
        resources: &'a [SelectedResource<'a>],
        fields: &'a [FieldRequirement],
        operations: &'a [&'a ScopeKey],
    ) -> Result<Self, PlanError> {
        let mut keys = crate::try_vec_exact(resources.len(), PlanError::Allocation)?;
        keys.extend(resources.iter().map(|item| item.key));
        keys.sort_unstable();
        keys.dedup();
        Ok(Self {
            resources: keys,
            fields,
            operations,
        })
    }

    fn has_resource(&self, key: &ResourceKey) -> bool {
        self.resources.binary_search(&key).is_ok()
    }

    fn has_field(&self, kind: &Kind, field: FieldId) -> bool {
        self.fields
            .binary_search_by(|item| item.kind.cmp(kind).then_with(|| item.field.cmp(&field)))
            .is_ok()
    }
    fn has_operation(&self, operation: &ScopeKey) -> bool {
        self.operations.binary_search(&operation).is_ok()
    }
}

fn validate_evidence_inputs(
    catalog: &impl OperationKinds,
    rules: &[RuleRequirements<'_>],
    membership: &Membership<'_>,
    scope_evidence: &[ScopeEvidence<'_>],
    bulk_fields: &[BulkField<'_>],
) -> Result<(), PlanError> {
    for rule in rules {
        if rule.rule_id.is_empty() || rule.rule_id.len() > MAX_RULE_ID_BYTES {
            return Err(PlanError::InvalidRuleId);
        }
        if rule.details.is_empty() {
            continue;
        }
        validate_detail_needs(rule, catalog, membership)?;
    }
    for bulk in bulk_fields {
        if !membership.has_resource(bulk.resource) {
            return Err(PlanError::UnselectedBulkResource);
        }
        if !membership.has_field(&bulk.resource.kind, bulk.field) {
            return Err(PlanError::UnrequiredBulkField);
        }
        if !membership.has_operation(bulk.source_scope) {
            return Err(PlanError::UnrequestedBulkOperation);
        }
        if !resource_matches_scope(catalog, bulk.resource, bulk.source_scope) {
            return Err(PlanError::IncompatibleBulkScope);
        }
    }
    if scope_evidence
        .iter()
        .any(|item| !membership.has_operation(item.scope))
    {
        return Err(PlanError::UnrequestedScopeEvidence);
    }
    Ok(())
}

fn validate_detail_needs(
    rule: &RuleRequirements<'_>,
    catalog: &impl OperationKinds,
    membership: &Membership<'_>,
) -> Result<(), PlanError> {
    let mut rule_fields = crate::try_vec_exact(rule.fields.len(), PlanError::Allocation)?;
    rule_fields.extend(rule.fields.iter());
    rule_fields.sort_unstable();
    rule_fields.dedup();
    for need in rule.details {
        if !resource_matches_scope(catalog, need.resource, need.operation) {
            return Err(PlanError::IncompatibleDetailScope);
        }
        if need.rule_id != rule.rule_id {
            return Err(PlanError::DetailRuleMismatch);
        }
        if !membership.has_resource(need.resource) {
            return Err(PlanError::UnselectedResource);
        }
        let positional = rule_fields.binary_search_by(|item| {
            item.kind
                .cmp(&need.resource.kind)
                .then_with(|| item.field.cmp(&need.field))
        });
        if positional.is_err() {
            return Err(PlanError::UnrequiredField);
        }
    }
    Ok(())
}

fn sort_dedup_fields(fields: &mut Vec<&FieldRequirement>) {
    fields.sort_unstable();
    fields.dedup_by(|left, right| {
        decision::same_field_row(
            left.kind.as_str().as_bytes(),
            left.field.value(),
            right.kind.as_str().as_bytes(),
            right.field.value(),
        )
    });
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(checked => ensures
    checked == (scope.account() == &resource.account
        && (scope.region() == &resource.region || scope.region() == &Region::Global)
        && parent_matches
        && operation_supports_kind),
))]
fn checked_scope_matches(
    scope: &ScopeKey,
    resource: &ResourceKey,
    parent_matches: bool,
    operation_supports_kind: bool,
) -> bool {
    decision::scope_matches_resource(
        scope.account() == &resource.account,
        scope.region() == &resource.region || scope.region() == &Region::Global,
        parent_matches,
        operation_supports_kind,
    )
}

fn resource_matches_scope(
    catalog: &impl OperationKinds,
    resource: &ResourceKey,
    scope: &ScopeKey,
) -> bool {
    let parent_matches = scope
        .parent()
        .is_none_or(|parent| parent.kind != resource.kind || parent == resource);
    checked_scope_matches(
        scope,
        resource,
        parent_matches,
        catalog.supports(scope, &resource.kind),
    )
}

#[cfg_attr(inventory_verus, verus_spec(reason => ensures
    match outcome {
        ScopeOutcome::Complete => reason == UnknownReason::ConflictingScopeEvidence,
        ScopeOutcome::Partial => reason == UnknownReason::Partial,
        ScopeOutcome::Inaccessible => reason == UnknownReason::Inaccessible,
        ScopeOutcome::Unsupported => reason == UnknownReason::Unsupported,
        ScopeOutcome::Failed => reason == UnknownReason::Failed,
        ScopeOutcome::Unobserved => reason == UnknownReason::Unobserved,
    },
))]
#[cfg_attr(inventory_verus, verus_verify)]
fn unknown_reason(outcome: ScopeOutcome) -> UnknownReason {
    match outcome {
        ScopeOutcome::Unsupported => UnknownReason::Unsupported,
        ScopeOutcome::Complete => UnknownReason::ConflictingScopeEvidence,
        ScopeOutcome::Partial => UnknownReason::Partial,
        ScopeOutcome::Inaccessible => UnknownReason::Inaccessible,
        ScopeOutcome::Failed => UnknownReason::Failed,
        ScopeOutcome::Unobserved => UnknownReason::Unobserved,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    match (outcome, state) {
        (ScopeOutcome::Complete, ScopeState::Verified) => true,
        (ScopeOutcome::Partial, ScopeState::Unknown { reason: UnknownReason::Partial, .. }) => true,
        (ScopeOutcome::Inaccessible, ScopeState::Unknown { reason: UnknownReason::Inaccessible, .. }) => true,
        (ScopeOutcome::Unsupported, ScopeState::Unknown { reason: UnknownReason::Unsupported, .. }) => true,
        (ScopeOutcome::Failed, ScopeState::Unknown { reason: UnknownReason::Failed, .. }) => true,
        (ScopeOutcome::Unobserved, ScopeState::Unknown { reason: UnknownReason::Unobserved, .. }) => true,
        (_, _) => false,
    },
))]
fn scope_state_for_outcome<'a>(outcome: ScopeOutcome, source: &'a ScopeKey) -> ScopeState<'a> {
    match decision::scope_verdict(outcome) {
        decision::ScopeVerdict::Verified => ScopeState::Verified,
        decision::ScopeVerdict::Unknown => ScopeState::Unknown {
            reason: unknown_reason(outcome),
            source,
        },
    }
}

fn conflicting_runs<'a, T>(
    group: &[&'a T],
    limit: usize,
    same: impl Fn(&T, &T) -> bool,
) -> Result<Vec<&'a T>, PlanError> {
    let mut distinct = Vec::new();
    if let Some((first, last)) = group.first().zip(group.last())
        && !same(first, last)
    {
        distinct.try_reserve_exact(limit)?;
        distinct.extend(
            group
                .chunk_by(|left, right| same(left, right))
                .filter_map(|run| run.first().copied()),
        );
    }
    Ok(distinct)
}

fn scope_group<'a>(
    inner_operation: &'a ScopeKey,
    group: &[&'a ScopeEvidence<'a>],
) -> Result<ScopeAssessment<'a>, PlanError> {
    let first = group.first().copied();
    let outcome = first.map(|item| item.outcome);
    let conflicting_observations =
        conflicting_runs(group, 6, |left, right| left.outcome == right.outcome)?;
    let conflicting_outcome = conflicting_observations.get(1).copied();
    let state = if conflicting_outcome.is_some() {
        ScopeState::Unknown {
            reason: UnknownReason::ConflictingScopeEvidence,
            source: inner_operation,
        }
    } else {
        match outcome {
            None => ScopeState::Pending,
            Some(value) => scope_state_for_outcome(value, inner_operation),
        }
    };
    Ok(ScopeAssessment {
        scope: inner_operation,
        state,
        outcome: if conflicting_outcome.is_some() {
            None
        } else {
            outcome
        },
        evidence: first,
        conflicting_evidence: conflicting_outcome,
        conflicting_observations,
    })
}

fn assess_scopes<'a>(
    operations: &[&'a ScopeKey],
    evidence: &'a [ScopeEvidence<'a>],
) -> Result<Vec<ScopeAssessment<'a>>, PlanError> {
    let mut ordered: Vec<&ScopeEvidence<'_>> =
        crate::try_vec_exact(evidence.len(), PlanError::Allocation)?;
    ordered.extend(evidence.iter());
    ordered.sort_unstable_by(|left, right| {
        left.scope
            .cmp(right.scope)
            .then_with(|| scope_outcome_rank(left.outcome).cmp(&scope_outcome_rank(right.outcome)))
    });

    let mut result = crate::try_vec_exact(operations.len(), PlanError::Allocation)?;
    let mut cursor = 0usize;
    for operation in operations {
        let inner_operation = *operation;
        let leading_tail: &[&ScopeEvidence<'_>] = match ordered.get(cursor..) {
            Some(tail) => tail,
            None => &[],
        };
        let leading = leading_tail.partition_point(|item| item.scope < inner_operation);
        cursor = cursor.saturating_add(leading);
        let start = cursor;
        let matching_tail: &[&ScopeEvidence<'_>] = match ordered.get(cursor..) {
            Some(tail) => tail,
            None => &[],
        };
        let matching = matching_tail.partition_point(|item| item.scope == inner_operation);
        cursor = cursor.saturating_add(matching);
        let group = match ordered.get(start..cursor) {
            Some(items) => items,
            None => &[],
        };
        result.push(scope_group(inner_operation, group)?);
    }
    Ok(result)
}

const fn scope_outcome_rank(outcome: ScopeOutcome) -> u8 {
    match outcome {
        ScopeOutcome::Complete => 0,
        ScopeOutcome::Partial => 1,
        ScopeOutcome::Inaccessible => 2,
        ScopeOutcome::Unsupported => 3,
        ScopeOutcome::Failed => 4,
        ScopeOutcome::Unobserved => 5,
    }
}

fn scope_evidence_for<'s, 'e>(
    scope: &ScopeKey,
    scopes: &'s [ScopeAssessment<'e>],
) -> Option<&'s ScopeAssessment<'e>> {
    scopes
        .binary_search_by(|item| item.scope.cmp(scope))
        .ok()
        .and_then(|index| scopes.get(index))
}

fn ordered_bulk<'a>(bulk: &'a [BulkField<'a>]) -> Result<Vec<&'a BulkField<'a>>, PlanError> {
    let mut ordered: Vec<&BulkField<'_>> = crate::try_vec_exact(bulk.len(), PlanError::Allocation)?;
    ordered.extend(bulk.iter());
    ordered.sort_unstable_by(|left, right| {
        left.resource
            .cmp(right.resource)
            .then_with(|| left.field.cmp(&right.field))
            .then_with(|| left.source_scope.cmp(right.source_scope))
            .then_with(|| bulk_status_rank(left.status).cmp(&bulk_status_rank(right.status)))
    });
    Ok(ordered)
}

fn assess_bulk_fields<'a>(
    bulk: &'a [BulkField<'a>],
    scopes: &[ScopeAssessment<'a>],
) -> Result<Vec<BulkFieldAssessment<'a>>, PlanError> {
    let ordered = ordered_bulk(bulk)?;
    let mut result = crate::try_vec_exact(bulk.len(), PlanError::Allocation)?;
    for group in ordered.chunk_by(|left, right| {
        left.resource == right.resource
            && left.field == right.field
            && left.source_scope == right.source_scope
    }) {
        let Some(first) = group.first().copied() else {
            continue;
        };
        let scope = scope_evidence_for(first.source_scope, scopes);
        let conflicting_evidence =
            conflicting_runs(group, 3, |left, right| left.status == right.status)?;
        let conflicting_statuses = !conflicting_evidence.is_empty();
        let conflicting_scope = scope.is_some_and(|item| {
            matches!(
                item.state,
                ScopeState::Unknown {
                    reason: UnknownReason::ConflictingScopeEvidence,
                    ..
                }
            )
        });
        let conflict_reason = match (conflicting_statuses, conflicting_scope) {
            (true, true) => Some(BulkConflictReason::ConflictingStatusesAndScopeEvidence),
            (true, false) => Some(BulkConflictReason::ConflictingStatuses),
            (false, true) => Some(BulkConflictReason::ConflictingScopeEvidence),
            (false, false) => None,
        };
        let state =
            bulk_state_for_scope(scope, conflicting_statuses, conflicting_scope, first.status);
        result.push(BulkFieldAssessment {
            resource: first.resource,
            field: first.field,
            state,
            source_scope: first.source_scope,
            source_evidence: scope.and_then(|item| item.evidence),
            conflicting_source_evidence: conflicting_scope,
            conflict_reason,
            conflicting_evidence,
        });
    }
    Ok(result)
}

const fn bulk_status_rank(status: BulkFieldStatus) -> u8 {
    match status {
        BulkFieldStatus::Verified => 0,
        BulkFieldStatus::Partial => 1,
        BulkFieldStatus::Unknown => 2,
    }
}

const fn bulk_status_state(status: BulkFieldStatus) -> BulkEvidenceState {
    match status {
        BulkFieldStatus::Verified => BulkEvidenceState::Verified,
        BulkFieldStatus::Partial => BulkEvidenceState::Partial,
        BulkFieldStatus::Unknown => BulkEvidenceState::Unknown,
    }
}

fn bulk_state_for_scope(
    scope: Option<&ScopeAssessment<'_>>,
    conflicting_statuses: bool,
    conflicting_scope: bool,
    status: BulkFieldStatus,
) -> BulkEvidenceState {
    if conflicting_statuses || conflicting_scope {
        return BulkEvidenceState::Unknown;
    }
    let scope_state = match scope {
        Some(item) => item.state,
        None => ScopeState::Pending,
    };
    match scope_state {
        ScopeState::Pending => BulkEvidenceState::Pending,
        ScopeState::Unknown { .. } => BulkEvidenceState::Unknown,
        ScopeState::Verified => bulk_status_state(status),
    }
}

fn eligible_resources<'a>(
    resources: &[SelectedResource<'a>],
) -> Result<Vec<&'a ResourceKey>, PlanError> {
    let mut eligible = crate::try_vec_exact(resources.len(), PlanError::Allocation)?;
    eligible.extend(
        resources
            .iter()
            .filter(|item| item.eligibility == ResourceEligibility::Eligible)
            .map(|item| item.key),
    );
    eligible.sort_unstable();
    eligible.dedup();
    Ok(eligible)
}

fn field_coverage_capacity(
    resources: &[&ResourceKey],
    fields: &[FieldRequirement],
) -> Result<usize, PlanError> {
    resources.iter().try_fold(0usize, |total, resource| {
        let start = fields.partition_point(|item| item.kind < resource.kind);
        let end = fields.partition_point(|item| item.kind <= resource.kind);
        total
            .checked_add(end.saturating_sub(start))
            .filter(|count| *count <= MAX_FIELD_REQUIREMENTS)
            .ok_or(PlanError::Limit {
                kind: "field coverage",
                limit: MAX_FIELD_REQUIREMENTS,
            })
    })
}

fn consume_field_coverage(
    resource: &ResourceKey,
    field: FieldId,
    bulk: &[BulkFieldAssessment<'_>],
    cursor: &mut usize,
) -> BulkEvidenceState {
    let mut state = None;
    while let Some(item) = bulk.get(*cursor) {
        match item
            .resource
            .cmp(resource)
            .then_with(|| item.field.cmp(&field))
        {
            std::cmp::Ordering::Less => {}
            std::cmp::Ordering::Equal => {
                state = Some(state.map_or(item.state, |previous| {
                    decision::merge_coverage(previous, item.state)
                }));
            }
            std::cmp::Ordering::Greater => break,
        }
        *cursor = cursor.saturating_add(1);
    }
    match state {
        Some(value) => value,
        None => BulkEvidenceState::Pending,
    }
}

fn assess_field_coverage<'a>(
    eligible: &[&'a ResourceKey],
    fields: &[FieldRequirement],
    bulk: &[BulkFieldAssessment<'a>],
    capacity: usize,
) -> Result<Vec<FieldCoverageAssessment<'a>>, PlanError> {
    let mut coverage = crate::try_vec_exact(capacity, PlanError::Allocation)?;
    let mut bulk_cursor = 0usize;
    for resource in eligible {
        let start = fields.partition_point(|item| item.kind < resource.kind);
        let end = fields.partition_point(|item| item.kind <= resource.kind);
        let requirements: &[FieldRequirement] = match fields.get(start..end) {
            Some(requirements) => requirements,
            None => &[],
        };
        for requirement in requirements {
            let field = requirement.field;
            coverage.push(FieldCoverageAssessment {
                resource,
                field,
                state: consume_field_coverage(resource, field, bulk, &mut bulk_cursor),
            });
        }
    }
    Ok(coverage)
}

fn field_coverage(
    resource: &ResourceKey,
    field: FieldId,
    coverage: &[FieldCoverageAssessment<'_>],
) -> BulkEvidenceState {
    coverage
        .binary_search_by(|item| {
            item.resource
                .cmp(resource)
                .then_with(|| item.field.cmp(&field))
        })
        .ok()
        .and_then(|index| coverage.get(index))
        .map_or(BulkEvidenceState::Pending, |item| item.state)
}

fn detail_requests<'a>(
    rules: &'a [RuleRequirements<'a>],
    eligible: &[&ResourceKey],
    coverage: &[FieldCoverageAssessment<'a>],
    scopes: &[ScopeAssessment<'_>],
) -> Result<(Vec<TargetedRequest<'a>>, bool), PlanError> {
    let capacity = rules
        .iter()
        .try_fold(0usize, |n, rule| n.checked_add(rule.details.len()))
        .ok_or(PlanError::Limit {
            kind: "detail needs",
            limit: MAX_DETAIL_NEEDS,
        })?;
    if capacity > MAX_DETAIL_NEEDS {
        return Err(PlanError::Limit {
            kind: "detail needs",
            limit: MAX_DETAIL_NEEDS,
        });
    }
    let mut needs: Vec<&DetailNeed<'_>> = crate::try_vec_exact(capacity, PlanError::Allocation)?;
    needs.extend(rules.iter().flat_map(|rule| rule.details.iter()));
    needs.sort_unstable_by(|a, b| {
        a.resource
            .cmp(b.resource)
            .then_with(|| a.field.cmp(&b.field))
            .then_with(|| a.operation.cmp(b.operation))
            .then_with(|| a.rule_id.cmp(b.rule_id))
    });
    let mut output = crate::try_vec_exact(needs.len(), PlanError::Allocation)?;
    let mut blocked = false;
    for group in needs.chunk_by(|left, right| same_detail_key(left, right)) {
        let Some(first) = group.first() else {
            continue;
        };
        if eligible.binary_search(&first.resource).is_err()
            || !decision::needs_target(field_coverage(first.resource, first.field, coverage))
        {
            continue;
        }
        if scope_evidence_for(first.operation, scopes)
            .is_some_and(|item| matches!(item.state, ScopeState::Unknown { .. }))
        {
            blocked = true;
            continue;
        }
        let mut source_rules = Vec::new();
        for need in group.chunk_by(|left, right| left.rule_id == right.rule_id) {
            let Some(present_need) = need.first() else {
                continue;
            };
            source_rules.try_reserve(1)?;
            source_rules.push(present_need.rule_id);
        }
        output.push(TargetedRequest {
            resource: first.resource,
            field: first.field,
            operation: first.operation,
            source_rules,
        });
    }
    Ok((output, blocked))
}

fn same_detail_key(a: &DetailNeed<'_>, b: &DetailNeed<'_>) -> bool {
    a.resource == b.resource && a.field == b.field && a.operation == b.operation
}

fn publication_state(
    required_operations: &[&ScopeKey],
    scopes: &[ScopeAssessment<'_>],
    coverage: &[FieldCoverageAssessment<'_>],
    targeted: bool,
    blocked: bool,
) -> PublicationState {
    let unknown_scope = blocked
        || scopes.iter().any(|item| {
            matches!(item.state, ScopeState::Unknown { .. })
                && required_operations.binary_search(&item.scope).is_ok()
        });
    let unknown_coverage = coverage
        .iter()
        .any(|item| item.state == BulkEvidenceState::Unknown);
    let unknown = unknown_scope || unknown_coverage;
    let pending_scope = scopes.iter().any(|item| {
        item.state == ScopeState::Pending && required_operations.binary_search(&item.scope).is_ok()
    });
    let pending_coverage = coverage.iter().any(|item| {
        matches!(
            item.state,
            BulkEvidenceState::Pending | BulkEvidenceState::Partial
        )
    });
    decision::publication_outcome(pending_scope || pending_coverage, unknown, targeted)
}
