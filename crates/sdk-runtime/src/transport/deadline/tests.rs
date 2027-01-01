use super::{Handshake, Phase, connect, connect_timed, enter, record};
use crate::stats::{SharedStatistics, SocketTelemetry};
use crate::transport::{HttpClientOptions, build_sdk_client};
use aws_smithy_runtime_api::client::http::HttpConnector;
use aws_smithy_runtime_api::client::orchestrator::HttpRequest;
use std::future::pending;
use std::io;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::time::{Instant, sleep, timeout};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[tokio::test(start_paused = true)]
async fn concurrent_attempts_keep_independent_phases_and_one_deadline() {
    let start = Instant::now();
    let budget = Duration::from_secs(3);
    let dns = connect(budget, async {
        enter(Phase::Dns);
        pending::<()>().await
    });
    let tcp = connect(budget, pending::<()>());
    let tls = connect(budget, async {
        enter(Phase::Dns);
        sleep(Duration::from_secs(1)).await;
        enter(Phase::Tcp);
        sleep(Duration::from_secs(1)).await;
        enter(Phase::Tls);
        pending::<()>().await
    });
    let (inner_dns, inner_tcp, inner_tls) = tokio::join!(dns, tcp, tls);
    assert_eq!(inner_dns, Err(Phase::Dns));
    assert_eq!(inner_tcp, Err(Phase::Tcp));
    assert_eq!(inner_tls, Err(Phase::Tls));
    assert_eq!(start.elapsed(), budget);
}

#[tokio::test(start_paused = true)]
async fn finished_dial_reports_its_tcp_and_tls_time() {
    let budget = Duration::from_secs(3);
    let dialed = connect_timed(budget, async {
        enter(Phase::Dns);
        sleep(Duration::from_millis(100)).await;
        enter(Phase::Tcp);
        sleep(Duration::from_millis(40)).await;
        enter(Phase::Tls);
        sleep(Duration::from_millis(300)).await;
    })
    .await;
    let expected = Handshake {
        dns: Duration::ZERO,
        cached_dns: false,
        tcp: Duration::from_millis(40),
        tls: Duration::from_millis(300),
    };
    assert_eq!(dialed, Ok(((), Some(expected))));
    let plain = connect_timed(budget, async {
        enter(Phase::Tcp);
        sleep(Duration::from_millis(40)).await;
    })
    .await;
    assert_eq!(plain, Ok(((), None)));
}

#[test]
fn wrapped_deadlines_keep_their_phase_and_os_timeouts_remain_unattributed() {
    let telemetry = Arc::new(SocketTelemetry::default());
    let stats = SharedStatistics::default();
    stats.track_socket_telemetry(&telemetry);
    for phase in [Phase::Dns, Phase::Tcp, Phase::Tcp] {
        let err = io::Error::other(io::Error::new(io::ErrorKind::TimedOut, phase));
        record(&telemetry, &err);
    }
    record(&telemetry, &io::Error::from(io::ErrorKind::TimedOut));
    let counts = stats.snapshot();
    assert_eq!(counts.dns_deadlines, 1);
    assert_eq!(counts.tcp_deadlines, 2);
    assert_eq!(counts.tls_deadlines, 0);
}

#[tokio::test]
async fn stalled_tls_after_client_hello_is_counted_once_through_hyper() -> TestResult {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let client = build_sdk_client(HttpClientOptions {
        native_roots: false,
        max_connections: None,
        connect_timeout: Duration::from_millis(500),
        ..HttpClientOptions::default()
    })?;
    let stats = SharedStatistics::default();
    stats.track_socket_telemetry(&client.telemetry);
    let request = HttpRequest::get(format!("https://{}/", listener.local_addr()?))?;
    let future = client.connector().call(request);
    let receive = async {
        let (mut stream, _) = listener.accept().await?;
        let mut header = [0_u8; 1];
        stream.read_exact(&mut header).await?;
        crate::check_eq(header, [0x16])?;
        Ok::<_, io::Error>(stream)
    };
    let (result, socket) = timeout(Duration::from_secs(3), async {
        tokio::join!(future, receive)
    })
    .await?;
    let _stream = socket?;
    let error = result.err().ok_or("expected handshake deadline")?;
    crate::check_eq(error.is_timeout(), true)?;
    let counts = stats.snapshot();
    crate::check_eq(counts.connections_opened, 1)?;
    crate::check_eq(counts.timeouts, 1)?;
    crate::check_eq(counts.dns_deadlines, 0)?;
    crate::check_eq(counts.tcp_deadlines, 0)?;
    crate::check_eq(counts.tls_deadlines, 1)?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn recovery_is_per_attempt_and_cannot_delay_both_dns_and_route_retries() {
    const HOST: &str = "example.us-west-1.api.aws";
    let budget = Duration::from_secs(25);
    let begin = Instant::now();
    let retry = || {
        connect(budget, async {
            super::before_retry(HOST).await;
            super::before_retry(HOST).await;
            begin.elapsed()
        })
    };
    let (first, second) = tokio::join!(retry(), retry());
    assert_eq!(first, Ok(Duration::from_millis(5_250)));
    assert_eq!(second, first);
    super::before_retry(HOST).await;
    assert_eq!(begin.elapsed(), Duration::from_millis(5_250));
}
