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

use super::{TestResult, peer};
use crate::falkor::{FalkorDb, server_timeout_ms};
use crate::{GraphError, cypher};
use std::sync::mpsc;
use std::time::Duration;
use tokio::time::Instant;

#[test]
fn server_budget_never_rounds_up_or_disables_the_timeout() -> TestResult {
    let now = Instant::now();
    for (remaining, expected) in [
        (Duration::ZERO, None),
        (Duration::from_nanos(999_999), None),
        (Duration::from_millis(1), Some(1)),
        (Duration::from_micros(1_999), Some(1)),
        (Duration::from_secs(10), Some(10_000)),
    ] {
        let deadline = now.checked_add(remaining).ok_or("deadline overflow")?;
        match (server_timeout_ms(deadline, now), expected) {
            (Ok(actual), Some(expected)) => assert_eq!(actual, expected),
            (Err(GraphError::Timeout), None) => {}
            (actual, expected) => return Err(format!("{actual:?} != {expected:?}").into()),
        }
    }
    Ok(())
}

#[tokio::test]
async fn an_exhausted_session_does_not_dispatch_a_graph_command() -> TestResult {
    let peer = peer::Peer::start(|query| Err(format!("expired read dispatched {query}")))?;
    let graph = FalkorDb::connect(&peer.endpoint, "expired-read")?;
    let mut session = graph.read_session().await?;
    session.deadline = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .ok_or("deadline underflow")?;
    let result = session.request("RETURN 1").await;
    drop(session);
    drop(graph);
    assert!(matches!(result, Err(GraphError::Timeout)));
    assert!(peer.finish().await?.is_empty());
    Ok(())
}

#[tokio::test]
async fn successive_queries_share_the_remaining_server_budget() -> TestResult {
    let (send, receive) = mpsc::channel();
    let peer = peer::Peer::start_commands(move |command| {
        if command.first().map(String::as_str) != Some(cypher::READ_COMMAND)
            || command.get(3).map(String::as_str) != Some("TIMEOUT")
        {
            return Err(format!("unexpected read command {command:?}"));
        }
        let timeout = command
            .get(4)
            .ok_or("missing server timeout")?
            .parse::<u32>()
            .map_err(|error| error.to_string())?;
        send.send(timeout).map_err(|error| error.to_string())?;
        Ok(peer::empty())
    })?;
    let graph = FalkorDb::connect(&peer.endpoint, "remaining-read-budget")?;
    let mut session = graph.read_session().await?;
    session.request("RETURN 1").await?;
    let first = receive.try_recv()?;
    tokio::time::pause();
    tokio::time::advance(Duration::from_millis(250)).await;
    tokio::time::resume();
    session.request("RETURN 2").await?;
    let second = receive.try_recv()?;
    drop(session);
    drop(graph);
    assert!(first > 0 && first <= 10_000);
    assert!(second > 0 && second.saturating_add(250) <= first);
    assert_eq!(peer.finish().await?, vec!["RETURN 1", "RETURN 2"]);
    Ok(())
}

#[tokio::test]
async fn server_query_timeout_reply_maps_to_the_local_timeout() -> TestResult {
    let peer = peer::Peer::start(|_| Ok("-ERR Query timed out\r\n".into()))?;
    let graph = FalkorDb::connect(&peer.endpoint, "server-timeout")?;
    let mut session = graph.read_session().await?;
    let result = session.request("RETURN 1").await;
    drop(session);
    drop(graph);
    assert!(matches!(result, Err(GraphError::Timeout)));
    assert_eq!(peer.finish().await?, vec!["RETURN 1"]);
    Ok(())
}

#[tokio::test]
async fn other_server_errors_remain_command_failures() -> TestResult {
    let peer = peer::Peer::start(|_| Ok("-ERR Invalid query\r\n".into()))?;
    let graph = FalkorDb::connect(&peer.endpoint, "server-command")?;
    let mut session = graph.read_session().await?;
    let result = session.request("RETURN 1").await;
    drop(session);
    drop(graph);
    assert!(matches!(result, Err(GraphError::Command(_))));
    assert_eq!(peer.finish().await?, vec!["RETURN 1"]);
    Ok(())
}
