use super::{
    AllowedRelation, ApplicationMatch, InheritanceEdge, InheritanceError, InheritanceHop,
    InheritanceQuery, InheritanceRelation, InheritanceUnknownReason, MAX_INHERITANCE_OUTPUT_ITEMS,
    MAX_INHERITANCE_STATES, Relation, ResourceKey, ScopeOutcome, ServiceOwnerDirectoryFact,
    UnknownEvidence, UnknownEvidenceKind, VecDeque, WalkResult, WalkState, charge_work, decision,
};

pub(super) struct TraversalContext<'a> {
    directory_index: &'a [&'a ServiceOwnerDirectoryFact],
    queue: &'a mut VecDeque<WalkState>,
    result: &'a mut WalkResult,
    work: &'a mut usize,
}

impl<'a> TraversalContext<'a> {
    new_from_fields!(pub(super) (
        directory_index: &'a [&'a ServiceOwnerDirectoryFact],
        queue: &'a mut VecDeque<WalkState>,
        result: &'a mut WalkResult,
        work: &'a mut usize,
    ));
}

fn process_edge(
    query: &InheritanceQuery<'_>,
    state: &WalkState,
    edge: &InheritanceEdge,
    context: &mut TraversalContext<'_>,
) -> Result<(), InheritanceError> {
    let Some(relation) = relation_meaning(query, edge, context.result)? else {
        return Ok(());
    };
    let application_match = relation != AllowedRelation::ApplicationParent
        || application_members_match(query, &edge.from, &edge.to);
    let transition = decision::walk_transition_code(
        edge.coverage == ScopeOutcome::Complete,
        !state.path.iter().any(|visited| visited == &edge.to),
        relation == AllowedRelation::ApplicationParent,
        application_match,
    );
    if transition == decision::TRANSITION_UNKNOWN {
        let reason = if edge.coverage != ScopeOutcome::Complete {
            InheritanceUnknownReason::IncompleteRelationEvidence
        } else {
            InheritanceUnknownReason::ApplicationMembershipUnresolved
        };
        return push_relation_unknown(context.result, &edge.from, reason, None, edge.coverage);
    }
    match transition {
        decision::TRANSITION_CYCLE => record_cycle(state, edge, context.result),
        decision::TRANSITION_FOLLOW => {
            let Some(depth) = next_depth(state, query.max_hops, context.result, edge)? else {
                return Ok(());
            };
            if relation == AllowedRelation::ServiceOwner {
                super::collect_directory(
                    query,
                    state,
                    edge,
                    depth,
                    context.directory_index,
                    context.result,
                    context.work,
                )
            } else {
                enqueue_target(state, edge, relation, depth, context.queue)
            }
        }
        _ => Err(InheritanceError::InvalidQuery),
    }
}

fn relation_meaning(
    query: &InheritanceQuery<'_>,
    edge: &InheritanceEdge,
    result: &mut WalkResult,
) -> Result<Option<AllowedRelation>, InheritanceError> {
    match &edge.relation {
        InheritanceRelation::Allowed(value) if query.allowed_relations.contains(value) => {
            Ok(Some(*value))
        }
        InheritanceRelation::Unsupported(value) => {
            push_unsupported(result, value.clone())?;
            push_relation_unknown(
                result,
                &edge.from,
                InheritanceUnknownReason::UnsupportedRelation,
                Some(value.clone()),
                edge.coverage,
            )?;
            Ok(None)
        }
        InheritanceRelation::Allowed(_) => {
            push_relation_unknown(
                result,
                &edge.from,
                InheritanceUnknownReason::RelationNotAllowed,
                None,
                edge.coverage,
            )?;
            Ok(None)
        }
    }
}

fn application_members_match(
    query: &InheritanceQuery<'_>,
    from: &ResourceKey,
    to: &ResourceKey,
) -> bool {
    query.application_groups.is_some_and(|groups| {
        matches!(
            groups.classify_members(from, to),
            ApplicationMatch::ProvenanceBackedGroup(_)
        )
    })
}

fn next_depth(
    state: &WalkState,
    max_hops: u8,
    result: &mut WalkResult,
    edge: &InheritanceEdge,
) -> Result<Option<u8>, InheritanceError> {
    let current = u8::try_from(state.hops.len()).map_err(|_| InheritanceError::TooManyHops {
        requested: max_hops,
    })?;
    let depth = current
        .checked_add(1)
        .ok_or(InheritanceError::TooManyHops {
            requested: max_hops,
        })?;
    if depth > max_hops {
        push_relation_unknown(
            result,
            &edge.from,
            InheritanceUnknownReason::HopLimitReached,
            None,
            edge.coverage,
        )?;
        Ok(None)
    } else {
        Ok(Some(depth))
    }
}

