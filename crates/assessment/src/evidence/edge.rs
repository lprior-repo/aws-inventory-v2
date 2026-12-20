use std::cmp::Ordering;
use std::mem::size_of;

#[cfg(inventory_verus)]
use vstd::prelude::*;

use inventory_core::inventory::ScopeOutcome;

use crate::snapshot::s05::{
    Endpoint, EndpointEvidenceSet, MAX_SECTION_ENTRIES, ReferenceOutcome, Resolution,
    ResolutionStatus,
};
use crate::snapshot::s06::{AuthorityScope, AuthoritySnapshot, RecordOutcome, SweepOutcome};

#[path = "edge/decision.rs"]
mod decision;
#[path = "edge/types.rs"]
mod types;

pub use types::{NeighborhoodDecision, ReferenceState, ScopeState};

pub const MAX_REVERSE_REFERENCES: usize = 16_384;
pub const MAX_SCOPE_OUTCOMES: usize = crate::snapshot::s06::MAX_SCOPES;
pub const MAX_INDEX_STORAGE_BYTES: usize = 67_108_864;
const MAX_INDEXED_SCOPE_OUTCOMES: usize = MAX_SCOPE_OUTCOMES * MAX_SCOPE_OUTCOMES;

#[derive(Clone, Copy, Debug)]
struct IndexedScope<'scope, 'data> {
    target: Endpoint<'data>,
    expected_count: usize,
    outcomes: &'scope [ScopeOutcome],
    source: Option<&'scope ReferenceOutcome<'data>>,
    authority: Option<(&'scope AuthoritySnapshot<'data>, usize, u32)>,
    state: ScopeState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeCompleteness {
    Complete,
    Partial,
}

impl std::fmt::Debug for NativeAuthorityEvidence<'_, '_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NativeAuthorityEvidence")
            .finish_non_exhaustive()
    }
}

pub struct NativeAuthorityEvidence<'scope, 'data> {
    evidence: &'scope EndpointEvidenceSet<'data>,
    authority: &'scope AuthoritySnapshot<'data>,
}

impl<'scope, 'data> NativeAuthorityEvidence<'scope, 'data> {
    pub fn new(evidence: &'scope EndpointEvidenceSet<'data>) -> Result<Self, EdgeIndexError> {
        let authority = evidence
            .native_authority()
            .ok_or(EdgeIndexError::InvalidScopeEvidence)?;
        validate_authority_snapshot(authority)?;
        Ok(Self {
            evidence,
            authority,
        })
    }

    fn member_for(&self, target: Endpoint<'_>, requested_scope: usize) -> Option<u32> {
        let resource = self.evidence.native_member_index(target)?;
        let scope = self.authority.scopes.get(requested_scope)?;
        (crate::snapshot::s06::persisted_scope_identity(scope.key)
            == Some((target.account(), target.region()))
            && authority_scope_has_current_member(self.authority, requested_scope, resource))
        .then_some(resource)
    }

    fn matches_scope(&self, scope: &ScopeEvidence<'scope, 'data>) -> bool {
        let Some(scope_index) = scope.native_member_scope else {
            return false;
        };
        self.member_for(scope.target, scope_index)
            .zip(scope.authority)
            .is_some_and(|(member, (authority, stored_scope, stored_member))| {
                std::ptr::eq(self.authority, authority)
                    && stored_scope == scope_index
                    && stored_member == member
            })
    }

    fn admits_empty_target_scope(&self, scope: &ScopeEvidence<'scope, 'data>) -> bool {
        self.matches_scope(scope)
            && scope.source.is_none()
            && scope.expected_count == 0
            && scope.outcomes.is_empty()
            && scope.state == ScopeState::Complete
    }
}

/// The service, operation, and resource kind sealed by an authority scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthorityPolicy<'a> {
    pub service: &'a str,
    pub operation: &'a str,
    pub kind: &'a str,
}

/// Resource- and neighborhood-bound authority evidence produced by `EdgeIndex`.
///
/// All fields are private and are copied from the same trusted `Neighborhood`. In particular,
/// this is not a capability that can be manufactured from an arbitrary `AuthorityScope` or from
/// caller-supplied assessment rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthorityBinding<'query, 'index, 'data, 'scope> {
    target: Endpoint<'data>,
    authority: &'scope AuthoritySnapshot<'data>,
    scope_index: usize,
    resource_index: u32,
    policy: Option<AuthorityPolicy<'data>>,
    expected_count: Option<usize>,
    outcomes: Option<&'scope [ScopeOutcome]>,
    source: Option<&'scope ReferenceOutcome<'data>>,
    forward: &'query [&'index ReferenceOutcome<'data>],
    reverse: &'query [ReverseReference<'index, 'data>],
    reference_state: ReferenceState,
    scope_state: ScopeState,
    decision: NeighborhoodDecision,
    ambiguous_claims: usize,
    missing_scope: bool,
}

impl<'query, 'index, 'data, 'scope> AuthorityBinding<'query, 'index, 'data, 'scope> {
    pub fn scope(&self) -> Option<&'scope AuthorityScope<'data>> {
        self.authority.scopes.get(self.scope_index)
    }

