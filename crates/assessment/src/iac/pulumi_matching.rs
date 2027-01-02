use crate::maps::graph::{CanonicalGraph, MAX_GRAPH_NODES, SnapshotCoverage};
use crate::snapshot::s05::{Endpoint, EvidenceEdge};
use inventory_core::inventory::{AccountId, Region, ResourceKey};
use std::collections::{HashMap, HashSet};

use super::pulumi_export::{PulumiExport, PulumiProviderReference, PulumiResource};

mod decision;

#[cfg(kani)]
mod proofs;

const MAX_PROVIDER_SCOPES: usize = 4096;
const MAX_MATCH_DECLARATIONS: usize = 100_000;

#[derive(Clone, Copy, Debug)]
pub struct PulumiInventoryCandidates<'inventory> {
    rows: &'inventory [ResourceKey],
}

impl<'inventory> PulumiInventoryCandidates<'inventory> {
    pub fn from_pre_admission(rows: &'inventory [ResourceKey]) -> Result<Self, PulumiMatchError> {
        if rows.len() > MAX_GRAPH_NODES {
            return Err(PulumiMatchError::InventoryCandidateLimit {
                actual: rows.len(),
                limit: MAX_GRAPH_NODES,
            });
        }
        Ok(Self { rows })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PulumiProviderScope<'a> {
    pub provider: &'a PulumiProviderReference,
    pub account: &'a AccountId,
    pub region: &'a Region,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PulumiUnresolvedReason {
    MissingId,
    UnsupportedResourceType,
    MissingProvider,
    MissingProviderScope,
    AmbiguousProviderScope,
    AmbiguousInventoryIdentity,
    UnknownId,
    TypeMismatch,
    UnverifiedEvidence,
    IncompleteInventory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PulumiResourceMatch<'declaration, 'inventory> {
    Linked {
        declaration: &'declaration PulumiResource,
        inventory_resource: &'inventory ResourceKey,
        evidence: EvidenceEdge<'inventory>,
    },
    Unresolved {
        declaration: &'declaration PulumiResource,
        reason: PulumiUnresolvedReason,
    },
    NonCloud {
        declaration: &'declaration PulumiResource,
    },
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum MatchVisitError<E> {
    #[error(transparent)]
    Matching(#[from] PulumiMatchError),
    #[error("Pulumi match visitor failed")]
    Visitor(E),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PulumiMatchError {
    #[error("provider scope count exceeds the matching limit")]
    ScopeLimit,
    #[error("declaration count exceeds the matching limit")]
    DeclarationLimit,
    #[error("inventory candidate count {actual} exceeds the matching limit {limit}")]
    InventoryCandidateLimit { actual: usize, limit: usize },
    #[error("matching allocation failed")]
    Allocation,
}

struct ProviderLookup<'scope, 'data> {
    scope: Option<&'scope PulumiProviderScope<'data>>,
    ambiguous: bool,
}

type NodeIdentity<'a> = (&'a str, &'a str, &'a str, &'a str);
type ScopedIdentity<'a> = (&'a str, &'a str, &'a str);
type ProviderTypeIdentity<'a> = (&'a str, &'a str, &'a str, String, String);

struct InventoryLookup<'inventory> {
    typed_nodes: HashMap<ProviderTypeIdentity<'inventory>, Option<&'inventory ResourceKey>>,
    scoped_ids: HashSet<ScopedIdentity<'inventory>>,
    verified_edges: HashMap<NodeIdentity<'inventory>, EvidenceEdge<'inventory>>,
}

pub fn match_pulumi_export<'declaration, 'inventory, 'scope, 'provider>(
    export: &'declaration PulumiExport,
    graph: &CanonicalGraph<'inventory>,
    provider_scopes: &'scope [PulumiProviderScope<'provider>],
) -> Result<Vec<PulumiResourceMatch<'declaration, 'inventory>>, PulumiMatchError> {
    collect_pulumi_matches(
        export,
        graph,
        provider_scopes,
        graph.nodes().iter().copied(),
        graph.nodes().len(),
    )
}

pub fn match_pulumi_export_with_candidates<'declaration, 'inventory, 'scope, 'provider>(
    export: &'declaration PulumiExport,
    graph: &CanonicalGraph<'inventory>,
    candidates: PulumiInventoryCandidates<'inventory>,
    provider_scopes: &'scope [PulumiProviderScope<'provider>],
) -> Result<Vec<PulumiResourceMatch<'declaration, 'inventory>>, PulumiMatchError> {
    collect_pulumi_matches(
        export,
        graph,
        provider_scopes,
        candidates.rows.iter(),
        candidates.rows.len(),
    )
}

