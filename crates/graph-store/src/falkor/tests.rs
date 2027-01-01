mod boundary;
mod cycle;
mod deadline;
mod live_plan;
mod paged;
mod peer;
mod transport;

use super::*;
use crate::Provenance;
use inventory_core::inventory::{AccountId, Kind, Region, Relation, ResourceId};
use redis::Value;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn projection_identity_redacts_redis_credentials() -> TestResult {
    let graph = FalkorDb::connect("redis://inventory:s3cret@127.0.0.1:6379/0", "inventory")?;
    let (endpoint, name) = graph
        .target_identity()
        .ok_or("missing projection identity")?;
    if endpoint != "redis://127.0.0.1:6379/0" {
        return Err(format!("credentialed endpoint was stored as {endpoint}").into());
    }
    if endpoint.contains("s3cret") || endpoint.contains("inventory:") {
        return Err("projection identity retained Redis credentials".into());
    }
    if name != "inventory" {
        return Err("projection identity lost the graph name".into());
    }
    let plain = FalkorDb::connect("redis://127.0.0.1:6379", "inventory")?;
    let (plain_endpoint, _) = plain
        .target_identity()
        .ok_or("missing plain projection identity")?;
    if plain_endpoint != "redis://127.0.0.1:6379" {
        return Err("uncredentialed endpoint was rewritten".into());
    }
    Ok(())
}

fn owner() -> Result<NodeKey, Box<dyn std::error::Error>> {
    fixture_node("owner")
}

fn fixture_node(id: &str) -> Result<NodeKey, Box<dyn std::error::Error>> {
    Ok(NodeKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Example::Thing")?,
        id: ResourceId::parse(id)?,
    })
}

fn referred_edges<const N: usize>(
    endpoints: [(&NodeKey, &NodeKey); N],
    provenance: &str,
) -> Result<[EdgeRow; N], Box<dyn std::error::Error>> {
    let relation = Relation::parse("refers")?;
    let parsed_provenance = Provenance::parse(provenance)?;
    Ok(endpoints.map(|(from, to)| EdgeRow {
        from: from.clone(),
        to: to.clone(),
        relation: relation.clone(),
        provenance: parsed_provenance.clone(),
    }))
}

#[tokio::test]
async fn mutations_without_claim_are_refused_before_contacting_the_server() -> TestResult {
    let graph = FalkorDb::connect("redis://127.0.0.1:1", "unclaimed")?;
    let owner = owner()?;
    let row = NodeRow {
        key: owner.clone(),
        name: None,
        content_hash: [0; 32],
    };
    assert!(matches!(
        graph.try_create_isolated(std::slice::from_ref(&row)).await,
        Err(GraphError::ProjectionNotClaimed)
    ));
    let upsert = graph
        .upsert_node(&row)
        .await
        .err()
        .ok_or("expected an error")?;
    let replacement = graph
        .replace_edges(&owner, &[])
        .await
        .err()
        .ok_or("expected an error")?;
    let clear = graph.clear().await.err().ok_or("expected an error")?;
    assert_eq!(upsert.to_string(), "projection fence has not been claimed");
    assert_eq!(
        replacement.to_string(),
        "projection fence has not been claimed"
    );
    assert_eq!(clear.to_string(), "projection fence has not been claimed");
    Ok(())
}

fn reply(rows: Vec<Value>) -> Value {
    Value::Array(vec![Value::Array(Vec::new()), Value::Array(rows)])
}

#[test]
fn replacement_response_rejects_a_missing_or_mismatched_owner() -> TestResult {
    let owner = owner()?;
    let missing = response::replacement_owner(&reply(Vec::new()), &owner)
        .err()
        .ok_or("expected an error")?;
    assert_eq!(missing.to_string(), "replacement owner does not exist");
    let wrong = reply(vec![Value::Array(vec![Value::SimpleString(
        "wrong".into(),
    )])]);
    let error = response::replacement_owner(&wrong, &owner)
        .err()
        .ok_or("expected an error")?;
    assert_eq!(
        error.to_string(),
        "graph response is malformed or exceeds its row bound"
    );
    response::replacement_owner(
        &reply(vec![Value::Array(vec![Value::SimpleString(
            crate::encoding::digest(&owner)?,
        )])]),
        &owner,
    )?;
    Ok(())
}