    pub fn policy(&self) -> Option<AuthorityPolicy<'data>> {
        self.policy
    }

    pub(crate) fn complete_for(&self, target: Endpoint<'_>) -> bool {
        self.target == target
            && self.authority.scopes.get(self.scope_index).is_some_and(|scope| {
                authority_scope_complete(scope)
                    && authority_scope_has_current_member(
                        self.authority,
                        self.scope_index,
                        self.resource_index,
                    )
            })
    }

    pub(crate) fn matches_assessment(
        &self,
        assessment: &NeighborhoodAssessment<'query, 'index, 'data, 'scope>,
    ) -> bool {
        fn same_option_reference<T>(left: Option<&T>, right: Option<&T>) -> bool {
            match (left, right) {
                (Some(left), Some(right)) => std::ptr::eq(left, right),
                (None, None) => true,
                _ => false,
            }
        }
        fn same_option_slice<T>(left: Option<&[T]>, right: Option<&[T]>) -> bool {
            match (left, right) {
                (Some(left), Some(right)) => std::ptr::eq(left, right),
                (None, None) => true,
                _ => false,
            }
        }

        assessment.identity == NeighborhoodIdentity::from_endpoint(self.target)
            && self.expected_count == assessment.expected_scope_count
            && same_option_slice(self.outcomes, assessment.scope_outcomes)
            && same_option_reference(self.source, assessment.scope_source)
            && same_option_reference(self.scope(), assessment.authority_scope)
            && std::ptr::eq(self.forward, assessment.forward)
            && std::ptr::eq(self.reverse, assessment.reverse)
            && self.reference_state == assessment.reference_state
            && self.scope_state == assessment.scope_state
            && self.decision == assessment.decision
            && self.ambiguous_claims == assessment.ambiguous_claims
            && self.missing_scope == assessment.missing_scope
    }
}

fn authority_policy<'data>(
    target: Endpoint<'data>,
    scope: &AuthorityScope<'data>,
) -> Option<AuthorityPolicy<'data>> {
    // Validate the complete key with the snapshot decoder, then read its four length-prefixed
    // identity components. The latter are not exposed by the older account/region helper.
    crate::snapshot::s06::persisted_scope_identity(scope.key)?;
    let mut cursor = scope.key;
    let mut parts = [&""; 4];
    for part in &mut parts {
        let length = u32::from_be_bytes(cursor.get(..4)?.try_into().ok()?) as usize;
        cursor = cursor.get(4..)?;
        *part = std::str::from_utf8(cursor.get(..length)?).ok()?;
        cursor = cursor.get(length..)?;
    }
    Some(AuthorityPolicy {
        service: parts[2],
        operation: parts[3],
        kind: target.kind(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeighborhoodIdentity<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
}

impl<'a> NeighborhoodIdentity<'a> {
    pub fn from_endpoint(endpoint: Endpoint<'a>) -> Self {
        Self {
            account: endpoint.account(),
            region: endpoint.region(),
            kind: endpoint.kind(),
            id: endpoint.id(),
        }
    }

    pub fn account(&self) -> &'a str {
        self.account
    }
    pub fn region(&self) -> &'a str {
        self.region
    }
    pub fn kind(&self) -> &'a str {
        self.kind
    }
    pub fn id(&self) -> &'a str {
        self.id
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeighborhoodAssessment<'query, 'index, 'data, 'scope> {
    pub identity: NeighborhoodIdentity<'data>,
    pub forward: &'query [&'index ReferenceOutcome<'data>],
    pub reverse: &'query [ReverseReference<'index, 'data>],
    pub reference_state: ReferenceState,
    pub scope_state: ScopeState,
    pub expected_scope_count: Option<usize>,
    pub scope_outcomes: Option<&'scope [ScopeOutcome]>,
    pub scope_source: Option<&'scope ReferenceOutcome<'data>>,
    pub authority_scope: Option<&'scope AuthorityScope<'data>>,
    pub authority_binding: Option<AuthorityBinding<'query, 'index, 'data, 'scope>>,
    pub decision: NeighborhoodDecision,
    pub ambiguous_claims: usize,
    pub missing_scope: bool,
}