fn collect_pulumi_matches<'declaration, 'inventory, 'scope, 'provider>(
    export: &'declaration PulumiExport,
    graph: &CanonicalGraph<'inventory>,
    provider_scopes: &'scope [PulumiProviderScope<'provider>],
    inventory_rows: impl Iterator<Item = &'inventory ResourceKey>,
    inventory_count: usize,
) -> Result<Vec<PulumiResourceMatch<'declaration, 'inventory>>, PulumiMatchError> {
    let mut results = crate::try_vec_exact(export.resources().len(), PulumiMatchError::Allocation)?;
    try_visit_pulumi_matches_from_rows(
        &PulumiMatchInput {
            export,
            graph,
            provider_scopes,
        },
        inventory_rows,
        inventory_count,
        |result| {
            results.push(result);
            Ok::<(), std::convert::Infallible>(())
        },
    )
    .map_err(|error| match error {
        MatchVisitError::Matching(matching_error) => matching_error,
        MatchVisitError::Visitor(never) => match never {},
    })?;
    Ok(results)
}

pub fn try_visit_pulumi_matches<'declaration, 'inventory, 'scope, 'provider, E>(
    export: &'declaration PulumiExport,
    graph: &CanonicalGraph<'inventory>,
    provider_scopes: &'scope [PulumiProviderScope<'provider>],
    visit: impl FnMut(PulumiResourceMatch<'declaration, 'inventory>) -> Result<(), E>,
) -> Result<(), MatchVisitError<E>> {
    try_visit_pulumi_matches_from_rows(
        &PulumiMatchInput {
            export,
            graph,
            provider_scopes,
        },
        graph.nodes().iter().copied(),
        graph.nodes().len(),
        visit,
    )
}

pub fn try_visit_pulumi_matches_with_candidates<'declaration, 'inventory, 'scope, 'provider, E>(
    export: &'declaration PulumiExport,
    graph: &CanonicalGraph<'inventory>,
    candidates: PulumiInventoryCandidates<'inventory>,
    provider_scopes: &'scope [PulumiProviderScope<'provider>],
    visit: impl FnMut(PulumiResourceMatch<'declaration, 'inventory>) -> Result<(), E>,
) -> Result<(), MatchVisitError<E>> {
    try_visit_pulumi_matches_from_rows(
        &PulumiMatchInput {
            export,
            graph,
            provider_scopes,
        },
        candidates.rows.iter(),
        candidates.rows.len(),
        visit,
    )
}

#[derive(Clone, Copy)]
struct PulumiMatchInput<'declaration, 'graph, 'inventory, 'scope, 'provider> {
    export: &'declaration PulumiExport,
    graph: &'graph CanonicalGraph<'inventory>,
    provider_scopes: &'scope [PulumiProviderScope<'provider>],
}

fn try_visit_pulumi_matches_from_rows<'declaration, 'inventory, 'scope, 'provider, E>(
    input: &PulumiMatchInput<'declaration, '_, 'inventory, 'scope, 'provider>,
    inventory_rows: impl Iterator<Item = &'inventory ResourceKey>,
    inventory_count: usize,
    mut visit: impl FnMut(PulumiResourceMatch<'declaration, 'inventory>) -> Result<(), E>,
) -> Result<(), MatchVisitError<E>> {
    let PulumiMatchInput {
        export,
        graph,
        provider_scopes,
    } = *input;
    if provider_scopes.len() > MAX_PROVIDER_SCOPES {
        return Err(MatchVisitError::Matching(PulumiMatchError::ScopeLimit));
    }
    if export.resources().len() > MAX_MATCH_DECLARATIONS {
        return Err(MatchVisitError::Matching(
            PulumiMatchError::DeclarationLimit,
        ));
    }
    let scopes = index_provider_scopes(provider_scopes).map_err(MatchVisitError::Matching)?;
    let inventory = index_inventory(graph, inventory_rows, inventory_count)
        .map_err(MatchVisitError::Matching)?;
    for declaration in export.declarations() {
        visit(match_declaration(declaration, graph, &scopes, &inventory))
            .map_err(MatchVisitError::Visitor)?;
    }
    Ok(())
}

fn index_provider_scopes<'scope, 'provider>(
    provider_scopes: &'scope [PulumiProviderScope<'provider>],
) -> Result<HashMap<&'provider str, ProviderLookup<'scope, 'provider>>, PulumiMatchError> {
    let mut scopes = HashMap::new();
    scopes
        .try_reserve(provider_scopes.len())
        .map_err(|_| PulumiMatchError::Allocation)?;
    for scope in provider_scopes {
        let provider: &'provider PulumiProviderReference = scope.provider;
        let entry = scopes.entry(provider.as_str()).or_insert(ProviderLookup {
            scope: Some(scope),
            ambiguous: false,
        });
        if entry.scope.is_some_and(|existing| {
            existing.account != scope.account || existing.region != scope.region
        }) {
            entry.ambiguous = true;
            entry.scope = None;
        }
    }
    Ok(scopes)
}

