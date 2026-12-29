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

use super::{TestResult, fixture_node, owner, peer, referred_edges};
use crate::falkor::FalkorDb;
use crate::{EdgeRow, GraphBackend, GraphError, NodeKey, Provenance, cypher};
use std::sync::{Arc, Mutex};

type TestValue<T> = Result<T, Box<dyn std::error::Error>>;
type Edges = Arc<Mutex<Vec<EdgeRow>>>;

#[derive(Clone, Copy)]
enum Failure {
    Limits,
    Transport,
    Unrelated,
}

impl Failure {
    fn page(self, edge: &EdgeRow, foreign: &EdgeRow) -> Result<Vec<EdgeRow>, GraphError> {
        match self {
            Self::Limits => Ok(vec![edge.clone(); crate::MAX_EDGES.saturating_add(1)]),
            Self::Transport => Err(GraphError::Transport("page 2 fetch failed".into())),
            Self::Unrelated => Ok(vec![foreign.clone()]),
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::Limits => "graph traversal or page limit is invalid",
            Self::Transport => "graph command failed: page 2 fetch failed",
            Self::Unrelated => "replacement edge is not incident to its owner",
        }
    }
}

fn fixture() -> TestValue<(NodeKey, [EdgeRow; 2], EdgeRow)> {
    let owner = owner()?;
    let first = fixture_node("first")?;
    let second = fixture_node("second")?;
    let [outgoing, incoming, foreign] = referred_edges(
        [(&owner, &first), (&second, &owner), (&second, &second)],
        "new",
    )?;
    Ok((owner, [outgoing, incoming], foreign))
}

fn stateful_peer(owner: &NodeKey, edges: &[EdgeRow; 2], state: Edges) -> TestValue<peer::Peer> {
    let [first, second] = edges.clone();
    let replace = cypher::replace_edges(owner, std::slice::from_ref(&first))?;
    let append = cypher::append_edges(owner, std::slice::from_ref(&second))?;
    let digest = crate::encoding::digest(owner)?;
    let owner = owner.clone();
    peer::Peer::start(move |query| {
        if matches!(query, cypher::RESOURCE_INDEX | cypher::TAG_INDEX) {
            return Ok(peer::empty());
        }
        let mut stored = state.lock().map_err(|error| error.to_string())?;
        if query == replace {
            stored.retain(|edge| edge.from != owner && edge.to != owner);
            stored.push(first.clone());
        } else if query == append {
            stored.push(second.clone());
        } else {
            return Err(format!("unexpected paged query {query}"));
        }
        Ok(peer::rows(&[vec![digest.clone()]]))
    })
}

async fn replay_after(failure: Failure) -> TestResult {
    let (owner, edges, foreign) = fixture()?;
    let [first, second] = &edges;
    let mut stale = first.clone();
    stale.provenance = Provenance::parse("stale")?;
    let state = Arc::new(Mutex::new(vec![stale, foreign.clone()]));
    let peer = stateful_peer(&owner, &edges, Arc::clone(&state))?;
    let graph = FalkorDb::connect(&peer.endpoint, "paged-replay")?;
    graph.claim_projection(1).await?;
    let pages =
        futures_util::stream::iter([Ok(vec![first.clone()]), failure.page(second, &foreign)]);
    let error = graph
        .replace_edges_paged(&owner, pages)
        .await
        .err()
        .ok_or("expected page 2 failure")?;
    assert_eq!(error.to_string(), failure.message());
    assert_eq!(
        *state.lock().map_err(|error| error.to_string())?,
        vec![foreign.clone(), first.clone()]
    );
    let pages = futures_util::stream::iter(
        edges
            .iter()
            .map(|edge| Ok::<_, GraphError>(vec![edge.clone()])),
    );
    graph.replace_edges_paged(&owner, pages).await?;
    assert_eq!(
        *state.lock().map_err(|error| error.to_string())?,
        vec![foreign, first.clone(), second.clone()]
    );
    drop(graph);
    let queries = peer.finish().await?;
    let replace = cypher::replace_edges(&owner, std::slice::from_ref(first))?;
    assert_eq!(queries.iter().filter(|query| **query == replace).count(), 2);
    assert_eq!(queries.len(), 5);
    Ok(())
}

async fn rejected_first_page_keeps_stored_edges(failure: Failure) -> TestResult {
    let (owner, edges, foreign) = fixture()?;
    let state = Arc::new(Mutex::new(edges.to_vec()));
    let peer = stateful_peer(&owner, &edges, Arc::clone(&state))?;
    let graph = FalkorDb::connect(&peer.endpoint, "paged-first")?;
    graph.claim_projection(1).await?;
    let [_, second] = &edges;
    let error = graph
        .replace_edges_paged(
            &owner,
            futures_util::stream::iter([failure.page(second, &foreign)]),
        )
        .await
        .err()
        .ok_or("expected page 1 failure")?;
    assert_eq!(error.to_string(), failure.message());
    assert_eq!(
        *state.lock().map_err(|error| error.to_string())?,
        edges.to_vec()
    );
    drop(graph);
    assert_eq!(
        peer.finish().await?,
        vec![cypher::RESOURCE_INDEX, cypher::TAG_INDEX]
    );
    Ok(())
}

#[tokio::test]
async fn an_oversized_first_page_deletes_nothing() -> TestResult {
    rejected_first_page_keeps_stored_edges(Failure::Limits).await
}

#[tokio::test]
async fn a_failed_first_fetch_deletes_nothing() -> TestResult {
    rejected_first_page_keeps_stored_edges(Failure::Transport).await
}

#[tokio::test]
async fn an_unrelated_first_page_deletes_nothing() -> TestResult {
    rejected_first_page_keeps_stored_edges(Failure::Unrelated).await
}

#[tokio::test]
async fn an_empty_stream_clears_the_owners_edges() -> TestResult {
    let (owner, _, _) = fixture()?;
    let clear = cypher::replace_edges(&owner, &[])?;
    let reply = peer::rows(&[vec![crate::encoding::digest(&owner)?]]);
    let peer = peer::Peer::start(move |query| match query {
        cypher::RESOURCE_INDEX | cypher::TAG_INDEX => Ok(peer::empty()),
        _ => Ok(reply.clone()),
    })?;
    let graph = FalkorDb::connect(&peer.endpoint, "paged-empty")?;
    graph.claim_projection(1).await?;
    graph
        .replace_edges_paged(
            &owner,
            futures_util::stream::iter(Vec::<Result<Vec<EdgeRow>, GraphError>>::new()),
        )
        .await?;
    drop(graph);
    assert_eq!(peer.finish().await?.last(), Some(&clear));
    Ok(())
}

#[tokio::test]
async fn given_limits_on_page_two_when_replayed_then_exact_new_edges_converge() -> TestResult {
    replay_after(Failure::Limits).await
}

#[tokio::test]
async fn given_transport_on_page_two_when_replayed_then_exact_new_edges_converge() -> TestResult {
    replay_after(Failure::Transport).await
}

#[tokio::test]
async fn given_unrelated_page_two_when_replayed_then_exact_new_edges_converge() -> TestResult {
    replay_after(Failure::Unrelated).await
}