impl<'query, 'index, 'data, 'scope> NeighborhoodAssessment<'query, 'index, 'data, 'scope> {
    fn from_neighborhood(
        endpoint: Endpoint<'data>,
        neighborhood: Neighborhood<'query, 'index, 'data, 'scope>,
    ) -> Self {
        let ambiguous_claims = neighborhood
            .forward()
            .iter()
            .filter(|outcome| matches!(outcome.claimed_resolution(), Resolution::Ambiguous(_)))
            .count();
        let decision = neighborhood.decision();
        let missing_scope = neighborhood.scope_outcomes().is_none();
        let authority_binding = neighborhood.authority.map(
            |(authority, scope_index, resource_index)| AuthorityBinding {
                target: endpoint,
                authority,
                scope_index,
                resource_index,
                policy: authority
                    .scopes
                    .get(scope_index)
                    .and_then(|scope| authority_policy(endpoint, scope)),
                expected_count: neighborhood.expected_scope_count(),
                outcomes: neighborhood.scope_outcomes(),
                source: neighborhood.scope_source(),
                forward: neighborhood.forward(),
                reverse: neighborhood.reverse(),
                reference_state: neighborhood.reference_state(),
                scope_state: neighborhood.scope_state(),
                decision,
                ambiguous_claims,
                missing_scope,
            },
        );
        Self {
            identity: NeighborhoodIdentity::from_endpoint(endpoint),
            forward: neighborhood.forward(),
            reverse: neighborhood.reverse(),
            reference_state: neighborhood.reference_state(),
            scope_state: neighborhood.scope_state(),
            expected_scope_count: neighborhood.expected_scope_count(),
            scope_outcomes: neighborhood.scope_outcomes(),
            scope_source: neighborhood.scope_source(),
            authority_scope: neighborhood.authority_scope(),
            authority_binding,
            decision,
            ambiguous_claims,
            missing_scope,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EdgeIndexError {
    #[error("edge index count limit exceeded")]
    CountLimit,
    #[error("edge index storage limit exceeded")]
    StorageLimit,
    #[error("edge index allocation failed")]
    Allocation,
    #[error("duplicate target scope evidence")]
    DuplicateScope,
    #[error("scope evidence must be bound to its exact source outcome")]
    UnboundScope,
    #[error("invalid authoritative scope evidence")]
    InvalidScopeEvidence,
}

#[derive(Clone, Copy, Debug)]
pub struct ScopeEvidence<'scope, 'data> {
    target: Endpoint<'data>,
    expected_count: usize,
    outcomes: &'scope [ScopeOutcome],
    source: Option<&'scope ReferenceOutcome<'data>>,
    authority: Option<(&'scope AuthoritySnapshot<'data>, usize, u32)>,
    native_authority: Option<&'scope NativeAuthorityEvidence<'scope, 'data>>,
    native_member_scope: Option<usize>,
    state: ScopeState,
}

impl<'scope, 'data> ScopeEvidence<'scope, 'data> {
    pub fn new(
        target: Endpoint<'data>,
        expected_count: usize,
        outcomes: &'scope [ScopeOutcome],
        source: &'scope ReferenceOutcome<'data>,
    ) -> Result<Self, EdgeIndexError> {
        if expected_count > MAX_SCOPE_OUTCOMES || outcomes.len() > MAX_SCOPE_OUTCOMES {
            return Err(EdgeIndexError::CountLimit);
        }
        let linked = source.from() == target
            && matches!(
                source.resolution(),
                ResolutionStatus::VerifiedResolved | ResolutionStatus::VerifiedAmbiguous
            );
        Ok(Self {
            target,
            expected_count,
            outcomes,
            source: Some(source),
            authority: None,
            native_authority: None,
            native_member_scope: None,
            state: scope_state(expected_count, outcomes, linked, false),
        })
    }

    pub fn for_target(
        target: Endpoint<'data>,
        expected_count: usize,
        outcomes: &'scope [ScopeOutcome],
    ) -> Result<Self, EdgeIndexError> {
        if expected_count > MAX_SCOPE_OUTCOMES || outcomes.len() > MAX_SCOPE_OUTCOMES {
            return Err(EdgeIndexError::CountLimit);
        }
        Ok(Self {
            target,
            expected_count,
            outcomes,
            source: None,
            authority: None,
            native_authority: None,
            native_member_scope: None,
            state: scope_state(expected_count, outcomes, false, false),
        })
    }

    pub fn is_verified_for(&self, target: Endpoint<'_>) -> bool {
        decision::indexed_scope_admitted(self.state == ScopeState::Complete, self.target == target)
    }

    fn bind_native_authority(
        mut self,
        native: &'scope NativeAuthorityEvidence<'scope, 'data>,
        scope_index: usize,
        target_member_index: u32,
    ) -> Result<Self, EdgeIndexError> {
        let authority_scope = native
            .authority
            .scopes
            .get(scope_index)
            .filter(|scope| authority_scope_members_are_unique(scope))
            .ok_or(EdgeIndexError::InvalidScopeEvidence)?;
        let linked =
            self.source.is_some_and(|source| {
                source.from() == self.target
                    && matches!(
                        source.resolution(),
                        ResolutionStatus::VerifiedResolved | ResolutionStatus::VerifiedAmbiguous
                    )
            }) || (self.source.is_none() && self.expected_count == 0 && self.outcomes.is_empty());
        let authority_complete = authority_scope_complete(authority_scope)
            && authority_scope_has_current_member(
                native.authority,
                scope_index,
                target_member_index,
            );
        self.state = scope_state(
            self.expected_count,
            self.outcomes,
            linked,
            authority_complete,
        );
        self.authority = Some((native.authority, scope_index, target_member_index));
        self.native_authority = Some(native);
        self.native_member_scope = Some(scope_index);
        Ok(self)
    }

    pub fn for_empty_target_from_native_census(
        target: Endpoint<'data>,
        native: &'scope NativeAuthorityEvidence<'scope, 'data>,
        scope_index: usize,
    ) -> Result<Self, EdgeIndexError> {
        let target_member_index = native
            .member_for(target, scope_index)
            .ok_or(EdgeIndexError::InvalidScopeEvidence)?;
        let scope = Self::for_target(target, 0, &[])?;
        scope.bind_native_authority(native, scope_index, target_member_index)
    }

    pub fn with_native_authority(
        self,
        native: &'scope NativeAuthorityEvidence<'scope, 'data>,
        scope_index: usize,
    ) -> Result<Self, EdgeIndexError> {
        let target_member_index = native
            .member_for(self.target, scope_index)
            .ok_or(EdgeIndexError::InvalidScopeEvidence)?;
        self.bind_native_authority(native, scope_index, target_member_index)
    }

    pub fn authority_snapshot(&self) -> Option<&'scope AuthoritySnapshot<'data>> {
        self.authority.map(|(authority, _, _)| authority)
    }

    pub fn authority_scope(&self) -> Option<&'scope AuthorityScope<'data>> {
        let (authority, scope_index, _) = self.authority?;
        authority.scopes.get(scope_index)
    }

    pub fn authority_target_member_index(&self) -> Option<u32> {
        self.authority.map(|(_, _, member_index)| member_index)
    }

    pub fn selected_prefixes(&self) -> Option<(&'data str, &'scope [&'data str])> {
        selected_prefixes(self.authority_scope()?)
    }

    pub fn is_linked_to(&self, outcome: &ReferenceOutcome<'_>) -> bool {
        self.source
            .is_some_and(|source| std::ptr::eq(source, outcome))
    }

    pub fn source(&self) -> Option<&'scope ReferenceOutcome<'data>> {
        self.source
    }

    pub fn target(&self) -> Endpoint<'data> {
        self.target
    }

    pub fn expected_count(&self) -> usize {
        self.expected_count
    }

    pub fn outcomes(&self) -> &'scope [ScopeOutcome] {
        self.outcomes
    }

    pub fn state(&self) -> ScopeState {
        self.state
    }

    pub fn completeness(&self) -> ScopeCompleteness {
        scope_completeness(self.state)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ReverseReference<'index, 'data> {
    target: Endpoint<'data>,
    outcome: &'index ReferenceOutcome<'data>,
}

impl PartialEq for ReverseReference<'_, '_> {
    fn eq(&self, other: &Self) -> bool {
        self.target == other.target && std::ptr::eq(self.outcome, other.outcome)
    }
}

impl Eq for ReverseReference<'_, '_> {}

impl<'index, 'data> ReverseReference<'index, 'data> {
    pub fn target(&self) -> Endpoint<'data> {
        self.target
    }

    pub fn outcome(&self) -> &'index ReferenceOutcome<'data> {
        self.outcome
    }
}

type EndpointOffset<'data> = (Endpoint<'data>, (usize, usize), ReferenceState);

#[derive(Debug)]
pub struct EdgeIndex<'index, 'data, 'scope> {
    forward: Vec<&'index ReferenceOutcome<'data>>,
    reverse: Vec<ReverseReference<'index, 'data>>,
    forward_offsets: Vec<EndpointOffset<'data>>,
    reverse_offsets: Vec<EndpointOffset<'data>>,
    scopes: Vec<IndexedScope<'scope, 'data>>,
    reference_state: ReferenceState,
    storage_bytes: usize,
}

impl<'index, 'data> EdgeIndex<'index, 'data, 'static> {
    pub fn build(references: &'index [ReferenceOutcome<'data>]) -> Result<Self, EdgeIndexError> {
        Self::build_with_scope_evidence(references, &[])
    }
}

