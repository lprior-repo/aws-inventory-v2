use super::fixtures::{
    QueryOptions, direct_queries, observations, policy, prop_error, query, resource,
};
use inventory_assessment::ownership::u02::{OwnerId, SourceRef};
use inventory_assessment::ownership::u03::{
    AccountClass, AllowedRelation, CandidateOrigin, DirectoryOwner, DirectoryScope,
    InheritanceConflictReason, InheritanceEdge, InheritanceError, InheritanceOutcome,
    InheritanceRelation, InheritanceUnknownReason, MAX_RELATION_HOPS, ServiceOwnerDirectoryFact,
    resolve_inherited_owner,
};
use inventory_core::inventory::{EdgeSource, ScopeOutcome, TagCoverage};
use proptest::prelude::*;
use std::error::Error;

#[test]
fn partial_service_owner_edge_is_unknown_and_a_fresh_complete_query_recovers()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "recover-svc")?;
    let owner_resource = resource("aws::team::owner", "recover-owner")?;
    let keys = [service.clone(), owner_resource.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete, TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let allowed = [AllowedRelation::ServiceOwner];
    let partial_edge = InheritanceEdge::new(
        service.clone(),
        owner_resource.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Partial,
    );
    let complete_edge = InheritanceEdge::new(
        service.clone(),
        owner_resource.clone(),
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    );
    let edges = [partial_edge];
    let complete_edges = [complete_edge];
    let fact = ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        DirectoryOwner::new(
            owner_resource,
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:recovery")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?;
    let facts = [fact];
    let policy = policy()?;
    let adverse = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(adverse, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::IncompleteRelationEvidence, ..
            })))
    );
    let recovered = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &complete_edges,
        &direct,
        &facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(recovered, InheritanceOutcome::InheritedServiceOwner { owner, .. }
        if owner.as_str() == "team-blue")
    );
    Ok(())
}

#[test]
fn hop_limit_and_unproven_application_membership_are_unknown() -> Result<(), Box<dyn Error>> {
    let root = resource("aws::ecs::service", "bounded-root")?;
    let parent = resource("aws::ecs::service", "bounded-parent")?;
    let leaf = resource("aws::ecs::service", "bounded-leaf")?;
    let keys = [root.clone(), parent.clone(), leaf.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete; 3])?;
    let direct = direct_queries(&keys, &observed);
    let no_facts: [ServiceOwnerDirectoryFact; 0] = [];
    let policy = policy()?;
    let allowed_stack = [AllowedRelation::StackParent];
    let stack_edges = [
        InheritanceEdge::new(
            root.clone(),
            parent.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
        InheritanceEdge::new(
            parent,
            leaf,
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
    ];
    let hop_limited = resolve_inherited_owner(&query(
        &root,
        &allowed_stack,
        &stack_edges,
        &direct,
        &no_facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(hop_limited, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::HopLimitReached, ..
            })))
    );
    let allowed_app = [AllowedRelation::ApplicationParent];
    let app_edges = [InheritanceEdge::new(
        root.clone(),
        keys[1].clone(),
        InheritanceRelation::Allowed(AllowedRelation::ApplicationParent),
        EdgeSource::Model,
        ScopeOutcome::Complete,
    )];
    let unresolved_app = resolve_inherited_owner(&query(
        &root,
        &allowed_app,
        &app_edges,
        &direct,
        &no_facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(unresolved_app, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::ApplicationMembershipUnresolved, ..
            })))
    );
    Ok(())
}