#[test]
fn replacement_response_rejects_a_missing_edge_endpoint() -> TestResult {
    let owner = owner()?;
    let digest = crate::encoding::digest(&owner)?;
    let missing = reply(vec![Value::Array(vec![
        Value::SimpleString(digest.clone()),
        Value::Int(1),
        Value::Int(0),
    ])]);
    let error = response::replacement_owner(&missing, &owner)
        .err()
        .ok_or("expected an error")?;
    assert_eq!(
        error.to_string(),
        "replacement edge endpoint does not exist"
    );
    response::replacement_owner(
        &reply(vec![Value::Array(vec![
            Value::SimpleString(digest),
            Value::Int(1),
            Value::Int(1),
        ])]),
        &owner,
    )?;
    Ok(())
}

#[tokio::test]
async fn existing_resource_and_tag_indexes_do_not_reject_a_projection_claim() -> TestResult {
    let peer = peer::Peer::start(|query| match query {
        cypher::RESOURCE_INDEX | cypher::TAG_INDEX => {
            Ok("-ERR 'key' is already indexed\r\n".into())
        }
        _ => Err(format!("unexpected index query {query}")),
    })?;
    let graph = FalkorDb::connect(&peer.endpoint, "already_indexed")?;
    graph.claim_projection(1).await?;
    drop(graph);
    assert_eq!(
        peer.finish().await?,
        vec![cypher::RESOURCE_INDEX, cypher::TAG_INDEX]
    );
    Ok(())
}

#[tokio::test]
async fn a_superseded_session_releases_its_ownership_watch() -> TestResult {
    let peer = peer::Peer::superseded("00000000000000000009:9")?;
    let graph = FalkorDb::connect(&peer.endpoint, "superseded")?;
    let error = graph
        .claim_projection(1)
        .await
        .err()
        .ok_or("expected lost ownership")?;
    assert!(matches!(error, GraphError::OwnershipLost));
    drop(graph);
    assert_eq!(peer.finish().await?, vec!["UNWATCH"]);
    Ok(())
}

#[tokio::test]
async fn clear_stops_after_ten_million_vertices_and_a_final_probe() -> TestResult {
    let peer = peer::Peer::start(|query| match query {
        matched_query if matched_query == cypher::has_nodes() => {
            Ok("*2\r\n*0\r\n*1\r\n*1\r\n:1\r\n".into())
        }
        cypher::RESOURCE_INDEX | cypher::TAG_INDEX => Ok(peer::empty()),
        matched_query if matched_query == cypher::clear_page() => Ok(peer::empty()),
        _ => Err(format!("unexpected clear query {query}")),
    })?;
    let graph = FalkorDb::connect(&peer.endpoint, "clear_budget")?;
    graph.claim_projection(1).await?;
    let error = graph.clear().await.err().ok_or("expected an error")?;
    assert!(matches!(error, GraphError::Limits));
    drop(graph);
    let queries = peer.finish().await?;
    let expected = [cypher::RESOURCE_INDEX, cypher::TAG_INDEX]
        .into_iter()
        .chain((0..10_000).flat_map(|_| [cypher::has_nodes(), cypher::clear_page()]))
        .chain(std::iter::once(cypher::has_nodes()))
        .collect::<Vec<_>>();
    assert_eq!(queries, expected);
    assert_eq!(
        cypher::clear_page(),
        "MATCH (n) WITH n LIMIT 1000 DETACH DELETE n"
    );
    let deletes = queries
        .iter()
        .filter(|query| query.as_str() == cypher::clear_page())
        .count();
    assert_eq!(deletes.checked_mul(1_000), Some(10_000_000));
    Ok(())
}