impl<'index, 'data, 'scope> EdgeIndex<'index, 'data, 'scope> {
    pub fn build_with_scope_evidence(
        references: &'index [ReferenceOutcome<'data>],
        scopes: &'scope [ScopeEvidence<'scope, 'data>],
    ) -> Result<Self, EdgeIndexError> {
        Self::build_from_borrowed_outcomes(references.iter(), scopes)
    }

    pub(crate) fn build_from_borrowed_outcomes(
        references: impl ExactSizeIterator<Item = &'index ReferenceOutcome<'data>> + Clone,
        scopes: &'scope [ScopeEvidence<'scope, 'data>],
    ) -> Result<Self, EdgeIndexError> {
        let (forward, reverse, reference_state) = index_borrowed_references(references)?;
        let (scopes, scope_bytes) = index_scopes(scopes, &forward)?;
        let edge_bytes = checked_add(
            edge_storage_bytes(forward.capacity(), reverse.capacity())?,
            scope_bytes,
        )?;
        if edge_bytes > MAX_INDEX_STORAGE_BYTES {
            return Err(EdgeIndexError::StorageLimit);
        }
        let forward_offsets = forward_offsets(&forward, &reverse, edge_bytes)?;
        let reverse_offsets = reverse_offsets(&forward, &reverse, &forward_offsets, edge_bytes)?;
        let storage_bytes = index_storage_bytes(
            forward.capacity(),
            reverse.capacity(),
            forward_offsets.capacity(),
            reverse_offsets.capacity(),
            scopes.capacity(),
        )?;
        Ok(Self {
            forward,
            reverse,
            forward_offsets,
            reverse_offsets,
            scopes,
            reference_state,
            storage_bytes,
        })
    }

    pub fn forward(&self, source: Endpoint<'_>) -> &[&'index ReferenceOutcome<'data>] {
        lookup(&self.forward, &self.forward_offsets, source)
    }

    pub fn reverse(&self, target: Endpoint<'_>) -> &[ReverseReference<'index, 'data>] {
        lookup(&self.reverse, &self.reverse_offsets, target)
    }

    pub fn assess(
        &self,
        endpoint: Endpoint<'data>,
    ) -> NeighborhoodAssessment<'_, 'index, 'data, 'scope> {
        NeighborhoodAssessment::from_neighborhood(endpoint, self.neighborhood(endpoint))
    }

    pub fn reference_state(&self, endpoint: Endpoint<'_>) -> ReferenceState {
        merge_endpoint_reference_states(
            offset_state(&self.forward_offsets, endpoint),
            offset_state(&self.reverse_offsets, endpoint),
        )
    }

    pub fn storage_bytes(&self) -> usize {
        self.storage_bytes
    }

    pub fn reference_completeness(&self) -> ScopeCompleteness {
        reference_completeness(self.reference_state)
    }

    pub fn neighborhood<'query>(
        &'query self,
        endpoint: Endpoint<'_>,
    ) -> Neighborhood<'query, 'index, 'data, 'scope> {
        let forward = self.forward(endpoint);
        let scope = self
            .scopes
            .binary_search_by(|scope| scope.target.cmp(&endpoint))
            .ok()
            .and_then(|index| self.scopes.get(index));
        Neighborhood {
            forward,
            reverse: self.reverse(endpoint),
            reference_state: self.reference_state_for_neighborhood(endpoint, scope),
            scope_outcomes: scope.map(|scope| scope.outcomes),
            scope_source: scope.and_then(|scope| scope.source),
            authority: scope.and_then(|scope| scope.authority),
            expected_scope_count: scope.map(|scope| scope.expected_count),
            scope_state: scope.map_or(ScopeState::Missing, |scope| scope.state),
            index_storage_bytes: self.storage_bytes,
        }
    }

    fn reference_state_for_neighborhood(
        &self,
        endpoint: Endpoint<'_>,
        scope: Option<&IndexedScope<'scope, 'data>>,
    ) -> ReferenceState {
        let forward = offset_state(&self.forward_offsets, endpoint);
        let reverse = offset_state(&self.reverse_offsets, endpoint);
        if forward.is_none()
            && reverse.is_none()
            && scope.is_some_and(|row| row.state == ScopeState::Complete)
        {
            ReferenceState::Complete
        } else {
            merge_endpoint_reference_states(forward, reverse)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Neighborhood<'query, 'index, 'data, 'scope> {
    forward: &'query [&'index ReferenceOutcome<'data>],
    reverse: &'query [ReverseReference<'index, 'data>],
    reference_state: ReferenceState,
    scope_outcomes: Option<&'scope [ScopeOutcome]>,
    scope_source: Option<&'scope ReferenceOutcome<'data>>,
    authority: Option<(&'scope AuthoritySnapshot<'data>, usize, u32)>,
    expected_scope_count: Option<usize>,
    scope_state: ScopeState,
    index_storage_bytes: usize,
}

impl<'query, 'index, 'data, 'scope> Neighborhood<'query, 'index, 'data, 'scope> {
    pub fn forward(&self) -> &'query [&'index ReferenceOutcome<'data>] {
        self.forward
    }

    pub fn reverse(&self) -> &'query [ReverseReference<'index, 'data>] {
        self.reverse
    }

    pub fn reference_state(&self) -> ReferenceState {
        self.reference_state
    }

    pub fn scope_outcomes(&self) -> Option<&'scope [ScopeOutcome]> {
        self.scope_outcomes
    }

    pub fn scope_source(&self) -> Option<&'scope ReferenceOutcome<'data>> {
        self.scope_source
    }

    pub fn expected_scope_count(&self) -> Option<usize> {
        self.expected_scope_count
    }

    pub fn authority_snapshot(&self) -> Option<&'scope AuthoritySnapshot<'data>> {
        self.authority.map(|(authority, _, _)| authority)
    }

    pub fn authority_scope(&self) -> Option<&'scope AuthorityScope<'data>> {
        let (authority, scope_index, _) = self.authority?;
        authority.scopes.get(scope_index)
    }

    pub fn authority_target_member_index(&self) -> Option<u32> {
        self.authority.map(|(_, _, member_index)| member_index)
    }

    pub fn selected_prefixes(&self) -> Option<(&'data str, &'scope [&'data str])> {
        selected_prefixes(self.authority_scope()?)
    }

    pub fn scope_state(&self) -> ScopeState {
        self.scope_state
    }

    pub fn scope_completeness(&self) -> ScopeCompleteness {
        scope_completeness(self.scope_state)
    }

    pub fn reference_completeness(&self) -> ScopeCompleteness {
        reference_completeness(self.reference_state)
    }

    pub fn storage_bytes(&self) -> usize {
        self.index_storage_bytes
    }

    pub fn decision(&self) -> NeighborhoodDecision {
        decision::neighborhood_decision(
            self.forward.len(),
            self.reverse.len(),
            self.scope_state == ScopeState::Complete,
            self.reference_state == ReferenceState::Complete,
        )
    }
}