#[test]
fn invalid_query_bounds_and_duplicate_direct_observations_are_rejected()
-> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "invalid-input")?;
    let observed = observations(std::slice::from_ref(&service), &[TagCoverage::Complete])?;
    let direct = direct_queries(std::slice::from_ref(&service), &observed);
    let no_edges: [InheritanceEdge; 0] = [];
    let no_facts: [ServiceOwnerDirectoryFact; 0] = [];
    let allowed = [];
    let policy = policy()?;
    let first_direct = direct
        .first()
        .cloned()
        .ok_or_else(|| std::io::Error::other("direct owner fixture must contain one query"))?;
    let duplicate_direct = [first_direct.clone(), first_direct];
    let duplicate_query = query(
        &service,
        &allowed,
        &no_edges,
        &duplicate_direct,
        &no_facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            0,
            None,
            None,
            &policy,
        ),
    );
    ensure!(matches!(
        resolve_inherited_owner(&duplicate_query),
        Err(InheritanceError::InvalidQuery)
    ));
    let excessive_hops = query(
        &service,
        &allowed,
        &no_edges,
        &direct,
        &no_facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            MAX_RELATION_HOPS.saturating_add(1),
            None,
            None,
            &policy,
        ),
    );
    ensure!(matches!(
        resolve_inherited_owner(&excessive_hops),
        Err(InheritanceError::TooManyHops { .. })
    ));
    let self_edge = [InheritanceEdge::new(
        service.clone(),
        service.clone(),
        InheritanceRelation::Allowed(AllowedRelation::StackParent),
        EdgeSource::Model,
        ScopeOutcome::Complete,
    )];
    let cycle_query = query(
        &service,
        &[AllowedRelation::StackParent],
        &self_edge,
        &direct,
        &no_facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    );
    let self_edge_result = resolve_inherited_owner(&cycle_query)?;
    ensure!(matches!(self_edge_result, InheritanceOutcome::Conflicting {
        reason: InheritanceConflictReason::CycleDetected,
        cycle: Some(cycle),
        ..
    } if cycle.as_ref() == [service.clone(), service.clone()]));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: proptest::test_runner::RngSeed::Fixed(3003),
        ..ProptestConfig::default()
    })]
    #[test]
    fn every_incomplete_relation_coverage_blocks_owner_assignment(code in 1u8..=5) {
        let coverage = match code {
            1 => ScopeOutcome::Partial,
            2 => ScopeOutcome::Inaccessible,
            3 => ScopeOutcome::Unsupported,
            4 => ScopeOutcome::Failed,
            _ => ScopeOutcome::Unobserved,
        };
        let service = resource("aws::ecs::service", "coverage-boundary").map_err(prop_error)?;
        let owner_resource = resource("aws::team::owner", "coverage-owner").map_err(prop_error)?;
        let keys = [service.clone()];
        let observed = observations(&keys, &[TagCoverage::Complete]).map_err(prop_error)?;
        let direct = direct_queries(&keys, &observed);
        let edge = InheritanceEdge::new(
            service.clone(), owner_resource.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule, coverage,
        );
        let fact = ServiceOwnerDirectoryFact::new(
            service.clone(), DirectoryScope::for_service(&service),
            DirectoryOwner::new(
                owner_resource,
                OwnerId::parse("team-blue").map_err(prop_error)?,
                SourceRef::parse("directory:coverage").map_err(prop_error)?,
            ),
            EdgeSource::ReviewedRule, ScopeOutcome::Complete,
        ).map_err(prop_error)?;
        let edges = [edge];
        let facts = [fact];
        let allowed = [AllowedRelation::ServiceOwner];
        let policy = policy().map_err(prop_error)?;
        let result = resolve_inherited_owner(&query(
            &service, &allowed, &edges, &direct, &facts,
            QueryOptions::new(AccountClass::Dedicated, ScopeOutcome::Complete, 1, None, None, &policy),
        )).map_err(prop_error)?;
        prop_assert!(
            matches!(result, InheritanceOutcome::Unknown { .. }),
            "incomplete relation coverage cannot assign owner"
        );
    }

    #[test]
    fn every_incomplete_service_owner_fact_blocks_owner_assignment(code in 1u8..=5) {
        let fact_coverage = match code {
            1 => ScopeOutcome::Partial,
            2 => ScopeOutcome::Inaccessible,
            3 => ScopeOutcome::Unsupported,
            4 => ScopeOutcome::Failed,
            _ => ScopeOutcome::Unobserved,
        };
        let service = resource("aws::ecs::service", "fact-coverage").map_err(prop_error)?;
        let owner_resource = resource("aws::team::owner", "fact-owner").map_err(prop_error)?;
        let keys = [service.clone()];
        let observed = observations(&keys, &[TagCoverage::Complete]).map_err(prop_error)?;
        let direct = direct_queries(&keys, &observed);
        let edge = InheritanceEdge::new(
            service.clone(), owner_resource.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule, ScopeOutcome::Complete,
        );
        let fact = ServiceOwnerDirectoryFact::new(
            service.clone(), DirectoryScope::for_service(&service),
            DirectoryOwner::new(
                owner_resource,
                OwnerId::parse("team-blue").map_err(prop_error)?,
                SourceRef::parse("directory:incomplete-fact").map_err(prop_error)?,
            ),
            EdgeSource::ReviewedRule, fact_coverage,
        ).map_err(prop_error)?;
        let edges = [edge];
        let facts = [fact];
        let allowed = [AllowedRelation::ServiceOwner];
        let policy = policy().map_err(prop_error)?;
        let outcome = resolve_inherited_owner(&query(
            &service, &allowed, &edges, &direct, &facts,
            QueryOptions::new(AccountClass::Dedicated, ScopeOutcome::Complete, 1, None, None, &policy),
        )).map_err(prop_error)?;
        prop_assert!(matches!(outcome, InheritanceOutcome::Unknown { known_candidates, .. }
            if known_candidates.is_empty()), "incomplete directory evidence cannot assign owner");
    }

    #[test]
    fn hop_limit_boundary_never_traverses(hop_budget in 0u8..=1) {
        let service = resource("aws::ecs::service", "hop-root").map_err(prop_error)?;
        let owner_resource = resource("aws::team::owner", "hop-owner").map_err(prop_error)?;
        let keys = [service.clone()];
        let observed = observations(&keys, &[TagCoverage::Complete]).map_err(prop_error)?;
        let direct = direct_queries(&keys, &observed);
        let edge = InheritanceEdge::new(
            service.clone(), owner_resource.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule, ScopeOutcome::Complete,
        );
        let fact = ServiceOwnerDirectoryFact::new(
            service.clone(), DirectoryScope::for_service(&service),
            DirectoryOwner::new(
                owner_resource,
                OwnerId::parse("team-blue").map_err(prop_error)?,
                SourceRef::parse("directory:hop").map_err(prop_error)?,
            ),
            EdgeSource::ReviewedRule, ScopeOutcome::Complete,
        ).map_err(prop_error)?;
        let edges = [edge];
        let facts = [fact];
        let allowed = [AllowedRelation::ServiceOwner];
        let policy = policy().map_err(prop_error)?;
        let result = resolve_inherited_owner(&query(
            &service, &allowed, &edges, &direct, &facts,
            QueryOptions::new(AccountClass::Dedicated, ScopeOutcome::Complete, hop_budget, None, None, &policy),
        )).map_err(prop_error)?;
        if hop_budget == 0 {
            prop_assert!(matches!(result, InheritanceOutcome::Unknown { evidence, .. }
                if evidence.iter().any(|item| matches!(item.kind,
                    inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                        reason: InheritanceUnknownReason::HopLimitReached, ..
                    }))), "zero hop budget must not traverse the edge");
        } else {
            prop_assert!(
                matches!(result, InheritanceOutcome::InheritedServiceOwner { .. }),
                "one hop permits complete service-owner evidence"
            );
        }
    }
}

