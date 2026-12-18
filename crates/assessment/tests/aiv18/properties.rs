use inventory_assessment::maps::graph::{CanonicalGraph, SnapshotCoverage, SnapshotEvidence};
use inventory_assessment::maps::html_path::{PathEndpoint, select_path};
use inventory_assessment::maps::path::PathLimits;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;

fn key(id: &str) -> Option<ResourceKey> {
    Some(ResourceKey {
        account: AccountId::parse("123456789012").ok()?,
        region: Region::parse("us-east-1").ok()?,
        kind: Kind::parse("aws::ec2::instance").ok()?,
        id: ResourceId::parse(id).ok()?,
    })
}

proptest! {
    #[test]
    fn invalid_endpoint_selection_never_produces_a_path_result(
        source_choice in 0usize..5,
        target_choice in 0usize..5,
    ) {
        let Some(nodes) = [key("a"), key("b"), key("c")]
            .into_iter()
            .collect::<Option<Vec<_>>>()
        else {
            prop_assert!(false, "fixture resource identities must parse");
            return Ok(());
        };
        let Some(foreign) = key("outside") else {
            prop_assert!(false, "foreign resource identity must parse");
            return Ok(());
        };
        let graph = match CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &nodes,
            edges: &[],
            evidence: &[],
        }) {
            Ok(graph) => graph,
            Err(_) => {
                prop_assert!(false, "unique fixture nodes must form a graph");
                return Ok(());
            }
        };
        let source = nodes.get(source_choice).or_else(|| {
            (source_choice == 4).then_some(&foreign)
        });
        let target = nodes.get(target_choice).or_else(|| {
            (target_choice == 4).then_some(&foreign)
        });
        let selection = match select_path(&graph, source, target, PathLimits::DEFAULT) {
            Ok(selection) => selection,
            Err(_) => {
                prop_assert!(false, "selection classification should not fail");
                return Ok(());
            }
        };
        if source_choice >= 3 {
            prop_assert_eq!(selection.invalid_endpoint(), Some(PathEndpoint::Source));
            prop_assert!(selection.result().is_none());
        } else if target_choice >= 3 {
            prop_assert_eq!(selection.invalid_endpoint(), Some(PathEndpoint::Target));
            prop_assert!(selection.result().is_none());
        } else {
            prop_assert!(selection.invalid_endpoint().is_none());
            prop_assert!(selection.result().is_some());
        }
    }
}