fn index_scopes<'scope, 'data>(
    scopes: &[ScopeEvidence<'scope, 'data>],
    references: &[&ReferenceOutcome<'data>],
) -> Result<(Vec<IndexedScope<'scope, 'data>>, usize), EdgeIndexError> {
    if scopes.len() > MAX_SCOPE_OUTCOMES
        || scopes.iter().any(|scope| {
            scope.expected_count > MAX_SCOPE_OUTCOMES || scope.outcomes.len() > MAX_SCOPE_OUTCOMES
        })
    {
        return Err(EdgeIndexError::CountLimit);
    }
    let total_outcomes = scopes.iter().try_fold(0usize, |count, scope| {
        count
            .checked_add(scope.outcomes.len())
            .ok_or(EdgeIndexError::CountLimit)
    })?;
    if total_outcomes > MAX_INDEXED_SCOPE_OUTCOMES {
        return Err(EdgeIndexError::CountLimit);
    }
    let mut indexed = Vec::new();
    indexed
        .try_reserve_exact(scopes.len())
        .map_err(|_| EdgeIndexError::Allocation)?;
    if indexed.capacity() > MAX_SCOPE_OUTCOMES {
        return Err(EdgeIndexError::CountLimit);
    }
    for scope in scopes {
        let source_is_indexed = scope_source_is_indexed(scope, references);
        let linked = if let Some(native) = scope.native_authority {
            native.matches_scope(scope)
                && if scope.source.is_some() {
                    source_is_indexed
                } else {
                    native.admits_empty_target_scope(scope)
                }
        } else {
            decision::scope_reference_admitted(scope.source.is_some(), source_is_indexed)
        };
        let state = if !linked && scope.state != ScopeState::Missing {
            ScopeState::Incomplete
        } else {
            scope.state
        };
        indexed.push(IndexedScope {
            target: scope.target,
            expected_count: scope.expected_count,
            outcomes: scope.outcomes,
            source: scope.source,
            authority: scope.authority,
            state,
        });
    }
    indexed.sort_unstable_by(|left, right| left.target.cmp(&right.target));
    if indexed.windows(2).any(|pair| {
        pair.first()
            .zip(pair.get(1))
            .is_some_and(|(left, right)| left.target == right.target)
    }) {
        return Err(EdgeIndexError::DuplicateScope);
    }
    let storage_bytes = scope_index_storage_bytes(indexed.capacity())?;
    if storage_bytes > MAX_INDEX_STORAGE_BYTES {
        return Err(EdgeIndexError::StorageLimit);
    }
    Ok((indexed, storage_bytes))
}

fn scope_source_is_indexed<'scope, 'data>(
    scope: &ScopeEvidence<'scope, 'data>,
    references: &[&ReferenceOutcome<'data>],
) -> bool {
    let Some(source) = scope.source else {
        return false;
    };
    let source_endpoint = source.from();
    let start = references.partition_point(|indexed| indexed.from() < source_endpoint);
    let end = references.partition_point(|indexed| indexed.from() <= source_endpoint);
    references
        .get(start..end)
        .is_some_and(|group| group.iter().any(|indexed| std::ptr::eq(*indexed, source)))
}

fn validate_authority_snapshot(authority: &AuthoritySnapshot<'_>) -> Result<(), EdgeIndexError> {
    authority
        .validate()
        .map_err(|_| EdgeIndexError::InvalidScopeEvidence)
}

fn authority_scope_members_are_unique(authority_scope: &AuthorityScope<'_>) -> bool {
    authority_scope
        .members
        .iter()
        .enumerate()
        .all(|(index, member)| {
            authority_scope
                .members
                .get(..index)
                .is_some_and(|previous| {
                    !previous.iter().any(|candidate| {
                        candidate.child_scope == member.child_scope
                            && candidate.member_id == member.member_id
                    })
                })
        })
}

fn latest_authority_sweep<'scope, 'data>(
    authority_scope: &'scope AuthorityScope<'data>,
) -> Option<&'scope SweepOutcome<'data>> {
    authority_scope
        .sweeps
        .iter()
        .max_by_key(|sweep| sweep.sequence)
}

fn selected_prefixes<'scope, 'data>(
    authority_scope: &'scope AuthorityScope<'data>,
) -> Option<(&'data str, &'scope [&'data str])> {
    latest_authority_sweep(authority_scope)
        .map(|sweep| (sweep.sweep_id, sweep.selected_prefixes.as_slice()))
}

fn authority_scope_has_current_member(
    authority: &AuthoritySnapshot<'_>,
    scope_index: usize,
    resource_index: u32,
) -> bool {
    let Some(scope) = authority.scopes.get(scope_index) else {
        return false;
    };
    let Some(sweep) = latest_authority_sweep(scope) else {
        return false;
    };
    let member_in_scope = sweep.outcome == RecordOutcome::Complete
        && sweep.authority_complete
        && authority.retirement_members.iter().any(|member| {
            usize::try_from(member.scope) == Ok(scope_index)
                && member.resource == resource_index
                && member.evidence.missing_complete == 0
                && member.evidence.observed_sweep == sweep.sweep_id
        });
    decision::scope_authority_member_admitted(
        resource_index < authority.resource_count,
        member_in_scope,
    )
}

fn authority_scope_complete(authority_scope: &AuthorityScope<'_>) -> bool {
    latest_authority_sweep(authority_scope).is_some_and(|sweep| {
        decision::scope_authority_admitted(
            sweep.outcome == RecordOutcome::Complete,
            authority_scope_members_are_unique(authority_scope),
            sweep.selected_prefixes.len(),
            sweep.generation,
            sweep.authority_generation,
            authority_scope.sweeps.len(),
            sweep.authority_complete,
        )
    })
}

fn index_borrowed_references<'index, 'data>(
    references: impl ExactSizeIterator<Item = &'index ReferenceOutcome<'data>> + Clone,
) -> Result<
    (
        Vec<&'index ReferenceOutcome<'data>>,
        Vec<ReverseReference<'index, 'data>>,
        ReferenceState,
    ),
    EdgeIndexError,
> {
    if !decision::index_counts_admitted(
        references.len(),
        0,
        MAX_SECTION_ENTRIES,
        MAX_REVERSE_REFERENCES,
    ) {
        return Err(EdgeIndexError::CountLimit);
    }
    let requested_forward_bytes = forward_storage_bytes(references.len())?;
    if requested_forward_bytes > MAX_INDEX_STORAGE_BYTES {
        return Err(EdgeIndexError::StorageLimit);
    }
    let mut forward = Vec::new();
    forward
        .try_reserve_exact(references.len())
        .map_err(|_| EdgeIndexError::Allocation)?;
    let forward_bytes = forward_storage_bytes(forward.capacity())?;
    check_capacity(forward.capacity(), 0, 0, 0, forward_bytes)?;

    let mut reverse = Vec::new();
    let mut reverse_count = 0usize;
    let mut reference_state = if references.len() == 0 {
        ReferenceState::UnverifiedClaim
    } else {
        ReferenceState::Complete
    };
    for outcome in references {
        reference_state = merge_reference_state(reference_state, reference_state_of(outcome));
        index_one(outcome, &mut forward, &mut reverse, &mut reverse_count)?;
    }
    forward.sort_unstable_by(|left, right| endpoint_order(left.from(), right.from()));
    reverse.sort_unstable_by(|left, right| endpoint_order(left.target, right.target));
    Ok((forward, reverse, reference_state))
}

fn index_one<'index, 'data>(
    outcome: &'index ReferenceOutcome<'data>,
    forward: &mut Vec<&'index ReferenceOutcome<'data>>,
    reverse: &mut Vec<ReverseReference<'index, 'data>>,
    reverse_count: &mut usize,
) -> Result<(), EdgeIndexError> {
    let target_count = match outcome.claimed_resolution() {
        Resolution::Resolved(_) => decision::reverse_target_count(true, 0),
        Resolution::Ambiguous(candidates) => {
            decision::reverse_target_count(false, candidates.len())
        }
        Resolution::Unresolved => decision::reverse_target_count(false, 0),
    };
    let next_count = reverse_count
        .checked_add(target_count)
        .ok_or(EdgeIndexError::CountLimit)?;
    let next_forward_count = forward
        .len()
        .checked_add(1)
        .ok_or(EdgeIndexError::CountLimit)?;
    if !decision::index_counts_admitted(
        next_forward_count,
        next_count,
        MAX_SECTION_ENTRIES,
        MAX_REVERSE_REFERENCES,
    ) {
        return Err(EdgeIndexError::CountLimit);
    }
    if target_count > 0 {
        reserve_reverse(forward.capacity(), reverse, next_count)?;
    }
    forward.push(outcome);
    match outcome.claimed_resolution() {
        Resolution::Resolved(target) => reverse.push(ReverseReference {
            target: *target,
            outcome,
        }),
        Resolution::Ambiguous(candidates) => {
            reverse.extend(
                candidates
                    .iter()
                    .copied()
                    .map(|target| ReverseReference { target, outcome }),
            );
        }
        Resolution::Unresolved => {}
    }
    *reverse_count = next_count;
    Ok(())
}

fn reserve_reverse<'index, 'data>(
    forward_capacity: usize,
    reverse: &mut Vec<ReverseReference<'index, 'data>>,
    next_count: usize,
) -> Result<(), EdgeIndexError> {
    let requested_bytes = checked_add(
        forward_storage_bytes(forward_capacity)?,
        reverse_storage_bytes(next_count)?,
    )?;
    if requested_bytes > MAX_INDEX_STORAGE_BYTES {
        return Err(EdgeIndexError::StorageLimit);
    }
    let additional = next_count
        .checked_sub(reverse.len())
        .ok_or(EdgeIndexError::StorageLimit)?;
    reverse
        .try_reserve_exact(additional)
        .map_err(|_| EdgeIndexError::Allocation)?;
    if !decision::index_counts_admitted(
        forward_capacity,
        reverse.capacity(),
        MAX_SECTION_ENTRIES,
        MAX_REVERSE_REFERENCES,
    ) {
        return Err(EdgeIndexError::CountLimit);
    }
    let actual_bytes = checked_add(
        forward_storage_bytes(forward_capacity)?,
        reverse_storage_bytes(reverse.capacity())?,
    )?;
    if actual_bytes > MAX_INDEX_STORAGE_BYTES {
        return Err(EdgeIndexError::StorageLimit);
    }
    Ok(())
}

fn forward_offsets<'index, 'data>(
    forward: &Vec<&'index ReferenceOutcome<'data>>,
    reverse: &Vec<ReverseReference<'index, 'data>>,
    scope_bytes: usize,
) -> Result<Vec<EndpointOffset<'data>>, EdgeIndexError> {
    let base_bytes = checked_add(
        edge_storage_bytes(forward.capacity(), reverse.capacity())?,
        scope_bytes,
    )?;
    build_offsets(
        forward
            .iter()
            .map(|outcome| (outcome.from(), reference_state_of(outcome))),
        base_bytes,
        MAX_SECTION_ENTRIES,
    )
}

fn reverse_offsets<'index, 'data>(
    forward: &Vec<&'index ReferenceOutcome<'data>>,
    reverse: &Vec<ReverseReference<'index, 'data>>,
    forward_offsets: &Vec<EndpointOffset<'data>>,
    scope_bytes: usize,
) -> Result<Vec<EndpointOffset<'data>>, EdgeIndexError> {
    let base_bytes = checked_add(
        checked_add(
            edge_storage_bytes(forward.capacity(), reverse.capacity())?,
            scope_bytes,
        )?,
        offset_storage_bytes(forward_offsets.capacity())?,
    )?;
    build_offsets(
        reverse
            .iter()
            .map(|reference| (reference.target, reference_state_of(reference.outcome))),
        base_bytes,
        MAX_REVERSE_REFERENCES,
    )
}

fn build_offsets<'data>(
    entries: impl Iterator<Item = (Endpoint<'data>, ReferenceState)> + Clone,
    base_bytes: usize,
    max_count: usize,
) -> Result<Vec<EndpointOffset<'data>>, EdgeIndexError> {
    let count = count_offset_groups(entries.clone(), max_count)?;
    let requested_bytes = checked_add(base_bytes, offset_storage_bytes(count)?)?;
    if requested_bytes > MAX_INDEX_STORAGE_BYTES {
        return Err(EdgeIndexError::StorageLimit);
    }
    let mut offsets = Vec::new();
    offsets
        .try_reserve_exact(count)
        .map_err(|_| EdgeIndexError::Allocation)?;
    if offsets.capacity() > max_count {
        return Err(EdgeIndexError::CountLimit);
    }
    let actual_bytes = checked_add(base_bytes, offset_storage_bytes(offsets.capacity())?)?;
    if actual_bytes > MAX_INDEX_STORAGE_BYTES {
        return Err(EdgeIndexError::StorageLimit);
    }
    append_offset_groups(entries, &mut offsets)?;
    Ok(offsets)
}

