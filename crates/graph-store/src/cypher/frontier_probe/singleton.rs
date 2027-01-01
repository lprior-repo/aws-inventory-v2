use super::{Case, Direction, Fixture, Phase, TestResult, cleanup, loopback_client};
use crate::falkor::FalkorDb;
use std::time::{SystemTime, UNIX_EPOCH};

#[tokio::test]
#[ignore = "requires loopback INVENTORY_GRAPH_URL; isolated singleton query diagnostic"]
async fn native_singleton_control_probe() -> TestResult {
    let endpoint = std::env::var("INVENTORY_GRAPH_URL")?;
    let client = loopback_client(&endpoint)?;
    let name = format!(
        "inventory_singleton_control_probe_{}_{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let mut connection = client.get_multiplexed_async_connection().await?;
    let graphs: Vec<String> = redis::cmd("GRAPH.LIST")
        .query_async(&mut connection)
        .await?;
    assert!(!graphs.contains(&name), "fresh probe graph already exists");
    let graph = FalkorDb::connect(&endpoint, &name)?;
    let result = run_singletons(&graph).await;
    let cleanup = cleanup(&mut connection, &name).await;
    match (result, cleanup) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) | (Ok(()), Err(error)) => Err(error),
        (Err(error), Err(failed_cleanup)) => {
            Err(format!("{error}; cleanup failed: {failed_cleanup}").into())
        }
    }
}

async fn run_singletons(graph: &FalkorDb) -> TestResult {
    let fixture = Fixture::new()?;
    fixture.seed(graph).await?;
    for phase in [Phase::Absent, Phase::Present, Phase::OrderedControl] {
        fixture.configure(graph, phase).await?;
        for direction in [Direction::Both, Direction::Incoming] {
            Case::new(&fixture, 1, phase, direction)?
                .measure(graph)
                .await?;
        }
    }
    Ok(())
}