fn enqueue_target(
    state: &WalkState,
    edge: &InheritanceEdge,
    relation: AllowedRelation,
    depth: u8,
    queue: &mut VecDeque<WalkState>,
) -> Result<(), InheritanceError> {
    if queue.len() >= MAX_INHERITANCE_STATES {
        return Err(InheritanceError::WorkLimit);
    }
    queue.try_reserve(1)?;
    let mut path = state.path.clone();
    path.try_reserve(1)?;
    path.push(edge.to.clone());
    let mut hops = state.hops.clone();
    hops.try_reserve(1)?;
    hops.push(InheritanceHop {
        depth,
        from: edge.from.clone(),
        to: edge.to.clone(),
        relation,
        source: edge.source,
        evidence_coverage: edge.coverage,
    });
    queue.push_back(WalkState {
        resource: edge.to.clone(),
        path,
        hops,
    });
    Ok(())
}

fn record_cycle(
    state: &WalkState,
    edge: &InheritanceEdge,
    result: &mut WalkResult,
) -> Result<(), InheritanceError> {
    let mut path = state.path.clone();
    path.try_reserve(1)?;
    path.push(edge.to.clone());
    result.cycle = Some(path);
    Ok(())
}

pub(super) fn push_relation_unknown(
    result: &mut WalkResult,
    resource: &ResourceKey,
    reason: InheritanceUnknownReason,
    relation: Option<Relation>,
    coverage: ScopeOutcome,
) -> Result<(), InheritanceError> {
    if result.evidence.len() >= MAX_INHERITANCE_OUTPUT_ITEMS {
        return Err(InheritanceError::WorkLimit);
    }
    result.evidence.try_reserve(1)?;
    result.evidence.push(UnknownEvidence {
        resource: resource.clone(),
        kind: UnknownEvidenceKind::Relation {
            reason,
            relation,
            coverage,
        },
    });
    Ok(())
}

pub(super) fn push_unsupported(
    result: &mut WalkResult,
    relation: Relation,
) -> Result<(), InheritanceError> {
    if result.unsupported_relations.len() >= MAX_INHERITANCE_OUTPUT_ITEMS {
        return Err(InheritanceError::WorkLimit);
    }
    result.unsupported_relations.try_reserve(1)?;
    result.unsupported_relations.push(relation);
    Ok(())
}

pub(super) fn follow_edges(
    query: &InheritanceQuery<'_>,
    state: &WalkState,
    edge_index: &[&InheritanceEdge],
    context: &mut TraversalContext<'_>,
) -> Result<(), InheritanceError> {
    let start = edge_index.partition_point(|edge| edge.from.cmp(&state.resource).is_lt());
    let end = edge_index.partition_point(|edge| edge.from.cmp(&state.resource).is_le());
    let Some(outgoing) = edge_index.get(start..end) else {
        return Err(InheritanceError::InvalidQuery);
    };
    for edge in outgoing {
        charge_work(context.work)?;
        process_edge(query, state, edge, context)?;
        if context.result.cycle.is_some() {
            break;
        }
    }
    Ok(())
}

pub(super) fn edge_order(left: &InheritanceEdge, right: &InheritanceEdge) -> std::cmp::Ordering {
    let relation_order = match (&left.relation, &right.relation) {
        (
            InheritanceRelation::Allowed(allowed_left),
            InheritanceRelation::Allowed(allowed_right),
        ) => allowed_relation_key(*allowed_left).cmp(allowed_relation_key(*allowed_right)),
        (InheritanceRelation::Allowed(_), InheritanceRelation::Unsupported(_)) => {
            std::cmp::Ordering::Less
        }
        (InheritanceRelation::Unsupported(_), InheritanceRelation::Allowed(_)) => {
            std::cmp::Ordering::Greater
        }
        (
            InheritanceRelation::Unsupported(unsupported_left),
            InheritanceRelation::Unsupported(unsupported_right),
        ) => unsupported_left.as_str().cmp(unsupported_right.as_str()),
    };
    left.from
        .cmp(&right.from)
        .then_with(|| left.to.cmp(&right.to))
        .then(relation_order)
        .then_with(|| left.coverage.as_str().cmp(right.coverage.as_str()))
        .then_with(|| left.source.as_str().cmp(right.source.as_str()))
}

pub(super) fn allowed_relation_key(value: AllowedRelation) -> &'static str {
    match value {
        AllowedRelation::StackParent => "stack-parent",
        AllowedRelation::ApplicationParent => "application-parent",
        AllowedRelation::ServiceOwner => "service-owner",
        AllowedRelation::AccountDelegation => "account-delegation",
        AllowedRelation::RepositoryMapping => "repository-mapping",
    }
}