fn count_offset_groups<'data>(
    entries: impl Iterator<Item = (Endpoint<'data>, ReferenceState)>,
    max_count: usize,
) -> Result<usize, EdgeIndexError> {
    let mut count = 0usize;
    let mut previous = None;
    for (endpoint, _) in entries {
        if previous != Some(endpoint) {
            count = count.checked_add(1).ok_or(EdgeIndexError::CountLimit)?;
            if count > max_count {
                return Err(EdgeIndexError::CountLimit);
            }
            previous = Some(endpoint);
        }
    }
    Ok(count)
}

fn append_offset_groups<'data>(
    entries: impl Iterator<Item = (Endpoint<'data>, ReferenceState)>,
    offsets: &mut Vec<EndpointOffset<'data>>,
) -> Result<(), EdgeIndexError> {
    for (index, (endpoint, state)) in entries.enumerate() {
        match offsets.last_mut() {
            Some((last_endpoint, (_, end), last_state)) if *last_endpoint == endpoint => {
                *end = index.checked_add(1).ok_or(EdgeIndexError::StorageLimit)?;
                *last_state = merge_reference_state(*last_state, state);
            }
            _ => offsets.push((
                endpoint,
                (
                    index,
                    index.checked_add(1).ok_or(EdgeIndexError::StorageLimit)?,
                ),
                state,
            )),
        }
    }
    Ok(())
}

