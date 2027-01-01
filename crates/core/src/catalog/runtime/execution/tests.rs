use super::*;
use proptest::prelude::*;
use std::collections::BTreeSet;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn ids(values: &[usize]) -> Result<Vec<StageId>, ExecutionIndexError> {
    values.iter().map(|value| StageId::new(*value)).collect()
}

#[test]
fn disconnected_stages_remain_in_stable_topological_order() -> TestResult {
    let graph = graph::Graph::from_edges(6, vec![(3, StageId::new(1)?), (5, StageId::new(3)?)])?;
    assert_eq!(graph.topology, ids(&[0, 1, 2, 4, 3, 5])?);
    assert_eq!(graph.depths, vec![0, 0, 0, 1, 0, 2]);
    assert_eq!(graph.parents.get(Some(3)), ids(&[1])?);
    assert_eq!(graph.children.get(Some(1)), ids(&[3])?);
    Ok(())
}

#[test]
fn descendant_count_counts_each_stage_once_in_a_chain() -> TestResult {
    let graph = graph::Graph::from_edges(
        4,
        vec![
            (1, StageId::new(0)?),
            (2, StageId::new(1)?),
            (3, StageId::new(2)?),
        ],
    )?;
    let counts: Vec<usize> = (0..4)
        .map(|index| {
            Ok::<_, super::ExecutionIndexError>(graph.descendant_count(StageId::new(index)?))
        })
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(counts, vec![3, 2, 1, 0]);
    Ok(())
}

#[test]
fn descendant_count_does_not_double_count_shared_descendants() -> TestResult {
    let graph = graph::Graph::from_edges(
        4,
        vec![
            (1, StageId::new(0)?),
            (2, StageId::new(0)?),
            (3, StageId::new(1)?),
            (3, StageId::new(2)?),
        ],
    )?;
    assert_eq!(graph.descendant_count(StageId::new(0)?), 3);
    assert_eq!(graph.descendant_count(StageId::new(1)?), 1);
    assert_eq!(graph.descendant_count(StageId::new(3)?), 0);
    Ok(())
}

#[test]
fn duplicate_dependency_edges_are_one_obligation() -> TestResult {
    let parent = StageId::new(0)?;
    let graph = graph::Graph::from_edges(2, vec![(1, parent), (1, parent)])?;
    assert_eq!(graph.topology, ids(&[0, 1])?);
    assert_eq!(graph.depths, vec![0, 1]);
    assert_eq!(graph.parents.len(), 1);
    Ok(())
}

