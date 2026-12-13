use super::{connect_tcp, io_chain_any};
use crate::transport::deadline::{Phase, connect as with_deadline};
use http::Uri;
use std::collections::VecDeque;
use std::future::{Future, ready};
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;
use tower_service::Service;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type CallFuture = Pin<Box<dyn Future<Output = io::Result<usize>> + Send>>;

enum Step {
    Success(usize),
    Failure(io::ErrorKind, &'static str),
    DelayedUnreachable,
    Pending,
}

struct ScriptedService {
    steps: VecDeque<Step>,
    uris: Vec<Uri>,
}

impl ScriptedService {
    fn new(steps: impl IntoIterator<Item = Step>) -> Self {
        Self {
            steps: steps.into_iter().collect(),
            uris: Vec::new(),
        }
    }
}

impl Service<Uri> for ScriptedService {
    type Response = usize;
    type Error = io::Error;
    type Future = CallFuture;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        self.uris.push(uri);
        match self.steps.pop_front() {
            Some(Step::DelayedUnreachable) => Box::pin(async {
                tokio::time::sleep(Duration::from_secs(2)).await;
                Err(io::Error::from(io::ErrorKind::NetworkUnreachable))
            }),
            Some(Step::Success(value)) => Box::pin(ready(Ok(value))),
            Some(Step::Failure(kind, message)) => {
                Box::pin(ready(Err(io::Error::new(kind, message))))
            }
            Some(Step::Pending) => Box::pin(std::future::pending::<io::Result<usize>>()),
            None => Box::pin(ready(Err(io::Error::other("missing scripted result")))),
        }
    }
}

fn contains_kind(error: &io::Error, kind: io::ErrorKind) -> bool {
    io_chain_any(error, &|cause| cause.kind() == kind)
}

#[tokio::test]
async fn named_network_unreachable_retries_same_uri_and_recovers() -> TestResult {
    let mut service = ScriptedService::new([
        Step::Failure(io::ErrorKind::NetworkUnreachable, "route unavailable"),
        Step::Success(7),
    ]);
    let uri: Uri = "https://service.example.test/".parse()?;

    let result = connect_tcp(&mut service, uri.clone()).await?;

    crate::check_eq(result, 7)?;
    crate::check_eq(service.uris, vec![uri.clone(), uri])?;
    Ok(())
}

#[tokio::test]
async fn named_retry_returns_second_failure_and_makes_two_attempts() -> TestResult {
    let mut service = ScriptedService::new([
        Step::Failure(io::ErrorKind::NetworkUnreachable, "first route unavailable"),
        Step::Failure(io::ErrorKind::ConnectionRefused, "second endpoint refused"),
    ]);
    let uri: Uri = "https://service.example.test/".parse()?;

    let error = connect_tcp(&mut service, uri.clone())
        .await
        .err()
        .ok_or("expected the retry to fail")?;

    crate::check_eq(
        contains_kind(&error, io::ErrorKind::ConnectionRefused),
        true,
    )?;
    crate::check_eq(service.uris, vec![uri.clone(), uri])?;
    Ok(())
}

#[tokio::test]
async fn ip_literals_do_not_retry_network_unreachable_for_ipv4_or_ipv6() -> TestResult {
    for address in ["192.0.2.9", "[2001:db8::9]"] {
        let mut service = ScriptedService::new([
            Step::Failure(
                io::ErrorKind::NetworkUnreachable,
                "literal route unavailable",
            ),
            Step::Success(9),
        ]);
        let uri: Uri = format!("https://{address}/").parse()?;

        let error = connect_tcp(&mut service, uri)
            .await
            .err()
            .ok_or("expected the literal address attempt to fail")?;

        crate::check_eq(
            contains_kind(&error, io::ErrorKind::NetworkUnreachable),
            true,
        )?;
        crate::check_eq(service.uris.len(), 1)?;
    }
    Ok(())
}

#[tokio::test]
async fn refused_and_timed_out_named_routes_do_not_retry() -> TestResult {
    for kind in [io::ErrorKind::ConnectionRefused, io::ErrorKind::TimedOut] {
        let mut service =
            ScriptedService::new([Step::Failure(kind, "route failed"), Step::Success(1)]);
        let uri: Uri = "https://service.example.test/".parse()?;

        let error = connect_tcp(&mut service, uri)
            .await
            .err()
            .ok_or("expected the route attempt to fail")?;

        crate::check_eq(contains_kind(&error, kind), true)?;
        crate::check_eq(service.uris.len(), 1)?;
    }
    Ok(())
}

#[tokio::test]
async fn contradictory_dns_failure_preserves_initial_transient_route() -> TestResult {
    let mut service = ScriptedService::new([
        Step::Failure(io::ErrorKind::NetworkUnreachable, "first route unavailable"),
        Step::Failure(io::ErrorKind::NotFound, "no such host on fresh lookup"),
    ]);
    let uri: Uri = "https://service.example.test/".parse()?;

    let error = connect_tcp(&mut service, uri.clone())
        .await
        .err()
        .ok_or("expected the retry to preserve the first route failure")?;

    crate::check_eq(
        contains_kind(&error, io::ErrorKind::NetworkUnreachable),
        true,
    )?;
    crate::check_eq(!crate::error::is_name_resolution_error(&error), true)?;
    crate::check_eq(service.uris, vec![uri.clone(), uri])?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn named_route_retry_uses_the_single_outer_deadline() -> TestResult {
    let mut service = ScriptedService::new([Step::DelayedUnreachable, Step::Pending]);
    let uri: Uri = "https://service.example.test/".parse()?;
    let started = tokio::time::Instant::now();
    let budget = Duration::from_secs(3);

    let result = with_deadline(budget, connect_tcp(&mut service, uri)).await;

    crate::check_eq(result.err(), Some(Phase::Tcp))?;
    crate::check_eq(started.elapsed(), budget)?;
    crate::check_eq(service.uris.len(), 2)?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn dual_stack_route_recovery_respects_remaining_budget_and_exact_name() -> TestResult {
    for (host, budget, expected_ms) in [
        ("service.us-east-1.api.aws", 25, 7250),
        ("service.us-east-1.api.aws", 9, 2000),
        ("service.us-east-1.api.aws.example.org", 25, 2000),
        ("service.us-east-1.amazonaws.com", 25, 2000),
    ] {
        let begin = tokio::time::Instant::now();
        let mut service = ScriptedService::new([Step::DelayedUnreachable, Step::Success(9)]);
        let uri: Uri = format!("https://{host}/").parse()?;
        let result = with_deadline(
            Duration::from_secs(budget),
            connect_tcp(&mut service, uri.clone()),
        )
        .await??;
        crate::check_eq(result, 9)?;
        crate::check_eq(service.uris, vec![uri.clone(), uri])?;
        crate::check_eq(begin.elapsed(), Duration::from_millis(expected_ms))?;
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn dual_stack_route_recovery_keeps_original_tcp_deadline() -> TestResult {
    let begin = tokio::time::Instant::now();
    let mut service = ScriptedService::new([Step::DelayedUnreachable, Step::Pending]);
    let uri: Uri = "https://service.us-east-1.api.aws/".parse()?;
    let budget = Duration::from_secs(11);
    let result = with_deadline(budget, connect_tcp(&mut service, uri.clone())).await;
    crate::check_eq(result.err(), Some(Phase::Tcp))?;
    crate::check_eq(service.uris, vec![uri.clone(), uri])?;
    crate::check_eq(begin.elapsed(), budget)?;
    Ok(())
}