fn lookup<'query, 'data, T>(
    entries: &'query [T],
    offsets: &[EndpointOffset<'data>],
    endpoint: Endpoint<'_>,
) -> &'query [T] {
    match offsets.binary_search_by(|(key, _, _)| endpoint_order(*key, endpoint)) {
        Ok(index) => offsets
            .get(index)
            .and_then(|(_, (start, end), _)| {
                let (start, end) = decision::bounded_lookup_range(*start, *end, entries.len());
                entries.get(start..end)
            })
            .unwrap_or_default(),
        Err(_) => &[],
    }
}

fn reference_state_of(outcome: &ReferenceOutcome<'_>) -> ReferenceState {
    match outcome.claimed_resolution() {
        Resolution::Unresolved => ReferenceState::Unresolved,
        Resolution::Ambiguous(_) if outcome.resolution() == ResolutionStatus::VerifiedAmbiguous => {
            ReferenceState::Ambiguous
        }
        Resolution::Resolved(_) if outcome.resolution() == ResolutionStatus::VerifiedResolved => {
            ReferenceState::Complete
        }
        Resolution::Ambiguous(_) | Resolution::Resolved(_) => ReferenceState::UnverifiedClaim,
    }
}

fn merge_reference_state(left: ReferenceState, right: ReferenceState) -> ReferenceState {
    match (left, right) {
        (ReferenceState::Unresolved, _) | (_, ReferenceState::Unresolved) => {
            ReferenceState::Unresolved
        }
        (ReferenceState::UnverifiedClaim, _) | (_, ReferenceState::UnverifiedClaim) => {
            ReferenceState::UnverifiedClaim
        }
        (ReferenceState::Ambiguous, _) | (_, ReferenceState::Ambiguous) => {
            ReferenceState::Ambiguous
        }
        _ => ReferenceState::Complete,
    }
}