fn resolve_owner_chain(
    edge_count: usize,
    max_hops: u8,
) -> Result<InheritanceOutcome, Box<dyn Error>> {
    let resources = (0..=edge_count)
        .map(|index| {
            if index == edge_count {
                resource("aws::team::owner", "chain-owner")
            } else {
                resource("aws::ecs::service", &format!("chain-{index}"))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let observed = observations(&resources, &vec![TagCoverage::Complete; resources.len()])?;
    let direct = direct_queries(&resources, &observed);
    let mut edges = Vec::new();
    for index in 0..edge_count {
        let from = resources.get(index).ok_or("missing chain source")?;
        let target_index = index.checked_add(1).ok_or("chain index overflow")?;
        let to = resources.get(target_index).ok_or("missing chain target")?;
        let final_edge = target_index == edge_count;
        edges.push(InheritanceEdge::new(
            from.clone(),
            to.clone(),
            InheritanceRelation::Allowed(if final_edge {
                AllowedRelation::ServiceOwner
            } else {
                AllowedRelation::StackParent
            }),
            if final_edge {
                EdgeSource::ReviewedRule
            } else {
                EdgeSource::Model
            },
            ScopeOutcome::Complete,
        ));
    }
    let service_index = edge_count.checked_sub(1).ok_or("empty owner chain")?;
    let service = resources
        .get(service_index)
        .ok_or("missing service source")?;
    let owner_resource = resources.get(edge_count).ok_or("missing owner resource")?;
    let fact = ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(service),
        DirectoryOwner::new(
            owner_resource.clone(),
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:chain")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?;
    let facts = [fact];
    let allowed = [AllowedRelation::StackParent, AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let root = resources.first().ok_or("missing chain root")?;
    Ok(resolve_inherited_owner(&query(
        root,
        &allowed,
        &edges,
        &direct,
        &facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            max_hops,
            None,
            None,
            &policy,
        ),
    ))?)
}

#[test]
fn service_owner_chain_accepts_eighth_hop_and_rejects_ninth() -> Result<(), Box<dyn Error>> {
    let at_limit = resolve_owner_chain(8, MAX_RELATION_HOPS)?;
    ensure!(
        matches!(at_limit, InheritanceOutcome::InheritedServiceOwner { owner, hops, .. }
        if owner.as_str() == "team-blue" && hops.len() == 8)
    );
    let beyond_limit = resolve_owner_chain(9, MAX_RELATION_HOPS)?;
    ensure!(
        matches!(beyond_limit, InheritanceOutcome::Unknown { evidence, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::HopLimitReached, ..
            })))
    );
    Ok(())
}

#[test]
fn complete_service_owner_edge_without_directory_fact_is_unknown() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "missing-fact-service")?;
    let owner = resource("aws::team::owner", "missing-fact-owner")?;
    let observed = observations(std::slice::from_ref(&service), &[TagCoverage::Complete])?;
    let direct = direct_queries(std::slice::from_ref(&service), &observed);
    let edge = InheritanceEdge::new(
        service.clone(),
        owner,
        InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    );
    let edges = [edge];
    let facts: [ServiceOwnerDirectoryFact; 0] = [];
    let allowed = [AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(outcome, InheritanceOutcome::Unknown { evidence, known_candidates, .. }
        if known_candidates.is_empty() && evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Relation {
                reason: InheritanceUnknownReason::MissingServiceOwnerFact, ..
            })))
    );
    Ok(())
}