#[test]
fn cycles_invalid_vertices_and_depth_overflow_are_typed_failures() -> TestResult {
    for edges in [
        vec![(0, StageId::new(0)?)],
        vec![(0, StageId::new(1)?), (1, StageId::new(0)?)],
    ] {
        assert!(matches!(
            graph::Graph::from_edges(2, edges),
            Err(ExecutionIndexError::Cycle)
        ));
    }
    assert!(matches!(
        graph::Graph::from_edges(1, vec![(1, StageId::new(0)?)]),
        Err(ExecutionIndexError::Inconsistent)
    ));
    assert!(matches!(
        graph::Graph::from_edges(1, vec![(0, StageId::new(1)?)]),
        Err(ExecutionIndexError::Inconsistent)
    ));
    let edges = (1_usize..65_537)
        .map(|child| {
            Ok((
                child,
                StageId::new(child.checked_sub(1).ok_or("child underflow")?)?,
            ))
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    assert!(matches!(
        graph::Graph::from_edges(65_537, edges),
        Err(ExecutionIndexError::Depth)
    ));
    Ok(())
}

fn oracle(count: usize, edges: &[(usize, StageId)]) -> Option<Vec<u16>> {
    let mut depths = vec![None; count];
    for _ in 0..count {
        let mut changed = false;
        for index in 0..count {
            if depths.get(index).copied().flatten().is_some() {
                continue;
            }
            let mut depth = Some(0_u16);
            for (_, parent) in edges.iter().filter(|edge| edge.0 == index) {
                let inner_parent = parent
                    .index()
                    .and_then(|item_parent| depths.get(item_parent))
                    .copied()
                    .flatten();
                depth =
                    depth
                        .zip(inner_parent)
                        .and_then(|(inner_depth, nested_parent): (u16, u16)| {
                            nested_parent
                                .checked_add(1)
                                .map(|next| inner_depth.max(next))
                        });
            }
            if let Some(present_depth) = depth {
                *depths.get_mut(index)? = Some(present_depth);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    depths.into_iter().collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn bounded_topology_matches_scan_oracle(
        count in 1_usize..33,
        pairs in prop::collection::vec((0_usize..33, 0_usize..33), 0..160),
    ) {
        let edges = pairs.into_iter().filter(|(child, parent)| *child < count && *parent < count)
            .map(|(child, parent)| StageId::new(parent).map(|item_parent| (child, item_parent)))
            .collect::<Result<Vec<_>, _>>()?;
        let expected = oracle(count, &edges);
        match (expected, graph::Graph::from_edges(count, edges.clone())) {
            (None, Err(ExecutionIndexError::Cycle)) => {},
            (Some(present_expected), Ok(graph)) => {
                prop_assert_eq!(&graph.depths, &present_expected);
                prop_assert_eq!(graph.topology.len(), count);
                let unique = graph.topology.iter().copied().collect::<BTreeSet<_>>();
                prop_assert_eq!(unique.len(), count);
                for (child, parent) in edges {
                    let resolved_child = StageId::new(child)?;
                    let before = graph.topology.iter().position(|id| *id == parent);
                    let after = graph.topology.iter().position(|id| *id == resolved_child);
                    prop_assert!(before < after);
                }
            },
            _ => prop_assert!(false, "topology disagreed with bounded scan model"),
        }
    }

    #[test]
    fn consumer_union_is_sorted_deduplicated_and_exact(
        exact in prop::collection::vec(0_usize..64, 0..100),
        staged in prop::collection::vec(0_usize..64, 0..100),
        wildcard in prop::collection::vec(0_usize..64, 0..100),
    ) {
        let expected = exact.iter().chain(&staged).chain(&wildcard).copied()
            .map(PlanId::new).collect::<Result<BTreeSet<_>, _>>()?;
        let links = |values: Vec<usize>| values.into_iter().map(|id| PlanId::new(id).map(|id_iter| (0, id_iter)))
            .collect::<Result<Vec<_>, _>>();
        let mut wildcards = wildcard.into_iter().map(PlanId::new).collect::<Result<Vec<_>, _>>()?;
        wildcards.sort_unstable();
        wildcards.dedup();
        let consumers = consumers::Consumers {
            plans: adjacency::Adjacency::from_rows(1, links(exact)?)?,
            stages: adjacency::Adjacency::from_rows(1, links(staged)?)?,
            wildcards,
        };
        let actual = consumers.candidates(Some(PlanId::new(0)?), Some(StageId::new(0)?))
            .collect::<Vec<_>>();
        prop_assert_eq!(actual, expected.into_iter().collect::<Vec<_>>());
    }
}

#[test]
fn consumer_queries_keep_wildcards_for_unknown_producers() -> TestResult {
    let consumers = consumers::Consumers {
        plans: adjacency::Adjacency::from_rows(1, vec![(0, PlanId::new(0)?)])?,
        stages: adjacency::Adjacency::from_rows(1, Vec::new())?,
        wildcards: vec![PlanId::new(1)?],
    };
    assert_eq!(
        consumers.candidates(None, None).collect::<Vec<_>>(),
        vec![PlanId::new(1)?]
    );
    assert_eq!(
        consumers
            .candidates(Some(PlanId::new(0)?), None)
            .collect::<Vec<_>>(),
        vec![PlanId::new(0)?, PlanId::new(1)?]
    );
    Ok(())
}

#[test]
fn bounded_push_preserves_existing_state_when_exhausted() -> TestResult {
    let mut values = Vec::new();
    adjacency::push(&mut values, 7, 1, "fixture")?;
    assert!(matches!(
        adjacency::push(&mut values, 8, 1, "fixture"),
        Err(ExecutionIndexError::Bounds("fixture"))
    ));
    assert_eq!(values, vec![7]);
    Ok(())
}

#[test]
fn transform_depth_is_bounded_and_preserves_staged_producers() -> TestResult {
    use crate::catalog::runtime::{BindingTransform, ContextSource};
    let leaf = || BindingSource::ContextFromBranch {
        service: "fixture".into(),
        operation: "ListParents".into(),
        branch: "A".into(),
        source: ContextSource::Request,
        path: Box::default(),
    };
    let wrap = |depth| {
        (0..depth).fold(leaf(), |source, _| BindingSource::Transformed {
            source: Box::new(source),
            transform: BindingTransform::StripPrefix("/".into()),
        })
    };
    let maximum = wrap(15);
    let dependency::Dependency::Producer(producer) = dependency::dependency(&maximum)? else {
        return Err("staged producer lost".into());
    };
    assert_eq!(producer.branch, Some("A"));
    assert!(matches!(
        dependency::dependency(&wrap(16)),
        Err(ExecutionIndexError::SourceDepth)
    ));
    assert!(dependency::is_dependent(&BindingSource::ParentIdentity {
        path: Box::default()
    })?);
    assert!(!dependency::is_dependent(&BindingSource::RegionList)?);
    Ok(())
}

#[test]
fn invalid_capacity_configuration_is_rejected_before_preparation() {
    for limits in [
        ExecutionIndexLimits {
            max_plans: 0,
            ..Default::default()
        },
        ExecutionIndexLimits {
            max_plans: 65_537,
            ..Default::default()
        },
        ExecutionIndexLimits {
            max_stages: 0,
            ..Default::default()
        },
        ExecutionIndexLimits {
            max_stages: 1_048_577,
            ..Default::default()
        },
        ExecutionIndexLimits {
            max_dependency_edges: 16_777_217,
            ..Default::default()
        },
        ExecutionIndexLimits {
            max_consumer_links: 16_777_217,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            limits.validate(),
            Err(ExecutionIndexError::InvalidLimits)
        ));
    }
}