fn offset_state(offsets: &[EndpointOffset<'_>], endpoint: Endpoint<'_>) -> Option<ReferenceState> {
    offsets
        .binary_search_by(|(key, _, _)| endpoint_order(*key, endpoint))
        .ok()
        .and_then(|index| offsets.get(index).map(|(_, _, state)| *state))
}

fn merge_endpoint_reference_states(
    forward: Option<ReferenceState>,
    reverse: Option<ReferenceState>,
) -> ReferenceState {
    match (forward, reverse) {
        (Some(left), Some(right)) => merge_reference_state(left, right),
        (Some(state), None) | (None, Some(state)) => state,
        (None, None) => ReferenceState::UnverifiedClaim,
    }
}

fn forward_storage_bytes(capacity: usize) -> Result<usize, EdgeIndexError> {
    capacity
        .checked_mul(size_of::<&ReferenceOutcome<'static>>())
        .ok_or(EdgeIndexError::StorageLimit)
}

fn reverse_storage_bytes(capacity: usize) -> Result<usize, EdgeIndexError> {
    capacity
        .checked_mul(size_of::<ReverseReference<'static, 'static>>())
        .ok_or(EdgeIndexError::StorageLimit)
}

fn offset_storage_bytes(capacity: usize) -> Result<usize, EdgeIndexError> {
    capacity
        .checked_mul(size_of::<EndpointOffset<'static>>())
        .ok_or(EdgeIndexError::StorageLimit)
}

fn scope_index_storage_bytes(capacity: usize) -> Result<usize, EdgeIndexError> {
    capacity
        .checked_mul(size_of::<IndexedScope<'static, 'static>>())
        .ok_or(EdgeIndexError::StorageLimit)
}

fn edge_storage_bytes(
    forward_capacity: usize,
    reverse_capacity: usize,
) -> Result<usize, EdgeIndexError> {
    checked_add(
        forward_storage_bytes(forward_capacity)?,
        reverse_storage_bytes(reverse_capacity)?,
    )
}

fn index_storage_bytes(
    forward_capacity: usize,
    reverse_capacity: usize,
    forward_offset_capacity: usize,
    reverse_offset_capacity: usize,
    scope_capacity: usize,
) -> Result<usize, EdgeIndexError> {
    let edge_bytes = checked_add(
        edge_storage_bytes(forward_capacity, reverse_capacity)?,
        scope_index_storage_bytes(scope_capacity)?,
    )?;
    let offset_bytes = checked_add(
        offset_storage_bytes(forward_offset_capacity)?,
        offset_storage_bytes(reverse_offset_capacity)?,
    )?;
    let storage_bytes = checked_add(edge_bytes, offset_bytes)?;
    if storage_bytes > MAX_INDEX_STORAGE_BYTES {
        return Err(EdgeIndexError::StorageLimit);
    }
    Ok(storage_bytes)
}

fn check_capacity(
    forward_capacity: usize,
    reverse_capacity: usize,
    forward_offset_capacity: usize,
    reverse_offset_capacity: usize,
    storage_bytes: usize,
) -> Result<(), EdgeIndexError> {
    if !decision::index_counts_admitted(
        forward_capacity,
        reverse_capacity,
        MAX_SECTION_ENTRIES,
        MAX_REVERSE_REFERENCES,
    ) {
        return Err(EdgeIndexError::CountLimit);
    }
    if storage_bytes > MAX_INDEX_STORAGE_BYTES {
        return Err(EdgeIndexError::StorageLimit);
    }
    let _ = index_storage_bytes(
        forward_capacity,
        reverse_capacity,
        forward_offset_capacity,
        reverse_offset_capacity,
        0,
    )?;
    Ok(())
}

fn checked_add(left: usize, right: usize) -> Result<usize, EdgeIndexError> {
    left.checked_add(right).ok_or(EdgeIndexError::StorageLimit)
}

fn scope_state(
    expected_count: usize,
    outcomes: &[ScopeOutcome],
    linked: bool,
    authority_complete: bool,
) -> ScopeState {
    decision::scope_state_decision(
        expected_count,
        outcomes.len(),
        outcomes
            .iter()
            .all(|outcome| *outcome == ScopeOutcome::Complete),
        linked,
        authority_complete,
    )
}

fn scope_completeness(state: ScopeState) -> ScopeCompleteness {
    if state == ScopeState::Complete {
        ScopeCompleteness::Complete
    } else {
        ScopeCompleteness::Partial
    }
}

fn reference_completeness(state: ReferenceState) -> ScopeCompleteness {
    if state == ReferenceState::Complete {
        ScopeCompleteness::Complete
    } else {
        ScopeCompleteness::Partial
    }
}

fn endpoint_order(left: Endpoint<'_>, right: Endpoint<'_>) -> Ordering {
    left.cmp(&right)
}
