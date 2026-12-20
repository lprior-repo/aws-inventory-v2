use super::app::{ApplicationGroupingOutcome, ApplicationMatch};
use super::u01::{OwnershipPolicy, OwnershipStrategy};
use super::u02::{
    DirectCandidate, DirectError, DirectOwnerQuery, OwnerId, OwnerResolution, SourceRef,
    UnknownReason, resolve_direct_owner,
};
use inventory_core::inventory::{
    AccountId, EdgeSource, Region, Relation, ResourceKey, ScopeOutcome, TagCoverage, TagSource,
};
use std::collections::VecDeque;
use thiserror::Error;

mod decision;
mod results;
mod traversal;

pub const MAX_RELATION_HOPS: u8 = 8;
pub const MAX_INHERITANCE_EDGES: usize = 4_096;
pub const MAX_INHERITANCE_WORK: usize = 65_536;
pub const MAX_INHERITANCE_STATES: usize = 8_192;
pub const MAX_INHERITANCE_OUTPUT_ITEMS: usize = 65_536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountClass {
    Dedicated,
    Shared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AllowedRelation {
    StackParent,
    ApplicationParent,
    ServiceOwner,
    AccountDelegation,
    RepositoryMapping,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InheritanceRelation {
    Allowed(AllowedRelation),
    Unsupported(Relation),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InheritanceEdge {
    from: ResourceKey,
    to: ResourceKey,
    relation: InheritanceRelation,
    source: EdgeSource,
    coverage: ScopeOutcome,
}

impl InheritanceEdge {
    pub fn new(
        from: ResourceKey,
        to: ResourceKey,
        relation: InheritanceRelation,
        source: EdgeSource,
        coverage: ScopeOutcome,
    ) -> Self {
        Self {
            from,
            to,
            relation,
            source,
            coverage,
        }
    }

    pub fn endpoints(&self) -> (&ResourceKey, &ResourceKey) {
        (&self.from, &self.to)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryScope {
    account: AccountId,
    region: Region,
}

impl DirectoryScope {
    pub fn new(account: AccountId, region: Region) -> Self {
        Self { account, region }
    }

    pub fn for_service(service: &ResourceKey) -> Self {
        Self {
            account: service.account.clone(),
            region: service.region.clone(),
        }
    }

    fn matches(&self, resource: &ResourceKey) -> bool {
        self.account == resource.account && self.region == resource.region
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceOwnerDirectoryFact {
    service: ResourceKey,
    scope: DirectoryScope,
    owner_resource: ResourceKey,
    owner: OwnerId,
    source_ref: SourceRef,
    source: EdgeSource,
    coverage: ScopeOutcome,
}

impl ServiceOwnerDirectoryFact {
    pub fn new(
        service: ResourceKey,
        scope: DirectoryScope,
        owner_resource: ResourceKey,
        owner: OwnerId,
        source_ref: SourceRef,
        source: EdgeSource,
        coverage: ScopeOutcome,
    ) -> Result<Self, InheritanceError> {
        if !scope.matches(&service)
            || scope != DirectoryScope::for_service(&service)
            || !scope.matches(&owner_resource)
            || service == owner_resource
            || source_ref.as_str().is_empty()
        {
            return Err(InheritanceError::DirectoryScopeMismatch);
        }
        Ok(Self {
            service,
            scope,
            owner_resource,
            owner,
            source_ref,
            source,
            coverage,
        })
    }

    pub fn new_reviewed(
        service: ResourceKey,
        scope: DirectoryScope,
        owner_resource: ResourceKey,
        owner: OwnerId,
        source_ref: SourceRef,
        coverage: ScopeOutcome,
    ) -> Result<Self, InheritanceError> {
        Self::new(
            service,
            scope,
            owner_resource,
            owner,
            source_ref,
            EdgeSource::ReviewedRule,
            coverage,
        )
    }

    pub fn service(&self) -> &ResourceKey {
        &self.service
    }
    pub fn owner_resource(&self) -> &ResourceKey {
        &self.owner_resource
    }
    pub fn owner(&self) -> &OwnerId {
        &self.owner
    }
    pub fn source_ref(&self) -> &SourceRef {
        &self.source_ref
    }
    pub const fn source(&self) -> EdgeSource {
        self.source
    }
    pub const fn coverage(&self) -> ScopeOutcome {
        self.coverage
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedAccountOptIn {
    resource: ResourceKey,
    scope: DirectoryScope,
    owner: OwnerId,
    source_ref: SourceRef,
    coverage: ScopeOutcome,
}

impl SharedAccountOptIn {
    pub fn new(
        resource: ResourceKey,
        scope: DirectoryScope,
        owner: OwnerId,
        source_ref: SourceRef,
        coverage: ScopeOutcome,
    ) -> Result<Self, InheritanceError> {
        if !scope.matches(&resource)
            || scope != DirectoryScope::for_service(&resource)
            || source_ref.as_str().is_empty()
        {
            return Err(InheritanceError::DirectoryScopeMismatch);
        }
        Ok(Self {
            resource,
            scope,
            owner,
            source_ref,
            coverage,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InheritanceHop {
    pub depth: u8,
    pub from: ResourceKey,
    pub to: ResourceKey,
    pub relation: AllowedRelation,
    pub source: EdgeSource,
    pub evidence_coverage: ScopeOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CandidateOrigin {
    Direct,
    InheritedDirect,
    ServiceOwnerDirectory,
    SharedAccountOptIn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InheritanceCandidate {
    owner: OwnerId,
    source_strategy: OwnershipStrategy,
    priority: u8,
    source_ref: SourceRef,
    direct_candidate: Option<DirectCandidate>,
    origin: CandidateOrigin,
    hops: Box<[InheritanceHop]>,
}

impl InheritanceCandidate {
    pub fn owner(&self) -> &OwnerId {
        &self.owner
    }
    pub const fn source_strategy(&self) -> OwnershipStrategy {
        self.source_strategy
    }
    pub const fn priority(&self) -> u8 {
        self.priority
    }
    pub fn source_ref(&self) -> &SourceRef {
        &self.source_ref
    }
    pub fn direct_candidate(&self) -> Option<&DirectCandidate> {
        self.direct_candidate.as_ref()
    }
    pub const fn origin(&self) -> CandidateOrigin {
        self.origin
    }
    pub fn hops(&self) -> &[InheritanceHop] {
        &self.hops
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InheritanceUnknownReason {
    Direct(UnknownReason),
    IncompleteRelationEvidence,
    UnsupportedRelation,
    RelationNotAllowed,
    ApplicationMembershipUnresolved,
    MissingServiceOwnerFact,
    HopLimitReached,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnknownEvidenceKind {
    Direct {
        reason: UnknownReason,
        coverage: TagCoverage,
        source: Option<TagSource>,
    },
    Relation {
        reason: InheritanceUnknownReason,
        relation: Option<Relation>,
        coverage: ScopeOutcome,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownEvidence {
    pub resource: ResourceKey,
    pub kind: UnknownEvidenceKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InheritanceConflictReason {
    EqualPrecedenceOwners,
    CycleDetected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InheritanceOutcome {
    Owner {
        selected: InheritanceCandidate,
        corroborating_candidates: Box<[InheritanceCandidate]>,
        lower_candidates: Box<[InheritanceCandidate]>,
        unsupported_relations: Box<[Relation]>,
    },
    InheritedServiceOwner {
        owner: OwnerId,
        source_strategy: OwnershipStrategy,
        priority: u8,
        hops: Box<[InheritanceHop]>,
        source_ref: SourceRef,
        evidence_coverage: ScopeOutcome,
        corroborating_candidates: Box<[InheritanceCandidate]>,
        lower_candidates: Box<[InheritanceCandidate]>,
        unsupported_relations: Box<[Relation]>,
    },
    Inherited {
        selected: InheritanceCandidate,
        corroborating_candidates: Box<[InheritanceCandidate]>,
        lower_candidates: Box<[InheritanceCandidate]>,
        unsupported_relations: Box<[Relation]>,
    },
    Unowned {
        visited: Box<[ResourceKey]>,
    },
    Unknown {
        known_candidates: Box<[InheritanceCandidate]>,
        evidence: Box<[UnknownEvidence]>,
        unsupported_relations: Box<[Relation]>,
    },
    Conflicting {
        candidates: Box<[InheritanceCandidate]>,
        reason: InheritanceConflictReason,
        cycle: Option<Box<[ResourceKey]>>,
        evidence: Box<[UnknownEvidence]>,
    },
    NotAssigned {
        reason: AccountClass,
        suppressed_candidates: Box<[InheritanceCandidate]>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum InheritanceError {
    #[error(transparent)]
    Direct(#[from] DirectError),
    #[error("invalid inheritance query")]
    InvalidQuery,
    #[error("inheritance input exceeds its bound")]
    InputLimit,
    #[error("inheritance traversal work limit exceeded")]
    WorkLimit,
    #[error("maximum relation hops is {MAX_RELATION_HOPS}; got {requested}")]
    TooManyHops { requested: u8 },
    #[error("directory evidence does not match its service scope")]
    DirectoryScopeMismatch,
    #[error("ownership policy does not provide the required strategy")]
    InvalidPolicy,
    #[error("allocation failed while traversing ownership evidence")]
    Allocation,
}

pub struct InheritanceQuery<'a> {
    pub resource: &'a ResourceKey,
    pub account_class: AccountClass,
    pub allowed_relations: &'a [AllowedRelation],
    pub graph_coverage: ScopeOutcome,
    pub max_hops: u8,
    pub policy: &'a OwnershipPolicy,
    pub edges: &'a [InheritanceEdge],
    pub direct_owner_queries: &'a [DirectOwnerQuery<'a>],
    pub directory_facts: &'a [ServiceOwnerDirectoryFact],
    pub shared_opt_in: Option<&'a SharedAccountOptIn>,
    pub application_groups: Option<&'a ApplicationGroupingOutcome>,
}

struct WalkState {
    resource: ResourceKey,
    path: Vec<ResourceKey>,
    hops: Vec<InheritanceHop>,
}

#[derive(Default)]
struct WalkResult {
    candidates: Vec<InheritanceCandidate>,
    evidence: Vec<UnknownEvidence>,
    unsupported_relations: Vec<Relation>,
    visited: Vec<ResourceKey>,
    cycle: Option<Vec<ResourceKey>>,
}

pub fn resolve_inherited_owner(
    query: &InheritanceQuery<'_>,
) -> Result<InheritanceOutcome, InheritanceError> {
    validate_query(query)?;
    let mut result = walk(query)?;
    if result.cycle.is_none() {
        add_shared_opt_in(query, &mut result)?;
    }
    results::canonicalize(&mut result);
    finish(query, result)
}

fn validate_query(query: &InheritanceQuery<'_>) -> Result<(), InheritanceError> {
    if query.max_hops > MAX_RELATION_HOPS {
        return Err(InheritanceError::TooManyHops {
            requested: query.max_hops,
        });
    }
    if query.edges.len() > MAX_INHERITANCE_EDGES
        || query.directory_facts.len() > MAX_INHERITANCE_EDGES
        || query.direct_owner_queries.len() > MAX_INHERITANCE_EDGES
        || query.allowed_relations.len() > 5
    {
        return Err(InheritanceError::InputLimit);
    }
    let _ = query_work(query)?;
    if query.direct_owner_queries.iter().any(|input| {
        input
            .tag_observation
            .is_some_and(|observation| observation.resource != input.resource)
    }) || has_duplicate(query.allowed_relations)
        || has_duplicate_directs(query.direct_owner_queries)?
    {
        return Err(InheritanceError::InvalidQuery);
    }
    if query.directory_facts.iter().any(|fact| {
        !fact.scope.matches(&fact.service)
            || fact.scope != DirectoryScope::for_service(&fact.service)
    }) || query
        .shared_opt_in
        .is_some_and(|fact| !fact.scope.matches(&fact.resource) || fact.resource != *query.resource)
    {
        return Err(InheritanceError::DirectoryScopeMismatch);
    }
    Ok(())
}

fn has_duplicate<T: Eq>(values: &[T]) -> bool {
    values
        .iter()
        .enumerate()
        .any(|(index, value)| values.iter().take(index).any(|earlier| earlier == value))
}

fn has_duplicate_directs(values: &[DirectOwnerQuery<'_>]) -> Result<bool, InheritanceError> {
    let mut resources = Vec::new();
    resources
        .try_reserve(values.len())
        .map_err(|_| InheritanceError::Allocation)?;
    resources.extend(values.iter().map(|input| input.resource));
    resources.sort_unstable();
    Ok(resources
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left == right)))
}

fn query_work(query: &InheritanceQuery<'_>) -> Result<usize, InheritanceError> {
    let combined = query
        .edges
        .len()
        .checked_add(query.directory_facts.len())
        .and_then(|work| work.checked_add(query.direct_owner_queries.len()))
        .ok_or(InheritanceError::InputLimit)?;
    if combined > MAX_INHERITANCE_WORK {
        return Err(InheritanceError::InputLimit);
    }
    Ok(combined)
}

fn walk(query: &InheritanceQuery<'_>) -> Result<WalkResult, InheritanceError> {
    let mut queue = VecDeque::new();
    queue
        .try_reserve(1)
        .map_err(|_| InheritanceError::Allocation)?;
    let mut path = Vec::new();
    path.try_reserve(1)
        .map_err(|_| InheritanceError::Allocation)?;
    path.push(query.resource.clone());
    queue.push_back(WalkState {
        resource: query.resource.clone(),
        path,
        hops: Vec::new(),
    });
    let mut result = WalkResult::default();
    add_graph_unknown(query, &mut result)?;
    let mut direct_index: Vec<&DirectOwnerQuery<'_>> = Vec::new();
    direct_index
        .try_reserve(query.direct_owner_queries.len())
        .map_err(|_| InheritanceError::Allocation)?;
    direct_index.extend(query.direct_owner_queries.iter());
    direct_index.sort_unstable_by(|left, right| left.resource.cmp(right.resource));
    let mut edge_index: Vec<&InheritanceEdge> = Vec::new();
    edge_index
        .try_reserve(query.edges.len())
        .map_err(|_| InheritanceError::Allocation)?;
    edge_index.extend(query.edges.iter());
    edge_index.sort_unstable_by(|left, right| traversal::edge_order(left, right));
    let mut directory_index: Vec<&ServiceOwnerDirectoryFact> = Vec::new();
    directory_index
        .try_reserve(query.directory_facts.len())
        .map_err(|_| InheritanceError::Allocation)?;
    directory_index.extend(query.directory_facts.iter());
    directory_index.sort_unstable_by(|left, right| {
        left.service
            .cmp(&right.service)
            .then_with(|| left.owner_resource.cmp(&right.owner_resource))
            .then_with(|| left.source.as_str().cmp(right.source.as_str()))
    });
    let mut work = 0usize;
    let mut states = 0usize;
    while let Some(state) = queue.pop_front() {
        states = states.checked_add(1).ok_or(InheritanceError::WorkLimit)?;
        if states > MAX_INHERITANCE_STATES {
            return Err(InheritanceError::WorkLimit);
        }
        record_visited(&mut result, &state.resource)?;
        collect_direct(query, &state, &direct_index, &mut result, &mut work)?;
        let mut context =
            traversal::TraversalContext::new(&directory_index, &mut queue, &mut result, &mut work);
        traversal::follow_edges(query, &state, &edge_index, &mut context)?;
        if result.cycle.is_some() {
            return Ok(result);
        }
    }
    Ok(result)
}

fn add_graph_unknown(
    query: &InheritanceQuery<'_>,
    result: &mut WalkResult,
) -> Result<(), InheritanceError> {
    if query.graph_coverage == ScopeOutcome::Complete {
        return Ok(());
    }
    result
        .evidence
        .try_reserve(1)
        .map_err(|_| InheritanceError::Allocation)?;
    result.evidence.push(UnknownEvidence {
        resource: query.resource.clone(),
        kind: UnknownEvidenceKind::Relation {
            reason: InheritanceUnknownReason::IncompleteRelationEvidence,
            relation: None,
            coverage: query.graph_coverage,
        },
    });
    Ok(())
}

fn record_visited(result: &mut WalkResult, resource: &ResourceKey) -> Result<(), InheritanceError> {
    if !result.visited.iter().any(|seen| seen == resource) {
        if result.visited.len() >= MAX_INHERITANCE_STATES {
            return Err(InheritanceError::WorkLimit);
        }
        result
            .visited
            .try_reserve(1)
            .map_err(|_| InheritanceError::Allocation)?;
        result.visited.push(resource.clone());
    }
    Ok(())
}

fn charge_work(work: &mut usize) -> Result<(), InheritanceError> {
    *work = work.checked_add(1).ok_or(InheritanceError::WorkLimit)?;
    if *work > MAX_INHERITANCE_WORK {
        return Err(InheritanceError::WorkLimit);
    }
    Ok(())
}

fn collect_direct(
    query: &InheritanceQuery<'_>,
    state: &WalkState,
    direct_index: &[&DirectOwnerQuery<'_>],
    result: &mut WalkResult,
    work: &mut usize,
) -> Result<(), InheritanceError> {
    charge_work(work)?;
    let input = direct_index
        .binary_search_by(|candidate| candidate.resource.cmp(&state.resource))
        .ok()
        .and_then(|index| direct_index.get(index).copied());
    let Some(input) = input else {
        return push_direct_unknown(
            result,
            state,
            UnknownReason::MissingResourceObservation,
            TagCoverage::Unobserved,
            None,
        );
    };
    match resolve_direct_owner(input, query.policy)? {
        OwnerResolution::Owner {
            selected,
            conflicts,
            coverage,
            source,
        } => {
            add_direct_candidate(query, state, selected, result)?;
            for conflict in conflicts.iter() {
                for candidate in conflict.lower_candidates.iter() {
                    add_direct_candidate(query, state, candidate.clone(), result)?;
                }
            }
            if coverage != TagCoverage::Complete {
                push_direct_unknown(
                    result,
                    state,
                    tag_unknown_reason(coverage),
                    coverage,
                    source,
                )?;
            }
        }
        OwnerResolution::Unowned { .. } => {}
        OwnerResolution::Unknown {
            reason,
            coverage,
            source,
        } => {
            push_direct_unknown(result, state, reason, coverage, source)?;
        }
        OwnerResolution::Conflicting {
            candidates,
            coverage,
            source,
            ..
        } => {
            for candidate in candidates.iter() {
                add_direct_candidate(query, state, candidate.clone(), result)?;
            }
            if coverage != TagCoverage::Complete {
                push_direct_unknown(
                    result,
                    state,
                    tag_unknown_reason(coverage),
                    coverage,
                    source,
                )?;
            }
        }
    }
    Ok(())
}

fn tag_unknown_reason(coverage: TagCoverage) -> UnknownReason {
    match coverage {
        TagCoverage::Complete => UnknownReason::MissingResourceObservation,
        TagCoverage::Partial => UnknownReason::TagReadPartial,
        TagCoverage::Failed => UnknownReason::TagReadFailed,
        TagCoverage::Unobserved => UnknownReason::TagReadUnobserved,
    }
}

fn push_direct_unknown(
    result: &mut WalkResult,
    state: &WalkState,
    reason: UnknownReason,
    coverage: TagCoverage,
    source: Option<TagSource>,
) -> Result<(), InheritanceError> {
    if result.evidence.len() >= MAX_INHERITANCE_OUTPUT_ITEMS {
        return Err(InheritanceError::WorkLimit);
    }
    result
        .evidence
        .try_reserve(1)
        .map_err(|_| InheritanceError::Allocation)?;
    result.evidence.push(UnknownEvidence {
        resource: state.resource.clone(),
        kind: UnknownEvidenceKind::Direct {
            reason,
            coverage,
            source,
        },
    });
    Ok(())
}

fn owner_priority(
    policy: &OwnershipPolicy,
    strategy: OwnershipStrategy,
) -> Result<u8, InheritanceError> {
    policy
        .rank_of(strategy)
        .map(|priority| priority.rank())
        .ok_or(InheritanceError::InvalidPolicy)
}

fn add_direct_candidate(
    query: &InheritanceQuery<'_>,
    state: &WalkState,
    candidate: DirectCandidate,
    result: &mut WalkResult,
) -> Result<(), InheritanceError> {
    if query.account_class == AccountClass::Shared && state.resource != *query.resource {
        return Ok(());
    }
    let priority = owner_priority(query.policy, candidate.strategy)?;
    if result.candidates.len() >= MAX_INHERITANCE_OUTPUT_ITEMS {
        return Err(InheritanceError::WorkLimit);
    }
    result
        .candidates
        .try_reserve(1)
        .map_err(|_| InheritanceError::Allocation)?;
    result.candidates.push(InheritanceCandidate {
        owner: candidate.owner.clone(),
        source_strategy: candidate.strategy,
        priority,
        source_ref: candidate.provenance.source_ref.clone(),
        direct_candidate: Some(candidate),
        origin: if state.hops.is_empty() {
            CandidateOrigin::Direct
        } else {
            CandidateOrigin::InheritedDirect
        },
        hops: state.hops.clone().into_boxed_slice(),
    });
    Ok(())
}

fn collect_directory(
    query: &InheritanceQuery<'_>,
    state: &WalkState,
    edge: &InheritanceEdge,
    depth: u8,
    directory_index: &[&ServiceOwnerDirectoryFact],
    result: &mut WalkResult,
    work: &mut usize,
) -> Result<(), InheritanceError> {
    let compare_fact = |fact: &&ServiceOwnerDirectoryFact| {
        fact.service
            .cmp(&edge.from)
            .then_with(|| fact.owner_resource.cmp(&edge.to))
            .then_with(|| fact.source.as_str().cmp(edge.source.as_str()))
    };
    let start = directory_index.partition_point(|fact| compare_fact(fact).is_lt());
    let end = directory_index.partition_point(|fact| compare_fact(fact).is_le());
    let Some(facts) = directory_index.get(start..end) else {
        return Err(InheritanceError::InvalidQuery);
    };
    let mut matched = false;
    for fact in facts {
        charge_work(work)?;
        if !fact.scope.matches(&fact.service)
            || fact.scope != DirectoryScope::for_service(&fact.service)
        {
            continue;
        }
        matched = true;
        match decision::service_owner_decision_code(
            edge.coverage == ScopeOutcome::Complete,
            true,
            fact.coverage == ScopeOutcome::Complete,
        ) {
            decision::OWNER_FACT_COMPLETE => {
                add_directory_candidate(query, state, fact, edge, depth, result)?
            }
            decision::OWNER_FACT_INCOMPLETE => traversal::push_relation_unknown(
                result,
                &edge.from,
                InheritanceUnknownReason::IncompleteRelationEvidence,
                None,
                fact.coverage,
            )?,
            decision::OWNER_FACT_MISSING => return Err(InheritanceError::InvalidQuery),
            _ => return Err(InheritanceError::InvalidQuery),
        }
    }
    if !matched {
        traversal::push_relation_unknown(
            result,
            &edge.from,
            InheritanceUnknownReason::MissingServiceOwnerFact,
            None,
            edge.coverage,
        )?;
    }
    Ok(())
}

fn inherited_service_owner_outcome(
    selected: InheritanceCandidate,
    corroborating_candidates: Box<[InheritanceCandidate]>,
    lower_candidates: Box<[InheritanceCandidate]>,
    unsupported_relations: Box<[Relation]>,
) -> InheritanceOutcome {
    match selected.origin {
        CandidateOrigin::Direct => InheritanceOutcome::Owner {
            selected,
            corroborating_candidates,
            lower_candidates,
            unsupported_relations,
        },
        CandidateOrigin::ServiceOwnerDirectory => InheritanceOutcome::InheritedServiceOwner {
            owner: selected.owner,
            source_strategy: selected.source_strategy,
            priority: selected.priority,
            hops: selected.hops,
            source_ref: selected.source_ref,
            evidence_coverage: ScopeOutcome::Complete,
            corroborating_candidates,
            lower_candidates,
            unsupported_relations,
        },
        CandidateOrigin::InheritedDirect | CandidateOrigin::SharedAccountOptIn => {
            InheritanceOutcome::Inherited {
                selected,
                corroborating_candidates,
                lower_candidates,
                unsupported_relations,
            }
        }
    }
}

fn add_directory_candidate(
    query: &InheritanceQuery<'_>,
    state: &WalkState,
    fact: &ServiceOwnerDirectoryFact,
    edge: &InheritanceEdge,
    depth: u8,
    result: &mut WalkResult,
) -> Result<(), InheritanceError> {
    let priority = owner_priority(query.policy, OwnershipStrategy::Directory)?;
    let mut hops = state.hops.clone();
    hops.try_reserve(1)
        .map_err(|_| InheritanceError::Allocation)?;
    hops.push(InheritanceHop {
        depth,
        from: edge.from.clone(),
        to: edge.to.clone(),
        relation: AllowedRelation::ServiceOwner,
        source: edge.source,
        evidence_coverage: edge.coverage,
    });
    if result.candidates.len() >= MAX_INHERITANCE_OUTPUT_ITEMS {
        return Err(InheritanceError::WorkLimit);
    }
    result
        .candidates
        .try_reserve(1)
        .map_err(|_| InheritanceError::Allocation)?;
    result.candidates.push(InheritanceCandidate {
        owner: fact.owner.clone(),
        source_strategy: OwnershipStrategy::Directory,
        priority,
        source_ref: fact.source_ref.clone(),
        direct_candidate: None,
        origin: CandidateOrigin::ServiceOwnerDirectory,
        hops: hops.into_boxed_slice(),
    });
    Ok(())
}

fn finish(
    query: &InheritanceQuery<'_>,
    mut result: WalkResult,
) -> Result<InheritanceOutcome, InheritanceError> {
    if let Some(cycle) = result.cycle.take() {
        return Ok(InheritanceOutcome::Conflicting {
            candidates: result.candidates.into_boxed_slice(),
            reason: InheritanceConflictReason::CycleDetected,
            cycle: Some(cycle.into_boxed_slice()),
            evidence: result.evidence.into_boxed_slice(),
        });
    }
    finish_candidates(query.account_class, result)
}

fn add_shared_opt_in(
    query: &InheritanceQuery<'_>,
    result: &mut WalkResult,
) -> Result<(), InheritanceError> {
    if query.account_class != AccountClass::Shared {
        return Ok(());
    }
    let Some(opt_in) = query.shared_opt_in.filter(|fact| {
        fact.resource == *query.resource
            && fact.scope == DirectoryScope::for_service(query.resource)
    }) else {
        return Ok(());
    };
    if opt_in.coverage != ScopeOutcome::Complete {
        return traversal::push_relation_unknown(
            result,
            query.resource,
            InheritanceUnknownReason::IncompleteRelationEvidence,
            None,
            opt_in.coverage,
        );
    }
    let priority = owner_priority(query.policy, OwnershipStrategy::OptInNaming)?;
    if result
        .candidates
        .iter()
        .any(|candidate| candidate.origin == CandidateOrigin::SharedAccountOptIn)
    {
        return Err(InheritanceError::InvalidQuery);
    }
    if result.candidates.len() >= MAX_INHERITANCE_OUTPUT_ITEMS {
        return Err(InheritanceError::WorkLimit);
    }
    result
        .candidates
        .try_reserve(1)
        .map_err(|_| InheritanceError::Allocation)?;
    result.candidates.push(InheritanceCandidate {
        owner: opt_in.owner.clone(),
        source_strategy: OwnershipStrategy::OptInNaming,
        priority,
        source_ref: opt_in.source_ref.clone(),
        direct_candidate: None,
        origin: CandidateOrigin::SharedAccountOptIn,
        hops: Box::new([]),
    });
    Ok(())
}

fn finish_candidates(
    account_class: AccountClass,
    result: WalkResult,
) -> Result<InheritanceOutcome, InheritanceError> {
    if !result.evidence.is_empty() {
        return Ok(InheritanceOutcome::Unknown {
            known_candidates: result.candidates.into_boxed_slice(),
            evidence: result.evidence.into_boxed_slice(),
            unsupported_relations: result.unsupported_relations.into_boxed_slice(),
        });
    }
    if account_class == AccountClass::Shared {
        return finish_shared(result.candidates, result.unsupported_relations);
    }
    if result.candidates.is_empty() {
        return Ok(InheritanceOutcome::Unowned {
            visited: result.visited.into_boxed_slice(),
        });
    }
    select_candidates(result.candidates, result.unsupported_relations)
}

fn finish_shared(
    candidates: Vec<InheritanceCandidate>,
    unsupported_relations: Vec<Relation>,
) -> Result<InheritanceOutcome, InheritanceError> {
    let mut permitted = Vec::new();
    let mut suppressed = Vec::new();
    let mut seen_opt_in = false;
    for candidate in candidates {
        let opted_in = candidate.origin == CandidateOrigin::SharedAccountOptIn;
        if opted_in {
            if seen_opt_in {
                return Err(InheritanceError::InvalidQuery);
            }
            seen_opt_in = true;
        }
        let assignment_permitted = decision::assignment_evidence_allowed(true, true, opted_in);
        match decision::shared_assignment_code(true, assignment_permitted) {
            0 => suppressed.push(candidate),
            1 => permitted.push(candidate),
            _ => return Err(InheritanceError::InvalidQuery),
        }
    }
    if permitted.is_empty() {
        return Ok(InheritanceOutcome::NotAssigned {
            reason: AccountClass::Shared,
            suppressed_candidates: suppressed.into_boxed_slice(),
        });
    }
    let outcome = select_candidates(permitted, unsupported_relations)?;
    attach_suppressed(outcome, suppressed)
}

fn attach_suppressed(
    outcome: InheritanceOutcome,
    suppressed: Vec<InheritanceCandidate>,
) -> Result<InheritanceOutcome, InheritanceError> {
    match outcome {
        InheritanceOutcome::Owner {
            selected,
            corroborating_candidates,
            lower_candidates,
            unsupported_relations,
        } => Ok(InheritanceOutcome::Owner {
            selected,
            corroborating_candidates,
            lower_candidates: chain_candidates(lower_candidates, suppressed)?,
            unsupported_relations,
        }),
        InheritanceOutcome::InheritedServiceOwner {
            owner,
            source_strategy,
            priority,
            hops,
            source_ref,
            evidence_coverage,
            corroborating_candidates,
            lower_candidates,
            unsupported_relations,
        } => Ok(InheritanceOutcome::InheritedServiceOwner {
            owner,
            source_strategy,
            priority,
            hops,
            source_ref,
            evidence_coverage,
            corroborating_candidates,
            lower_candidates: chain_candidates(lower_candidates, suppressed)?,
            unsupported_relations,
        }),
        InheritanceOutcome::Inherited {
            selected,
            corroborating_candidates,
            lower_candidates,
            unsupported_relations,
        } => Ok(InheritanceOutcome::Inherited {
            selected,
            corroborating_candidates,
            lower_candidates: chain_candidates(lower_candidates, suppressed)?,
            unsupported_relations,
        }),
        InheritanceOutcome::Conflicting {
            candidates,
            reason,
            cycle,
            evidence,
        } => Ok(InheritanceOutcome::Conflicting {
            candidates: chain_candidates(candidates, suppressed)?,
            reason,
            cycle,
            evidence,
        }),
        other => Ok(other),
    }
}

fn chain_candidates(
    left: Box<[InheritanceCandidate]>,
    right: Vec<InheritanceCandidate>,
) -> Result<Box<[InheritanceCandidate]>, InheritanceError> {
    let capacity = left
        .len()
        .checked_add(right.len())
        .ok_or(InheritanceError::WorkLimit)?;
    let mut combined = left.into_vec();
    combined
        .try_reserve(capacity.saturating_sub(combined.len()))
        .map_err(|_| InheritanceError::Allocation)?;
    combined.extend(right);
    Ok(combined.into_boxed_slice())
}

fn select_candidates(
    mut candidates: Vec<InheritanceCandidate>,
    unsupported_relations: Vec<Relation>,
) -> Result<InheritanceOutcome, InheritanceError> {
    candidates.sort_by(results::candidate_order);
    let Some(selected) = candidates.first().cloned() else {
        return Err(InheritanceError::InvalidQuery);
    };
    if candidates
        .iter()
        .take_while(|candidate| candidate.priority == selected.priority)
        .any(|candidate| {
            super::owner::decision::candidate_relation_code(
                selected.priority,
                candidate.priority,
                candidate.owner == selected.owner,
            ) == super::owner::decision::CANDIDATE_CONFLICTS
        })
    {
        return Ok(InheritanceOutcome::Conflicting {
            candidates: candidates.into_boxed_slice(),
            reason: InheritanceConflictReason::EqualPrecedenceOwners,
            cycle: None,
            evidence: Box::new([]),
        });
    }
    let mut corroborating = Vec::new();
    let mut lower = Vec::new();
    for candidate in candidates.into_iter().skip(1) {
        if candidate.priority == selected.priority {
            corroborating.push(candidate);
        } else {
            lower.push(candidate);
        }
    }
    Ok(inherited_service_owner_outcome(
        selected,
        corroborating.into_boxed_slice(),
        lower.into_boxed_slice(),
        unsupported_relations.into_boxed_slice(),
    ))
}
