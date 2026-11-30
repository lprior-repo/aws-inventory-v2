use super::*;
use crate::worker::tests::support::transport::read_command;
use tokio::io::AsyncWriteExt;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_isolated_graph_root_refreshes_selected_sql_metadata() -> TestResult {
    let fixture = pg::Fixture::empty().await?;
    let result = refresh_isolated(&fixture).await;
    fixture.finish().await?;
    result
}

async fn refresh_isolated(fixture: &pg::Fixture) -> TestResult {
    let root = pg::root();
    fixture
        .commit("before", &root.account, &root.region, 0, &[&root.id], 10)
        .await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let worker = isolated_worker(fixture, &listener)?;
    let (counts, rows, total) = snapshot(&worker).await?;
    let mut data = crate::data::Data::default();
    data.set_counts(counts);
    data.replace_page(rows, total, false);
    let before = data.selected_row().cloned().ok_or("initial root missing")?;
    fixture
        .commit("after", &root.account, &root.region, 0, &[&root.id], 10_000)
        .await?;
    let expanded = expand_isolated(&worker, root.clone(), listener).await?;
    let reader = Database::open(fixture.url()).await?;
    let stored = reader.detail(&root).await?.ok_or("stored root missing")?;
    let expected = projection::row_from_resource(&stored)?;
    assert_ne!(before.content_hash, expected.content_hash);
    assert_ne!(before.record_bytes, expected.record_bytes);
    assert_eq!(expanded.nodes, vec![expected.clone()]);
    assert!(expanded.edges.is_empty());
    data.set_graph(expanded, None);
    data.reconcile_selected_with_graph();
    assert_eq!(data.selected_row(), Some(&expected));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_missing_graph_root_retains_placeholder_without_sql_metadata() -> TestResult {
    let fixture = pg::Fixture::empty().await?;
    let result = missing_isolated(&fixture).await;
    fixture.finish().await?;
    result
}

async fn missing_isolated(fixture: &pg::Fixture) -> TestResult {
    let root = pg::root();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let worker = isolated_worker(fixture, &listener)?;
    let (_, rows, total) = snapshot(&worker).await?;
    assert!(rows.is_empty());
    assert_eq!(total, 0);
    let expanded = expand_isolated(&worker, root.clone(), listener).await?;
    let expected = projection::graph_from_edges(&root, Vec::new())?;
    assert_eq!(expanded, expected);
    assert_eq!(expanded.nodes.len(), 1);
    let row = expanded.nodes.first().ok_or("placeholder root missing")?;
    assert_eq!(row.record_bytes, None);
    assert_eq!(row.content_hash, None);
    assert!(row.tags.is_empty());
    assert_eq!(row.tag_observation, None);
    Ok(())
}

fn isolated_worker(
    fixture: &pg::Fixture,
    listener: &tokio::net::TcpListener,
) -> TestResult<DataWorker> {
    Ok(DataWorker::start(
        WorkerConfig {
            database: Some(fixture.url().to_owned()),
            graph_url: Some(format!("redis://{}", listener.local_addr()?)),
            graph_name: Some("isolated".into()),
            ..WorkerConfig::default()
        },
        SignalToUI::default(),
    ))
}

async fn expand_isolated(
    worker: &DataWorker,
    root: GraphNode,
    listener: tokio::net::TcpListener,
) -> TestResult<Graph> {
    worker.expand(root)?;
    let server = tokio::time::timeout(Duration::from_secs(5), empty_graph(listener));
    let (served, expanded) = tokio::join!(server, graph(worker));
    served??;
    expanded
}

/// Scripted graph topology only; the worker reads actual PostgreSQL metadata.
async fn empty_graph(listener: tokio::net::TcpListener) -> TestResult {
    // Neighborhood layer + induced edges share a connection; tags use the next.
    for expected_queries in [2, 1] {
        let (socket, _) = listener.accept().await?;
        let mut reader = tokio::io::BufReader::new(socket);
        let mut queries = 0_usize;
        for _ in 0..8 {
            let command = read_command(&mut reader).await?;
            let reply: &[u8] = match command.first().map(String::as_str) {
                Some("CLIENT" | "SELECT") => b"+OK\r\n",
                Some("GRAPH.RO_QUERY") => {
                    queries = queries.saturating_add(1);
                    b"*3\r\n*0\r\n*0\r\n*0\r\n"
                }
                other => return Err(format!("unexpected graph command: {other:?}").into()),
            };
            reader.get_mut().write_all(reply).await?;
            if queries == expected_queries {
                break;
            }
        }
        assert_eq!(queries, expected_queries, "graph command budget exhausted");
    }
    Ok(())
}