#[tokio::test]
async fn an_expired_read_request_maps_to_timeout() -> TestResult {
    let peer = peer::Peer::start(|_| Ok(peer::empty()))?;
    let graph = FalkorDb::connect(&peer.endpoint, "timeout")?;
    let mut session = graph.read_session().await?;
    session.deadline = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .ok_or("deadline underflow")?;
    let error = session
        .request("MATCH (n) RETURN n LIMIT 1")
        .await
        .err()
        .ok_or("expected an error")?;
    assert!(matches!(error, GraphError::Timeout));
    drop(session);
    drop(graph);
    peer.finish().await?;
    Ok(())
}

#[tokio::test]
async fn tag_affiliations_return_the_exact_scoped_rows_and_provenance() -> TestResult {
    let key = owner()?;
    let expected_query = cypher::tag_affiliations(&key, 3)?;
    let peer = peer::Peer::start(move |query| {
        if query != expected_query {
            return Err(format!("unexpected tag query {query}"));
        }
        Ok(peer::rows(&[
            vec![
                "123456789012".into(),
                "us-east-1".into(),
                "team".into(),
                "platform".into(),
                "inventory.tags".into(),
            ],
            vec![
                "123456789012".into(),
                "us-east-1".into(),
                "tier".into(),
                "production".into(),
                "inventory.tags".into(),
            ],
        ]))
    })?;
    let graph = FalkorDb::connect(&peer.endpoint, "tag_rows")?;
    let affiliations = graph.tag_affiliations(&key, 2).await?;
    let affiliation = |next_key: &str, value: &str| crate::TagAffiliation {
        tag: crate::ScopedTag {
            account: "123456789012".into(),
            region: "us-east-1".into(),
            key: next_key.into(),
            value: value.into(),
        },
        provenance: "inventory.tags".into(),
    };
    assert_eq!(
        affiliations,
        crate::TagAffiliations {
            affiliations: vec![
                affiliation("team", "platform"),
                affiliation("tier", "production")
            ],
            truncated: false,
        }
    );
    drop(graph);
    assert_eq!(peer.finish().await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn neighborhood_and_root_tags_use_the_same_read_connection() -> TestResult {
    let root = owner()?;
    let key = std::slice::from_ref(&root);
    let expected = [
        cypher::layer(key, &[], 4, Direction::Both)?,
        cypher::induced(key, 4)?,
        cypher::tag_affiliations(&root, 2)?,
    ];
    let tag_query = expected.last().ok_or("missing tag query")?.clone();
    let peer = peer::Peer::start(move |query| {
        if query == tag_query {
            return Ok(peer::rows(&[vec![
                "123456789012".into(),
                "us-east-1".into(),
                "team".into(),
                "platform".into(),
                "inventory.tags".into(),
            ]]));
        }
        Ok(peer::empty())
    })?;
    let graph = FalkorDb::connect(&peer.endpoint, "neighbors_and_tags")?;
    let (neighborhood, tags) = graph
        .neighbors_with_tags(&root, GraphLimits::new(1, 3, 3)?, 1)
        .await?;
    assert_eq!(
        neighborhood,
        GraphNeighborhood {
            edges: Vec::new(),
            truncation: crate::Truncation::Complete
        }
    );
    assert_eq!(
        tags,
        crate::TagAffiliations {
            affiliations: vec![crate::TagAffiliation {
                tag: crate::ScopedTag {
                    account: "123456789012".into(),
                    region: "us-east-1".into(),
                    key: "team".into(),
                    value: "platform".into(),
                },
                provenance: "inventory.tags".into(),
            }],
            truncated: false,
        }
    );
    drop(graph);
    assert_eq!(peer.finish().await?, expected);
    Ok(())
}

mod replacement;
mod triangle;
