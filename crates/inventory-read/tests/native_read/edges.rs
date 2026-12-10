use crate::{TestResult, support};
use inventory_read::{
    model::{EdgeCursor, EdgePageRequest},
    pg::Database,
};

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn graph_first_page_merges_directions_and_keeps_provenance_in_cursor() -> TestResult {
    let fixture = support::Fixture::new().await?;
    let hub = support::node("111111111111", "us-east-1", 0, "shared");
    let target = support::node("222222222222", "eu-west-1", 0, "shared");
    let isolated = support::node("222222222222", "us-west-2", 1, "shared");
    let incoming = support::edge(&support::root(), &hub, "replica", "catalog");
    let first_self = support::edge(&hub, &hub, "self", "alpha");
    let second_self = support::edge(&hub, &hub, "self", "zeta");
    let outgoing = support::edge(&hub, &target, "replica", "catalog");
    for edge in [&outgoing, &second_self, &first_self] {
        fixture.edge(edge).await?;
    }

    let database = Database::open(fixture.url()).await?;
    let mut snapshot = database.snapshot().await?;
    let first = snapshot
        .edges_page(
            &hub,
            EdgePageRequest {
                limit: 2,
                after: None,
            },
        )
        .await?;
    assert_eq!(first.total_matching, 4);
    assert_eq!(
        first.next,
        Some(EdgeCursor {
            edge: first_self.clone(),
        })
    );
    assert_eq!(first.edges, [incoming, first_self]);
    let second = snapshot
        .edges_page(
            &hub,
            EdgePageRequest {
                limit: 2,
                after: first.next,
            },
        )
        .await?;
    assert_eq!(second.total_matching, 4);
    assert_eq!(second.edges, [second_self, outgoing]);
    assert!(second.next.is_none());

    let empty = snapshot
        .edges_page(
            &isolated,
            EdgePageRequest {
                limit: 2,
                after: None,
            },
        )
        .await?;
    assert_eq!(empty.total_matching, 0);
    assert!(empty.edges.is_empty());
    assert!(empty.next.is_none());
    snapshot.finish().await?;
    drop(database);
    fixture.finish().await
}