#[test]
fn intermediate_missing_direct_observation_blocks_directory_assignment_and_recovers()
-> Result<(), Box<dyn Error>> {
    let root = resource("aws::ecs::service", "intermediate-root")?;
    let parent = resource("aws::ecs::service", "intermediate-parent")?;
    let owner = resource("aws::team::owner", "intermediate-owner")?;
    let resources = [root.clone(), parent.clone()];
    let observed = observations(&resources, &[TagCoverage::Complete; 2])?;
    let direct = direct_queries(&resources, &observed);
    let root_observed = observations(std::slice::from_ref(&root), &[TagCoverage::Complete])?;
    let root_direct = direct_queries(std::slice::from_ref(&root), &root_observed);
    let edges = [
        InheritanceEdge::new(
            root.clone(),
            parent.clone(),
            InheritanceRelation::Allowed(AllowedRelation::StackParent),
            EdgeSource::Model,
            ScopeOutcome::Complete,
        ),
        InheritanceEdge::new(
            parent.clone(),
            owner.clone(),
            InheritanceRelation::Allowed(AllowedRelation::ServiceOwner),
            EdgeSource::ReviewedRule,
            ScopeOutcome::Complete,
        ),
    ];
    let facts = [ServiceOwnerDirectoryFact::new(
        parent.clone(),
        DirectoryScope::for_service(&parent),
        DirectoryOwner::new(
            owner,
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:intermediate")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?];
    let allowed = [AllowedRelation::StackParent, AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let adverse = resolve_inherited_owner(&query(
        &root,
        &allowed,
        &edges,
        &root_direct,
        &facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            2,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(adverse, InheritanceOutcome::Unknown { evidence, known_candidates, .. }
        if evidence.iter().any(|item| matches!(item.kind,
            inventory_assessment::ownership::u03::UnknownEvidenceKind::Direct {
                reason: inventory_assessment::ownership
                    ::u02::UnknownReason::MissingResourceObservation,
                coverage: TagCoverage::Unobserved,
                ..
            })) && known_candidates.iter().any(|candidate|
                candidate.owner().as_str() == "team-blue"
                    && candidate.origin() == CandidateOrigin::ServiceOwnerDirectory))
    );
    let recovered = resolve_inherited_owner(&query(
        &root,
        &allowed,
        &edges,
        &direct,
        &facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            2,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(
        matches!(recovered, InheritanceOutcome::InheritedServiceOwner { owner: next_owner, .. }
        if next_owner.as_str() == "team-blue")
    );
    Ok(())
}

#[test]
fn directory_fact_without_matching_edge_cannot_create_an_owner() -> Result<(), Box<dyn Error>> {
    let service = resource("aws::ecs::service", "svc")?;
    let owner_resource = resource("aws::team::owner", "team-blue")?;
    let keys = [service.clone()];
    let observed = observations(&keys, &[TagCoverage::Complete])?;
    let direct = direct_queries(&keys, &observed);
    let fact = ServiceOwnerDirectoryFact::new(
        service.clone(),
        DirectoryScope::for_service(&service),
        DirectoryOwner::new(
            owner_resource,
            OwnerId::parse("team-blue")?,
            SourceRef::parse("directory:claimed")?,
        ),
        EdgeSource::ReviewedRule,
        ScopeOutcome::Complete,
    )?;
    let facts = [fact];
    let edges: [InheritanceEdge; 0] = [];
    let allowed = [AllowedRelation::ServiceOwner];
    let policy = policy()?;
    let outcome = resolve_inherited_owner(&query(
        &service,
        &allowed,
        &edges,
        &direct,
        &facts,
        QueryOptions::new(
            AccountClass::Dedicated,
            ScopeOutcome::Complete,
            1,
            None,
            None,
            &policy,
        ),
    ))?;
    ensure!(matches!(outcome, InheritanceOutcome::Unowned { .. }));
    Ok(())
}