fn match_declaration<'declaration, 'inventory, 'scope, 'data>(
    declaration: &'declaration PulumiResource,
    graph: &CanonicalGraph<'inventory>,
    scopes: &HashMap<&str, ProviderLookup<'scope, 'data>>,
    inventory: &InventoryLookup<'inventory>,
) -> PulumiResourceMatch<'declaration, 'inventory> {
    if !decision::is_aws_resource(declaration.resource_type()) {
        return if declaration.resource_type().starts_with("aws:") {
            unresolved(declaration, PulumiUnresolvedReason::UnsupportedResourceType)
        } else {
            PulumiResourceMatch::NonCloud { declaration }
        };
    }
    let Some(id) = declaration.id() else {
        return unresolved(declaration, PulumiUnresolvedReason::MissingId);
    };
    let Some(provider) = declaration.provider() else {
        return unresolved(declaration, PulumiUnresolvedReason::MissingProvider);
    };
    let Some(lookup) = scopes.get(provider.as_str()) else {
        return unresolved(declaration, PulumiUnresolvedReason::MissingProviderScope);
    };
    if lookup.ambiguous {
        return unresolved(declaration, PulumiUnresolvedReason::AmbiguousProviderScope);
    }
    let Some(scope) = lookup.scope else {
        return unresolved(declaration, PulumiUnresolvedReason::MissingProviderScope);
    };
    match_scoped_identity(declaration, id, scope, graph, inventory)
}

fn match_scoped_identity<'declaration, 'inventory, 'data>(
    declaration: &'declaration PulumiResource,
    id: &str,
    scope: &PulumiProviderScope<'data>,
    graph: &CanonicalGraph<'inventory>,
    inventory: &InventoryLookup<'inventory>,
) -> PulumiResourceMatch<'declaration, 'inventory> {
    let Some((service, kind_name)) =
        decision::aws_resource_type_components(declaration.resource_type())
    else {
        return unresolved(declaration, PulumiUnresolvedReason::UnsupportedResourceType);
    };
    match_scoped_candidate(
        declaration,
        (id, service, kind_name),
        scope,
        graph,
        inventory,
    )
}

fn match_scoped_candidate<'declaration, 'inventory, 'data>(
    declaration: &'declaration PulumiResource,
    (id, service, kind_name): (&str, &str, &str),
    scope: &PulumiProviderScope<'data>,
    graph: &CanonicalGraph<'inventory>,
    inventory: &InventoryLookup<'inventory>,
) -> PulumiResourceMatch<'declaration, 'inventory> {
    let account = scope.account.as_str();
    let region = scope.region.as_str();
    let candidate = inventory
        .typed_nodes
        .get(&(
            account,
            region,
            id,
            service.to_ascii_lowercase(),
            kind_name.to_ascii_lowercase(),
        ))
        .copied();
    let resource = candidate.flatten();
    let exact_identity_matches = resource.is_some_and(|inner_resource| {
        decision::exact_scoped_identity(&decision::ScopedIdentity {
            expected_id: id,
            candidate_id: inner_resource.id.as_str(),
            expected_account: account,
            candidate_account: inner_resource.account.as_str(),
            expected_region: region,
            candidate_region: inner_resource.region.as_str(),
        })
    });
    let kind_matches = resource.is_some_and(|inner_resource| {
        decision::aws_resource_type_matches_kind(
            declaration.resource_type(),
            inner_resource.kind.as_str(),
        )
    });
    let ambiguous = candidate.is_some_and(|inner_candidate| inner_candidate.is_none());
    let edge = resource
        .and_then(|inner_resource| inventory.verified_edges.get(&node_identity(inner_resource)));
    let decision = decision::resolve_candidate(decision::CandidateFacts {
        id_in_scope: inventory.scoped_ids.contains(&(account, region, id)),
        exact_identity_matches,
        kind_matches,
        identity_ambiguous: ambiguous,
        has_verified_edge: edge.is_some(),
        inventory_partial: graph.coverage() == SnapshotCoverage::Partial,
    });
    publish_candidate(declaration, decision, resource, edge)
}

fn publish_candidate<'declaration, 'inventory>(
    declaration: &'declaration PulumiResource,
    decision: decision::CandidateDecision,
    resource: Option<&'inventory ResourceKey>,
    edge: Option<&EvidenceEdge<'inventory>>,
) -> PulumiResourceMatch<'declaration, 'inventory> {
    let reason = match decision {
        decision::CandidateDecision::Linked => {
            return match (resource, edge) {
                (Some(present_resource), Some(evidence)) => PulumiResourceMatch::Linked {
                    declaration,
                    inventory_resource: present_resource,
                    evidence: *evidence,
                },
                _ => unresolved(declaration, PulumiUnresolvedReason::UnverifiedEvidence),
            };
        }
        decision::CandidateDecision::IncompleteInventory => {
            PulumiUnresolvedReason::IncompleteInventory
        }
        decision::CandidateDecision::TypeMismatch => PulumiUnresolvedReason::TypeMismatch,
        decision::CandidateDecision::UnverifiedEvidence => {
            PulumiUnresolvedReason::UnverifiedEvidence
        }
        decision::CandidateDecision::AmbiguousInventoryIdentity => {
            PulumiUnresolvedReason::AmbiguousInventoryIdentity
        }
        decision::CandidateDecision::UnknownId => PulumiUnresolvedReason::UnknownId,
    };
    unresolved(declaration, reason)
}

