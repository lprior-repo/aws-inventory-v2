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

use super::{TestResult, owner, peer};
use crate::falkor::FalkorDb;
use crate::{EdgeRow, GraphBackend, MAX_QUERY_BYTES, NodeKey, Provenance, cypher};
use inventory_core::inventory::{Relation, ResourceId};

fn maximum_edges() -> Result<(NodeKey, Vec<EdgeRow>), Box<dyn std::error::Error>> {
    let key = owner()?;
    let edge = EdgeRow {
        from: key.clone(),
        to: key.clone(),
        relation: Relation::parse(&"A".repeat(128))?,
        provenance: Provenance::parse(&"\\".repeat(128))?,
    };
    Ok((key, vec![edge; 2_000]))
}

#[tokio::test]
async fn maximum_width_2000_edge_replacement_emits_only_bounded_queries() -> TestResult {
    let (key, edges) = maximum_edges()?;
    let error = cypher::replace_edges(&key, &edges)
        .err()
        .ok_or("expected a row-limit error")?;
    assert_eq!(
        error.to_string(),
        "graph traversal or page limit is invalid"
    );
    let reply = peer::confirmed(&crate::encoding::digest(&key)?, edges.len());
    let peer = peer::Peer::start(move |query| {
        if matches!(query, cypher::RESOURCE_INDEX | cypher::TAG_INDEX) {
            Ok(peer::empty())
        } else {
            Ok(reply.clone())
        }
    })?;
    let graph = FalkorDb::connect(&peer.endpoint, "maximum_width")?;
    graph.claim_projection(1).await?;
    graph.replace_edges(&key, &edges).await?;
    drop(graph);
    let queries = peer
        .finish()
        .await?
        .into_iter()
        .filter(|query| !matches!(query.as_str(), cypher::RESOURCE_INDEX | cypher::TAG_INDEX))
        .collect::<Vec<_>>();
    assert_eq!(queries.len(), 1);
    assert_eq!(
        queries.first(),
        Some(&cypher::Replacement::new(&key).stage(&edges)?.finish()?)
    );
    assert_eq!(
        queries
            .iter()
            .map(|query| query.matches("DELETE old").count())
            .sum::<usize>(),
        1
    );
    assert_eq!(
        queries
            .iter()
            .map(|query| query.matches(" END | MERGE ").count())
            .collect::<Vec<_>>(),
        vec![1]
    );
    let bytes = queries.iter().map(String::len).collect::<Vec<_>>();
    println!("2000 maximum-width edges: emitted query bytes={bytes:?}; limit={MAX_QUERY_BYTES}");
    assert!(
        bytes
            .iter()
            .all(|item_bytes| *item_bytes <= MAX_QUERY_BYTES)
    );
    Ok(())
}

#[tokio::test]
async fn a_foreign_edge_in_a_large_replacement_is_rejected_before_the_clear() -> TestResult {
    let (key, mut edges) = maximum_edges()?;
    let mut foreign = key.clone();
    foreign.id = ResourceId::parse("foreign")?;
    let edge = edges.last_mut().ok_or("missing final edge")?;
    edge.from = foreign.clone();
    edge.to = foreign;
    let graph = FalkorDb::connect("redis://127.0.0.1:1/", "no_io")?;
    let error = graph
        .replace_edges(&key, &edges)
        .await
        .err()
        .ok_or("expected an unrelated edge")?;
    assert_eq!(
        error.to_string(),
        "replacement edge is not incident to its owner"
    );
    Ok(())
}

#[tokio::test]
async fn mixed_relation_replacement_writes_once_with_one_clause_per_label_and_direction()
-> TestResult {
    let key = owner()?;
    let edges = ["FIRST", "SECOND", "FIRST"]
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            Ok::<_, Box<dyn std::error::Error>>(EdgeRow {
                from: key.clone(),
                to: key.clone(),
                relation: Relation::parse(label)?,
                provenance: Provenance::parse(&format!("fixture-{index}"))?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let reply = peer::confirmed(&crate::encoding::digest(&key)?, edges.len());
    let peer = peer::Peer::start(move |query| {
        if matches!(query, cypher::RESOURCE_INDEX | cypher::TAG_INDEX) {
            Ok(peer::empty())
        } else {
            Ok(reply.clone())
        }
    })?;
    let graph = FalkorDb::connect(&peer.endpoint, "mixed-relations")?;
    graph.claim_projection(1).await?;
    graph.replace_edges(&key, &edges).await?;
    drop(graph);
    let queries = peer.finish().await?;
    assert_eq!(queries.len(), 3);
    let query = queries.last().ok_or("missing replacement")?;
    assert_eq!(query.matches("DELETE old").count(), 1);
    assert_eq!(query.matches(" UNWIND ").count(), 4);
    assert_eq!(query.matches(" END | MERGE ").count(), 2);
    assert_eq!(query.matches("found+count(peer)").count(), 2);
    for label in ["FIRST", "SECOND"] {
        assert!(query.contains(&format!("[:`{label}`")));
    }
    for edge in &edges {
        assert!(query.contains(edge.provenance.as_str()));
    }
    Ok(())
}

#[tokio::test]
async fn bulk_replacement_needs_confirmation_for_the_entire_set() -> TestResult {
    let (key, edges) = maximum_edges()?;
    let digest = crate::encoding::digest(&key)?;
    for reply in [
        peer::rows(&[vec![digest.clone()]]),
        peer::confirmed(&digest, 1),
    ] {
        let peer = peer::Peer::start(move |query| match query {
            cypher::RESOURCE_INDEX | cypher::TAG_INDEX => Ok(peer::empty()),
            _ => Ok(reply.clone()),
        })?;
        let graph = FalkorDb::connect(&peer.endpoint, "unconfirmed")?;
        graph.claim_projection(1).await?;
        assert!(matches!(
            graph.replace_edges(&key, &edges).await,
            Err(crate::GraphError::Response)
        ));
        drop(graph);
        assert_eq!(peer.finish().await?.len(), 3);
    }
    Ok(())
}
