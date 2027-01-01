#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::{TestResult, owner};
use crate::cypher::{self, Direction};
use crate::falkor::FalkorDb;
use crate::{
    EdgeRow, GraphBackend, GraphLimits, NodeKey, NodeRow, Provenance, TagRow, Truncation, response,
};
use inventory_core::inventory::{Relation, ResourceId};
use redis::{Value, aio::MultiplexedConnection};
use std::time::Duration;

const GRAPH: &str = "inventory_disposable_plan_test";

#[tokio::test]
#[ignore = "requires a fresh disposable FalkorDB on localhost; see README"]
async fn live_indexed_frontiers_preserve_order_and_neighbor_results() -> TestResult {
    let port = std::env::var("INVENTORY_TEST_FALKORDB_PORT")?.parse::<u16>()?;
    if port == 0 {
        return Err("fixture port must be nonzero".into());
    }
    tokio::time::timeout(Duration::from_secs(15), check(port)).await?
}

async fn check(port: u16) -> TestResult {
    let endpoint = format!("redis://127.0.0.1:{port}");
    let mut connection = redis::Client::open(endpoint.as_str())?
        .get_multiplexed_async_connection()
        .await?;
    let graphs: Vec<String> = redis::cmd("GRAPH.LIST")
        .query_async(&mut connection)
        .await?;
    if !graphs.is_empty() {
        return Err("refusing to seed a server that already contains graphs".into());
    }

    let graph = FalkorDb::connect(&endpoint, GRAPH)?;
    let root = owner()?;
    let left = node("left")?;
    let right = node("right")?;
    let edges = [edge(&root, &left)?, edge(&root, &right)?];
    seed(&graph, [&root, &left, &right], &edges).await?;
    verify_plans_and_order(&mut connection, &root, &left, &right, &edges).await?;
    verify_rust_reads(&graph, &root, &left, &edges).await
}

fn node(id: &str) -> Result<NodeKey, Box<dyn std::error::Error>> {
    let mut key = owner()?;
    key.id = ResourceId::parse(id)?;
    Ok(key)
}

fn edge(from: &NodeKey, to: &NodeKey) -> Result<EdgeRow, Box<dyn std::error::Error>> {
    Ok(EdgeRow {
        from: from.clone(),
        to: to.clone(),
        relation: Relation::parse("refers")?,
        provenance: Provenance::parse("fixture")?,
    })
}

async fn seed(graph: &FalkorDb, nodes: [&NodeKey; 3], edges: &[EdgeRow; 2]) -> TestResult {
    let [root, _, _] = nodes;
    graph.claim_projection(1).await?;
    for key in nodes {
        graph
            .upsert_node(&NodeRow {
                key: key.clone(),
                name: None,
                content_hash: [0; 32],
            })
            .await?;
    }
    graph.replace_edges(root, edges).await?;
    graph
        .upsert_tag(
            root,
            &TagRow {
                identity: [7; 32],
                key: "team".into(),
                value: "platform".into(),
            },
        )
        .await?;
    Ok(())
}

async fn verify_plans_and_order(
    connection: &mut MultiplexedConnection,
    root: &NodeKey,
    left: &NodeKey,
    right: &NodeKey,
    edges: &[EdgeRow; 2],
) -> TestResult {
    let [to_left, to_right] = edges;
    for (name, direction, single) in [
        ("both", Direction::Both, root),
        ("incoming", Direction::Incoming, left),
    ] {
        for (size, frontier) in [
            ("single", vec![single.clone()]),
            ("multi", vec![left.clone(), right.clone()]),
        ] {
            let query = cypher::layer(&frontier, &[], 5, direction)?;
            let plan: Vec<String> = redis::cmd("GRAPH.EXPLAIN")
                .arg(GRAPH)
                .arg(query)
                .query_async(connection)
                .await?;
            assert!(
                plan.iter()
                    .any(|line| line.contains("Node By Index Scan") && line.contains("s:Resource")),
                "{name} {size}: {plan:?}"
            );
        }
        for (first, second, expected) in [
            (left, right, [to_left, to_right]),
            (right, left, [to_right, to_left]),
        ] {
            let frontier = [first.clone(), second.clone()];
            let query = cypher::layer(&frontier, &[], 2, direction)?;
            let rows: Value = redis::cmd(cypher::READ_COMMAND)
                .arg(GRAPH)
                .arg(query)
                .query_async(connection)
                .await?;
            assert_eq!(response::edges(&rows, 2)?, expected.map(Clone::clone));
            let resolved_query = cypher::layer(&frontier, &[], 1, direction)?;
            let next_rows: Value = redis::cmd(cypher::READ_COMMAND)
                .arg(GRAPH)
                .arg(resolved_query)
                .query_async(connection)
                .await?;
            assert_eq!(response::edges(&next_rows, 1)?.len(), 1);
        }
    }
    Ok(())
}

async fn verify_rust_reads(
    graph: &FalkorDb,
    root: &NodeKey,
    left: &NodeKey,
    edges: &[EdgeRow; 2],
) -> TestResult {
    let [to_left, _] = edges;
    let limits = GraphLimits::new(1, 3, 4)?;
    assert_eq!(
        graph.blast_radius(left, limits).await?.edges.as_slice(),
        std::slice::from_ref(to_left)
    );

    let (neighbors, tags) = graph.neighbors_with_tags(root, limits, 1).await?;
    assert_eq!(neighbors.edges.len(), edges.len());
    assert!(edges.iter().all(|edge| neighbors.edges.contains(edge)));
    assert_eq!(neighbors.truncation, Truncation::Complete);
    assert!(!tags.truncated);
    let [tag] = tags.affiliations.as_slice() else {
        return Err("expected one root tag".into());
    };
    assert_eq!(tag.tag.account, root.account.as_str());
    assert_eq!(tag.tag.region, root.region.as_str());
    assert_eq!(tag.tag.key, "team");
    assert_eq!(tag.tag.value, "platform");
    assert_eq!(tag.provenance, "inventory.tags");
    Ok(())
}