fn index_inventory<'inventory>(
    graph: &CanonicalGraph<'inventory>,
    inventory_rows: impl Iterator<Item = &'inventory ResourceKey>,
    node_count: usize,
) -> Result<InventoryLookup<'inventory>, PulumiMatchError> {
    let edge_capacity = graph
        .edges()
        .len()
        .checked_mul(2)
        .ok_or(PulumiMatchError::Allocation)?;
    let mut typed_nodes = HashMap::new();
    typed_nodes
        .try_reserve(node_count)
        .map_err(|_| PulumiMatchError::Allocation)?;
    let mut scoped_ids = HashSet::new();
    scoped_ids
        .try_reserve(node_count)
        .map_err(|_| PulumiMatchError::Allocation)?;
    let mut verified_edges = HashMap::new();
    verified_edges
        .try_reserve(edge_capacity)
        .map_err(|_| PulumiMatchError::Allocation)?;
    index_inventory_nodes(inventory_rows, &mut typed_nodes, &mut scoped_ids);
    index_verified_edges(graph.edges(), &mut verified_edges);
    Ok(InventoryLookup {
        typed_nodes,
        scoped_ids,
        verified_edges,
    })
}

fn index_inventory_nodes<'inventory>(
    nodes: impl Iterator<Item = &'inventory ResourceKey>,
    typed_nodes: &mut HashMap<ProviderTypeIdentity<'inventory>, Option<&'inventory ResourceKey>>,
    scoped_ids: &mut HashSet<ScopedIdentity<'inventory>>,
) {
    for key in nodes {
        scoped_ids.insert((key.account.as_str(), key.region.as_str(), key.id.as_str()));
        let Some((namespace, service_and_name)) = key.kind.as_str().split_once("::") else {
            continue;
        };
        let Some((service, kind_name)) = service_and_name.split_once("::") else {
            continue;
        };
        if !namespace.eq_ignore_ascii_case("aws") {
            continue;
        }
        match typed_nodes.entry((
            key.account.as_str(),
            key.region.as_str(),
            key.id.as_str(),
            service.to_ascii_lowercase(),
            kind_name.to_ascii_lowercase(),
        )) {
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(Some(key));
            }
            std::collections::hash_map::Entry::Occupied(mut entry) => {
                update_ambiguous_entry(&mut entry);
            }
        }
    }
}

fn update_ambiguous_entry<'inventory>(
    entry: &mut std::collections::hash_map::OccupiedEntry<
        '_,
        ProviderTypeIdentity<'inventory>,
        Option<&'inventory ResourceKey>,
    >,
) {
    let prior = if entry.get().is_some() {
        decision::IdentityObservation::Unique
    } else {
        decision::IdentityObservation::Ambiguous
    };
    if matches!(
        decision::observe_identity(prior),
        decision::IdentityObservation::Ambiguous
    ) {
        let _ = entry.insert(None);
    }
}

fn index_verified_edges<'inventory>(
    edges: &[&'inventory crate::snapshot::s05::ReferenceOutcome<'inventory>],
    verified_edges: &mut HashMap<NodeIdentity<'inventory>, EvidenceEdge<'inventory>>,
) {
    for outcome in edges {
        let Some(edge) = outcome.edge() else {
            continue;
        };
        verified_edges
            .entry(endpoint_identity(&edge.from()))
            .or_insert(edge);
        verified_edges
            .entry(endpoint_identity(&edge.to()))
            .or_insert(edge);
    }
}

fn node_identity(key: &ResourceKey) -> NodeIdentity<'_> {
    (
        key.account.as_str(),
        key.region.as_str(),
        key.kind.as_str(),
        key.id.as_str(),
    )
}

fn endpoint_identity<'a>(endpoint: &Endpoint<'a>) -> NodeIdentity<'a> {
    (
        endpoint.account(),
        endpoint.region(),
        endpoint.kind(),
        endpoint.id(),
    )
}

fn unresolved<'declaration, 'inventory>(
    declaration: &'declaration PulumiResource,
    reason: PulumiUnresolvedReason,
) -> PulumiResourceMatch<'declaration, 'inventory> {
    PulumiResourceMatch::Unresolved {
        declaration,
        reason,
    }
}
