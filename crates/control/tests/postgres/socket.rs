use super::support::{Fixture, TestResult};
use inventory_control::{
    AuthToken, Client, ClientOptions, Endpoint, Id, JobState, OptionsSpec, Report, Request,
    Response, Server, ServerSignals,
};
use tokio_util::sync::CancellationToken;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn socket_submit_report_cancel_and_drain_are_durable() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let directory = tempfile::tempdir()?;
    let token = AuthToken::generate();
    let endpoint = Endpoint::loopback("127.0.0.1:0".parse()?, token.clone())?;
    let signals = ServerSignals::default();
    let server = Server::bind_endpoint(
        &endpoint,
        fixture.store.clone(),
        lease.clone(),
        signals.clone(),
    )
    .await?;
    let address = server.local_address()?.ok_or("TCP address")?;
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(server.run());
    let client = Client::with_endpoint(
        Endpoint::loopback(address, token)?,
        ClientOptions::default(),
    )?;
    let cancel = CancellationToken::new();
    let Response::Submitted { job, .. } = client
        .request(
            &Request::Submit {
                idempotency_key: Id::new(),
                label: "socket".to_owned(),
            },
            &cancel,
        )
        .await?
    else {
        return Err("submit response".into());
    };
    assert_eq!(fixture.store.job(&job.id).await?.state, JobState::Queued);
    let claim = fixture.store.claim(&lease).await?.ok_or("claim")?;
    let report = Report::encode(&vec!["abcdef".repeat(1024); 20], 1_048_576)?;
    fixture
        .store
        .finish(&lease, &claim, JobState::Complete, None, Some(&report))
        .await?;
    let output = directory.path().join("report.json");
    let mut file = tokio::fs::File::create(&output).await?;
    let (bytes, _) = client.report_to(&job.id, &mut file, &cancel).await?;
    assert_eq!(usize::try_from(bytes)?, report.bytes().len());
    assert_eq!(tokio::fs::read(&output).await?, report.bytes());
    let Response::Submitted { job: pending, .. } = client
        .request(
            &Request::Submit {
                idempotency_key: Id::new(),
                label: "cancel".to_owned(),
            },
            &cancel,
        )
        .await?
    else {
        return Err("submit response".into());
    };
    let Response::Job(cancelled) = client
        .request(&Request::Cancel { id: pending.id }, &cancel)
        .await?
    else {
        return Err("cancel response".into());
    };
    assert_eq!(cancelled.state, JobState::Cancelled);
    assert!(matches!(
        client.request(&Request::Drain {}, &cancel).await?,
        Response::Draining
    ));
    assert!(signals.draining.is_cancelled());
    assert!(!fixture.store.status().await?.accepting);
    signals.stop.cancel();
    while let Some(joined) = tasks.join_next().await {
        joined??;
    }
    assert!(tokio::net::TcpStream::connect(address).await.is_err());
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn stalled_client_releases_the_bounded_connection_slot_after_deadline() -> TestResult {
    let fixture = Fixture::new(OptionsSpec {
        clients: 1,
        request_timeout_ms: 100,
        ..OptionsSpec::default()
    })
    .await?;
    let lease = fixture.store.acquire().await?;
    let token = AuthToken::generate();
    let endpoint = Endpoint::loopback("127.0.0.1:0".parse()?, token.clone())?;
    let signals = ServerSignals::default();
    let server = Server::bind_endpoint(
        &endpoint,
        fixture.store.clone(),
        lease.clone(),
        signals.clone(),
    )
    .await?;
    let address = server.local_address()?.ok_or("TCP address")?;
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(server.run());
    let _stalled = tokio::net::TcpStream::connect(address).await?;
    let client = Client::with_endpoint(
        Endpoint::loopback(address, token)?,
        ClientOptions::default(),
    )?;
    let response = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        client.request(&Request::Ping {}, &CancellationToken::new()),
    )
    .await??;
    assert!(matches!(response, Response::Status(_)));
    signals.stop.cancel();
    while let Some(joined) = tasks.join_next().await {
        joined??;
    }
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn socket_startup_never_removes_a_regular_file_or_uses_a_public_directory() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("valuable");
    std::fs::write(&path, b"keep me")?;
    assert!(
        Server::bind(
            &path,
            fixture.store.clone(),
            lease.clone(),
            ServerSignals::default()
        )
        .await
        .is_err()
    );
    assert_eq!(std::fs::read(&path)?, b"keep me");
    std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o755))?;
    assert!(
        Server::bind(
            &directory.path().join("socket"),
            fixture.store.clone(),
            lease.clone(),
            ServerSignals::default()
        )
        .await
        .is_err()
    );
    std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o700))?;
    fixture.store.release(&lease).await?;
    fixture.finish().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn incorrect_token_cannot_submit_or_read_control_state() -> TestResult {
    let fixture = Fixture::new(OptionsSpec::default()).await?;
    let lease = fixture.store.acquire().await?;
    let signals = ServerSignals::default();
    let token = AuthToken::generate();
    let server = Server::bind_endpoint(
        &Endpoint::loopback("127.0.0.1:0".parse()?, token.clone())?,
        fixture.store.clone(),
        lease.clone(),
        signals.clone(),
    )
    .await?;
    let address = server.local_address()?.ok_or("address")?;
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(server.run());
    let invalid = Client::with_endpoint(
        Endpoint::loopback(address, AuthToken::generate())?,
        ClientOptions::default(),
    )?;
    let cancel = CancellationToken::new();
    assert!(
        invalid
            .request(
                &Request::Submit {
                    idempotency_key: Id::new(),
                    label: "unauthorized".to_owned()
                },
                &cancel
            )
            .await
            .is_err()
    );
    assert!(invalid.request(&Request::Ping {}, &cancel).await.is_err());
    assert_eq!(fixture.store.status().await?.retained, 0);
    let valid = Client::with_endpoint(
        Endpoint::loopback(address, token)?,
        ClientOptions::default(),
    )?;
    assert!(matches!(
        valid.request(&Request::Ping {}, &cancel).await?,
        Response::Status(_)
    ));
    signals.stop.cancel();
    while let Some(joined) = tasks.join_next().await {
        joined??;
    }
    fixture.store.release(&lease).await?;
    fixture.finish().await
}
