use super::cdk_declarations::AssemblyDeclarations;
use super::cloudformation_resources::{CfnDeclaration, ResourceType, TemplateError};
use super::cloudformation_stack::{StackId, StackRecord};
use crate::evidence::edge::{ScopeEvidence, ScopeState};
use crate::maps::graph::{
    CanonicalGraph, GraphError, NeighborhoodAssessmentIndex, SnapshotCoverage,
};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use thiserror::Error;

mod decision;
pub use decision::Decision;

pub const MAX_MATCH_DECLARATIONS: usize = 4096;
pub const MAX_KIND_MAPPINGS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CfnKindMapping {
    resource_type: ResourceType,
    kind: Kind,
}

impl CfnKindMapping {
    pub fn new(resource_type: &str, kind: Kind) -> Result<Self, TemplateError> {
        Ok(Self {
            resource_type: ResourceType::parse(resource_type)?,
            kind,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnresolvedReason {
    MissingPhysicalId,
    UnsupportedResourceType,
    AmbiguousTypeMapping,
    Ambiguous { count: usize },
    NoExactIdentity,
    AccountMismatch,
    RegionMismatch,
    AccountAndRegionMismatch,
    IncompleteInventory,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclarationIdentity {
    Linked(ResourceKey),
    Unresolved(UnresolvedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelationshipEvidence {
    Verified,
    NotVerified,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchedCfnDeclaration {
    pub declaration: CfnDeclaration,
    pub identity: DeclarationIdentity,
    pub relationship: RelationshipEvidence,
    pub source_artifact: Option<String>,
    pub template_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchedCfnStack {
    pub stack_id: StackId,
    pub declarations: Box<[MatchedCfnDeclaration]>,
}

#[derive(Debug, Error)]
pub enum MatchError {
    #[error("inventory graph could not be built: {0}")]
    Inventory(#[from] GraphError),
    #[error("stack identity does not contain valid account and region scope")]
    InvalidStackIdentity,
    #[error("stack identity region differs from the parsed stack region")]
    StackRegionMismatch,
    #[error("CDK assembly does not contain the requested artifact")]
    MissingCdkArtifact,
    #[error("CDK artifact declarations could not be parsed")]
    CdkArtifactFailed,
    #[error("CDK declarations exceed the bounded matcher declaration count")]
    CdkDeclarationLimitExceeded,
    #[error("matching input exceeds a bounded declaration or kind-mapping count")]
    MatchInputLimitExceeded,
}

pub struct CfnInventoryIndex<'graph, 'data, 'scope> {
    inventory: &'graph CanonicalGraph<'data>,
    edges: NeighborhoodAssessmentIndex<'graph, 'data, 'scope>,
}

impl<'graph, 'data, 'scope> CfnInventoryIndex<'graph, 'data, 'scope> {
    pub fn build(
        inventory: &'graph CanonicalGraph<'data>,
        scopes: &'scope [ScopeEvidence<'scope, 'data>],
    ) -> Result<Self, MatchError> {
        let edges = inventory.neighborhood_index(scopes)?;
        Ok(Self { inventory, edges })
    }

    fn has_complete_inventory(&self) -> bool {
        self.inventory.coverage() == SnapshotCoverage::Complete
    }

    pub(crate) fn has_verified_target_relationship(&self, key: &ResourceKey) -> bool {
        let Ok(endpoint) = Endpoint::new(
            key.account.as_str(),
            key.region.as_str(),
            key.kind.as_str(),
            key.id.as_str(),
        ) else {
            return false;
        };
        let Ok(assessment) = self.edges.assess(endpoint) else {
            return false;
        };
        let forward = assessment.forward.iter().any(|outcome| {
            verified_target_match(outcome, key) && self.source_scope_supports_reference(outcome)
        });
        let reverse = assessment.reverse.iter().any(|reference| {
            verified_target_match(reference.outcome(), key)
                && self.source_scope_supports_reference(reference.outcome())
        });
        forward || reverse
    }

    fn source_scope_supports_reference(&self, reference: &ReferenceOutcome<'data>) -> bool {
        let source = reference.from();
        let Ok(assessment) = self.edges.assess(source) else {
            return false;
        };
        assessment.identity.account() == source.account()
            && assessment.identity.region() == source.region()
            && assessment.identity.kind() == source.kind()
            && assessment.identity.id() == source.id()
            && assessment.scope_state == ScopeState::Complete
            && assessment
                .forward
                .iter()
                .any(|outcome| std::ptr::eq(*outcome, reference))
    }

    fn exact_identity(
        &self,
        account: &AccountId,
        region: &Region,
        kind: &Kind,
        physical_id: &str,
    ) -> Option<ResourceKey> {
        let id = ResourceId::parse(physical_id).ok()?;
        let endpoint = Endpoint::new(
            account.as_str(),
            region.as_str(),
            kind.as_str(),
            id.as_str(),
        )
        .ok()?;
        let assessment = self.edges.assess(endpoint).ok()?;
        (assessment.identity.account() == account.as_str()
            && assessment.identity.region() == region.as_str()
            && assessment.identity.kind() == kind.as_str()
            && assessment.identity.id() == id.as_str())
        .then(|| ResourceKey {
            account: account.clone(),
            region: region.clone(),
            kind: kind.clone(),
            id,
        })
    }

    pub fn match_stack(
        &self,
        stack: &StackRecord,
        declarations: &[CfnDeclaration],
        mappings: &[CfnKindMapping],
    ) -> Result<MatchedCfnStack, MatchError> {
        validate_match_limits(declarations, mappings)?;
        self.match_stack_bounded(stack, declarations, mappings)
    }

    fn match_stack_bounded(
        &self,
        stack: &StackRecord,
        declarations: &[CfnDeclaration],
        mappings: &[CfnKindMapping],
    ) -> Result<MatchedCfnStack, MatchError> {
        let stack_id = stack.stack_id().clone();
        let (account, region) = stack_scope(&stack_id)?;
        if &region != stack.region() {
            return Err(MatchError::StackRegionMismatch);
        }
        let matched = match_declarations(self, &account, &region, declarations, mappings, None)?;
        Ok(MatchedCfnStack {
            stack_id,
            declarations: matched,
        })
    }

    pub fn match_template(
        &self,
        stack: &StackRecord,
        template: &[u8],
        mappings: &[CfnKindMapping],
    ) -> Result<MatchedCfnStack, MatchTemplateError> {
        validate_mapping_limit(mappings).map_err(MatchTemplateError::Match)?;
        let declarations = super::cloudformation_resources::parse_template(template)?;
        self.match_stack(stack, &declarations, mappings)
            .map_err(MatchTemplateError::Match)
    }

    pub fn match_cdk_declarations(
        &self,
        stack: &StackRecord,
        assembly: &AssemblyDeclarations<'_>,
        artifact_id: &str,
        mappings: &[CfnKindMapping],
    ) -> Result<Box<[MatchedCfnDeclaration]>, MatchError> {
        validate_mapping_limit(mappings)?;
        let (account, region) = stack_scope(stack.stack_id())?;
        if &region != stack.region() {
            return Err(MatchError::StackRegionMismatch);
        }
        if assembly.stacks().len() > 1024 {
            return Err(MatchError::MatchInputLimitExceeded);
        }
        match_cdk_artifact(self, &account, &region, assembly, artifact_id, mappings)
    }
}

fn match_cdk_artifact(
    inventory: &CfnInventoryIndex<'_, '_, '_>,
    account: &AccountId,
    region: &Region,
    assembly: &AssemblyDeclarations<'_>,
    artifact_id: &str,
    mappings: &[CfnKindMapping],
) -> Result<Box<[MatchedCfnDeclaration]>, MatchError> {
    let artifact = assembly
        .stacks()
        .iter()
        .find(|row| row.artifact_id() == artifact_id)
        .ok_or(MatchError::MissingCdkArtifact)?;
    let resources = artifact
        .resources()
        .map_err(|_| MatchError::CdkArtifactFailed)?;
    if resources.len() > MAX_MATCH_DECLARATIONS {
        return Err(MatchError::CdkDeclarationLimitExceeded);
    }
    let mut result = Vec::new();
    result
        .try_reserve_exact(resources.len())
        .map_err(|_| MatchError::CdkDeclarationLimitExceeded)?;
    for tagged in assembly
        .declarations()
        .filter(|tagged| tagged.artifact_id == artifact_id)
    {
        if result.len() >= resources.len() {
            return Err(MatchError::CdkArtifactFailed);
        }
        result.push(match_declaration(
            inventory,
            account,
            region,
            tagged.resource,
            mappings,
            Some((tagged.artifact_id, tagged.template_path)),
        ));
    }
    if result.len() != resources.len() {
        return Err(MatchError::CdkArtifactFailed);
    }
    Ok(result.into_boxed_slice())
}

fn validate_mapping_limit(mappings: &[CfnKindMapping]) -> Result<(), MatchError> {
    if mappings.len() > MAX_KIND_MAPPINGS {
        return Err(MatchError::MatchInputLimitExceeded);
    }
    Ok(())
}

fn validate_match_limits(
    declarations: &[CfnDeclaration],
    mappings: &[CfnKindMapping],
) -> Result<(), MatchError> {
    if declarations.len() > MAX_MATCH_DECLARATIONS {
        return Err(MatchError::MatchInputLimitExceeded);
    }
    validate_mapping_limit(mappings)
}

#[derive(Debug, Error)]
pub enum MatchTemplateError {
    #[error(transparent)]
    Template(#[from] TemplateError),
    #[error(transparent)]
    Match(MatchError),
}

pub fn match_cdk_assembly(
    index: &CfnInventoryIndex<'_, '_, '_>,
    stack: &StackRecord,
    assembly: &AssemblyDeclarations<'_>,
    artifact_id: &str,
    mappings: &[CfnKindMapping],
) -> Result<Box<[MatchedCfnDeclaration]>, MatchError> {
    index.match_cdk_declarations(stack, assembly, artifact_id, mappings)
}

fn match_declarations(
    inventory: &CfnInventoryIndex<'_, '_, '_>,
    account: &AccountId,
    region: &Region,
    declarations: &[CfnDeclaration],
    mappings: &[CfnKindMapping],
    source: Option<(&str, &str)>,
) -> Result<Box<[MatchedCfnDeclaration]>, MatchError> {
    validate_match_limits(declarations, mappings)?;
    let mut results = Vec::new();
    results
        .try_reserve_exact(declarations.len())
        .map_err(|_| MatchError::MatchInputLimitExceeded)?;
    for declaration in declarations {
        results.push(match_declaration(
            inventory,
            account,
            region,
            declaration,
            mappings,
            source,
        ));
    }
    Ok(results.into_boxed_slice())
}

fn match_declaration(
    inventory: &CfnInventoryIndex<'_, '_, '_>,
    account: &AccountId,
    region: &Region,
    declaration: &CfnDeclaration,
    mappings: &[CfnKindMapping],
    source: Option<(&str, &str)>,
) -> MatchedCfnDeclaration {
    if let Some(missing) = missing_physical_declaration(declaration, source) {
        return missing;
    }
    let identity = resolve_declaration(inventory, account, region, declaration, mappings);
    let relationship = relationship_evidence(inventory, &identity);
    MatchedCfnDeclaration {
        declaration: declaration.clone(),
        identity,
        relationship,
        source_artifact: source.map(|(artifact, _)| artifact.to_owned()),
        template_path: source.map(|(_, path)| path.to_owned()),
    }
}

fn relationship_evidence(
    inventory: &CfnInventoryIndex<'_, '_, '_>,
    identity: &DeclarationIdentity,
) -> RelationshipEvidence {
    match identity {
        DeclarationIdentity::Linked(key) if inventory.has_verified_target_relationship(key) => {
            RelationshipEvidence::Verified
        }
        DeclarationIdentity::Linked(_) | DeclarationIdentity::Unresolved(_) => {
            RelationshipEvidence::NotVerified
        }
    }
}

fn missing_physical_declaration(
    declaration: &CfnDeclaration,
    source: Option<(&str, &str)>,
) -> Option<MatchedCfnDeclaration> {
    declaration
        .physical_id
        .is_none()
        .then(|| MatchedCfnDeclaration {
            declaration: declaration.clone(),
            identity: unresolved(UnresolvedReason::MissingPhysicalId),
            relationship: RelationshipEvidence::NotVerified,
            source_artifact: source.map(|(artifact, _)| artifact.to_owned()),
            template_path: source.map(|(_, path)| path.to_owned()),
        })
}

fn resolve_declaration(
    inventory: &CfnInventoryIndex<'_, '_, '_>,
    account: &AccountId,
    region: &Region,
    declaration: &CfnDeclaration,
    mappings: &[CfnKindMapping],
) -> DeclarationIdentity {
    resolve_core(inventory, account, region, declaration, mappings)
}

fn resolve_core(
    inventory: &CfnInventoryIndex<'_, '_, '_>,
    account: &AccountId,
    region: &Region,
    declaration: &CfnDeclaration,
    mappings: &[CfnKindMapping],
) -> DeclarationIdentity {
    let mapped = mapped_kinds(declaration, mappings);
    let supported = !matches!(mapped, MappedKinds::None);
    let mapping_ambiguous = matches!(mapped, MappedKinds::Ambiguous);
    let physical_id = declaration.physical_id.as_ref();
    let (candidate, candidate_count) = match physical_id {
        Some(id) if supported && !mapping_ambiguous => indexed_candidates(
            inventory,
            account,
            region,
            declaration,
            mappings,
            id.as_str(),
        ),
        _ => (None, 0),
    };
    match decision::classify_declaration(
        physical_id.is_some(),
        supported,
        mapping_ambiguous,
        inventory.has_complete_inventory(),
        candidate_count,
    ) {
        decision::Decision::Linked => candidate.map_or_else(
            || unresolved(UnresolvedReason::NoExactIdentity),
            DeclarationIdentity::Linked,
        ),
        decision::Decision::Ambiguous => unresolved(UnresolvedReason::Ambiguous {
            count: candidate_count,
        }),
        decision::Decision::AmbiguousMapping => unresolved(UnresolvedReason::AmbiguousTypeMapping),
        decision::Decision::Incomplete => unresolved(UnresolvedReason::IncompleteInventory),
        decision::Decision::NoMatch => match physical_id {
            Some(id) => resolve_no_match(
                inventory,
                account,
                region,
                declaration,
                mappings,
                id.as_str(),
            ),
            None => unresolved(UnresolvedReason::NoExactIdentity),
        },
        decision::Decision::Missing => unresolved(UnresolvedReason::MissingPhysicalId),
        decision::Decision::Unsupported => unresolved(UnresolvedReason::UnsupportedResourceType),
    }
}

fn indexed_candidates<'data>(
    inventory: &CfnInventoryIndex<'_, 'data, '_>,
    account: &AccountId,
    region: &Region,
    declaration: &CfnDeclaration,
    mappings: &[CfnKindMapping],
    physical_id: &str,
) -> (Option<ResourceKey>, usize) {
    let mut candidate = None;
    let mut count = 0_usize;
    for (position, mapping) in mappings
        .iter()
        .enumerate()
        .filter(|(_, mapping)| mapping.resource_type.as_str() == declaration.resource_type.as_str())
    {
        if mappings.get(..position).is_some_and(|prior| {
            prior.iter().any(|known| {
                known.resource_type == mapping.resource_type && known.kind == mapping.kind
            })
        }) {
            continue;
        }
        if let Some(key) = inventory.exact_identity(account, region, &mapping.kind, physical_id) {
            candidate.get_or_insert(key);
            count = count.saturating_add(1).min(2);
        }
    }
    (candidate, count)
}

fn resolve_no_match(
    inventory: &CfnInventoryIndex<'_, '_, '_>,
    account: &AccountId,
    region: &Region,
    declaration: &CfnDeclaration,
    mappings: &[CfnKindMapping],
    physical_id: &str,
) -> DeclarationIdentity {
    match mapped_kinds(declaration, mappings) {
        MappedKinds::None => unresolved(UnresolvedReason::UnsupportedResourceType),
        MappedKinds::One(kind) => classify_scope_mismatch(
            inventory.inventory.nodes(),
            account,
            region,
            kind,
            physical_id,
        ),
        MappedKinds::Two(first, second) => classify_two_mapping_mismatch(
            inventory.inventory.nodes(),
            account,
            region,
            first,
            second,
            physical_id,
        ),
        MappedKinds::Ambiguous => unresolved(UnresolvedReason::AmbiguousTypeMapping),
    }
}

enum MappedKinds<'a> {
    None,
    One(&'a Kind),
    Two(&'a Kind, &'a Kind),
    Ambiguous,
}

fn mapped_kinds<'a>(
    declaration: &CfnDeclaration,
    mappings: &'a [CfnKindMapping],
) -> MappedKinds<'a> {
    let mut first = None;
    let mut second = None;
    for mapping in mappings
        .iter()
        .filter(|mapping| mapping.resource_type.as_str() == declaration.resource_type.as_str())
    {
        if first.is_none() {
            first = Some(&mapping.kind);
            continue;
        }
        if first.is_some_and(|known| known == &mapping.kind)
            || second.is_some_and(|known| known == &mapping.kind)
        {
            continue;
        }
        if second.is_some() {
            return MappedKinds::Ambiguous;
        }
        second = Some(&mapping.kind);
    }
    match (first, second) {
        (None, None) => MappedKinds::None,
        (Some(kind), None) => MappedKinds::One(kind),
        (Some(first), Some(second)) => MappedKinds::Two(first, second),
        (None, Some(_)) => MappedKinds::None,
    }
}

fn classify_scope_mismatch(
    nodes: &[&ResourceKey],
    account: &AccountId,
    region: &Region,
    kind: &Kind,
    physical_id: &str,
) -> DeclarationIdentity {
    let (mut account_only, mut region_only, mut both) = (false, false, false);
    for key in nodes
        .iter()
        .copied()
        .filter(|key| key.id.as_str() == physical_id && key.kind == *kind)
    {
        let account_differs = key.account != *account;
        let region_differs = key.region != *region;
        both |= account_differs && region_differs;
        account_only |= account_differs && !region_differs;
        region_only |= !account_differs && region_differs;
    }
    mismatch_reason(both, account_only, region_only)
}

fn classify_two_mapping_mismatch(
    nodes: &[&ResourceKey],
    account: &AccountId,
    region: &Region,
    first: &Kind,
    second: &Kind,
    physical_id: &str,
) -> DeclarationIdentity {
    let (mut both, mut account_only, mut region_only) = (false, false, false);
    for key in nodes
        .iter()
        .copied()
        .filter(|key| key.id.as_str() == physical_id && (key.kind == *first || key.kind == *second))
    {
        let account_differs = key.account != *account;
        let region_differs = key.region != *region;
        both |= account_differs && region_differs;
        account_only |= account_differs && !region_differs;
        region_only |= !account_differs && region_differs;
    }
    mismatch_reason(both, account_only, region_only)
}

fn mismatch_reason(both: bool, account_only: bool, region_only: bool) -> DeclarationIdentity {
    let reason = if both || (account_only && region_only) {
        UnresolvedReason::AccountAndRegionMismatch
    } else if account_only {
        UnresolvedReason::AccountMismatch
    } else if region_only {
        UnresolvedReason::RegionMismatch
    } else {
        UnresolvedReason::NoExactIdentity
    };
    unresolved(reason)
}

fn stack_scope(stack_id: &StackId) -> Result<(AccountId, Region), MatchError> {
    let mut fields = stack_id.as_str().split(':');
    if fields.next() != Some("arn")
        || fields.next().is_none_or(str::is_empty)
        || fields.next() != Some("cloudformation")
    {
        return Err(MatchError::InvalidStackIdentity);
    }
    let region = fields.next().ok_or(MatchError::InvalidStackIdentity)?;
    let account = fields.next().ok_or(MatchError::InvalidStackIdentity)?;
    let resource = fields.next().ok_or(MatchError::InvalidStackIdentity)?;
    if fields.next().is_some() || !resource.starts_with("stack/") {
        return Err(MatchError::InvalidStackIdentity);
    }
    Ok((
        AccountId::parse(account).map_err(|_| MatchError::InvalidStackIdentity)?,
        Region::parse(region).map_err(|_| MatchError::InvalidStackIdentity)?,
    ))
}

fn unresolved(reason: UnresolvedReason) -> DeclarationIdentity {
    DeclarationIdentity::Unresolved(reason)
}

fn verified_target_match(outcome: &ReferenceOutcome<'_>, key: &ResourceKey) -> bool {
    outcome.resolution() == ResolutionStatus::VerifiedResolved
        && matches!(
            outcome.claimed_resolution(),
            Resolution::Resolved(target)
                if target.account() == key.account.as_str()
                    && target.region() == key.region.as_str()
                    && target.kind() == key.kind.as_str()
                    && target.id() == key.id.as_str()
        )
}

pub fn match_parsed_template(
    index: &CfnInventoryIndex<'_, '_, '_>,
    stack: &StackRecord,
    template: &[u8],
    mappings: &[CfnKindMapping],
) -> Result<MatchedCfnStack, MatchTemplateError> {
    index.match_template(stack, template, mappings)
}
