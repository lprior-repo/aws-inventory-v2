use super::*;
use inventory_control::{
    AuthToken, Client, ClientOptions, Endpoint, Id, Job, JobState, Request, Response,
};
use std::collections::BTreeSet;
use tokio_util::sync::CancellationToken;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn warm_daemon_reuses_catalog_transport_and_credentials_and_drains() -> Result<()> {
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Complete,
    )
    .await?;
    let token_file = session.fixture.root.path().join("control-token");
    AuthToken::create_file(&token_file)?;
    let reserved = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = reserved.local_addr()?;
    drop(reserved);
    let mut child = session
        .fixture
        .daemon(&session.peer, session.database.url(), address, &token_file)
        .spawn()?;
    let stdout = child.stdout.take().context("daemon stdout")?;
    let stderr = child.stderr.take().context("daemon stderr")?;
    let mut tasks = tokio::task::JoinSet::new();
    tasks.spawn(async move {
        Ok::<_, std::io::Error>(("stdout", fixture::bounded_output(stdout).await?))
    });
    tasks.spawn(async move {
        Ok::<_, std::io::Error>(("stderr", fixture::bounded_output(stderr).await?))
    });
    let result = tokio::time::timeout(DEADLINE, async {
        let client = Client::with_endpoint(
            Endpoint::loopback(address, AuthToken::load(&token_file)?)?,
            ClientOptions::default(),
        )?;
        let cancel = CancellationToken::new();
        ready(&client, &cancel).await?;
        let first = submit(&client, &cancel).await?;
        ensure!(
            first.state == JobState::Complete,
            "first daemon job: {first:?}"
        );
        let first_report = report(
            &client,
            &first.id,
            &session.fixture.root.path().join("one.cbor"),
            &cancel,
        )
        .await?;
        ensure!(
            number(&first_report, "/fleet/totals/resource_writes")? == 24,
            "first writes: {first_report}"
        );
        for account in [FIRST, SECOND] {
            ensure!(
                session.bucket_rows(account).await? == 6,
                "warm daemon omitted an account's buckets"
            );
        }
        let first_requests = session.peer.scenario.requests()?;
        let first_request_count = first_requests.len();
        let first_connections = first_requests
            .iter()
            .filter(|request| request.root.is_some())
            .map(|request| request.connection_id)
            .collect::<BTreeSet<_>>();
        ensure!(!first_connections.is_empty(), "first job made no AWS calls");
        session.fixture.remove_cold_inputs()?;
        let second = submit(&client, &cancel).await?;
        ensure!(
            second.state == JobState::Complete,
            "second daemon job: {second:?}"
        );
        let second_report = report(
            &client,
            &second.id,
            &session.fixture.root.path().join("two.cbor"),
            &cancel,
        )
        .await?;
        let reused_connection = session
            .peer
            .scenario
            .requests()?
            .iter()
            .skip(first_request_count)
            .any(|request| {
                request.root.is_some() && first_connections.contains(&request.connection_id)
            });
        ensure!(
            reused_connection,
            "warm job did not reuse a live TLS connection"
        );
        ensure!(
            number(&second_report, "/fleet/totals/resource_writes")? == 0,
            "unchanged writes: {second_report}"
        );
        ensure!(
            number(&second_report, "/fleet/totals/rows")? == 24,
            "unchanged row accounting: {second_report}"
        );
        ensure!(
            number(&first_report, "/writer_cumulative_after/committed_pages")? == 8,
            "first warm job bypassed group commit: {first_report}"
        );
        ensure!(
            number(&second_report, "/writer_cumulative_before/committed_pages")? == 8
                && number(&second_report, "/writer_cumulative_after/committed_pages")? == 16,
            "warm writer counters reset or committed pages were omitted: {second_report}"
        );
        ensure!(
            number(
                &second_report,
                "/writer_cumulative_after/payload_bytes_reserved"
            )? == 0,
            "job published before writer payloads settled: {second_report}"
        );
        ensure!(
            transport_delta(&first_report, "requests_sent")? > 0
                && transport_delta(&first_report, "bytes_read")? > 0
                && transport_delta(&first_report, "request_errors")? == 0,
            "first job transport counters: {first_report}"
        );
        ensure!(
            transport_delta(&second_report, "requests_sent")? > 0
                && transport_delta(&second_report, "bytes_read")? > 0
                && transport_delta(&second_report, "request_errors")? == 0,
            "warm job transport counters: {second_report}"
        );
        ensure!(
            number(&second_report, "/credential_refresh_cumulative/admitted")?
                == number(&first_report, "/credential_refresh_cumulative/admitted")?,
            "warm credential cache reloaded cold files"
        );
        let Response::Status(status) = client.request(&Request::Ping {}, &cancel).await? else {
            anyhow::bail!("status response");
        };
        ensure!(
            status.running == 0 && status.retained == 2,
            "job finalization"
        );
        ensure!(
            matches!(
                client.request(&Request::Drain {}, &cancel).await?,
                Response::Draining
            ),
            "drain acknowledgement"
        );
        let resolved_status = child.wait().await?;
        ensure!(resolved_status.success(), "daemon exited {resolved_status}");
        ensure!(
            tokio::net::TcpStream::connect(address).await.is_err(),
            "listener not closed after drain"
        );
        let owners: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM inventory.fleet_control_services WHERE owner IS NOT NULL",
        )
        .fetch_one(&session.pool)
        .await?;
        ensure!(owners == 0, "control lease remains owned");
        session.no_live_leases().await
    })
    .await;
    let mut failure = match result {
        Ok(resolved_result) => resolved_result.err(),
        Err(error) => Some(error.into()),
    };
    if failure.is_some() {
        child
            .kill()
            .await
            .context("killing and reaping failed warm worker")?;
    }
    let mut output = None;
    let mut errors = None;
    while let Some(joined) = tasks.join_next().await {
        let (kind, bytes) = joined??;
        if kind == "stdout" {
            output = Some(bytes);
        } else {
            errors = Some(bytes);
        }
    }
    if let Some(error) = failure.take() {
        let inner_errors = errors.unwrap_or_default();
        return session
            .finish(Err(error.context(format!(
                "daemon stderr: {}",
                String::from_utf8_lossy(&inner_errors)
            ))))
            .await;
    }
    let summary = crate::decode_report(output.as_deref().context("daemon summary")?)?;
    ensure!(
        number(&summary, "/jobs_complete")? == 2,
        "daemon summary count"
    );
    session.finish(Ok(())).await
}

fn transport_delta(report: &Value, field: &str) -> Result<u64> {
    let before = number(report, &format!("/transport_cumulative_before/{field}"))?;
    let after = number(report, &format!("/transport_cumulative_after/{field}"))?;
    after
        .checked_sub(before)
        .with_context(|| format!("transport counter regressed for {field}: {report}"))
}

async fn ready(client: &Client, cancel: &CancellationToken) -> Result<()> {
    for _ in 0..1000 {
        if matches!(client.request(&Request::Ping {},cancel).await,Ok(Response::Status(status)) if status.accepting)
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    anyhow::bail!("daemon did not become ready")
}

async fn submit(client: &Client, cancel: &CancellationToken) -> Result<Job> {
    let Response::Submitted { job, .. } = client
        .request(
            &Request::Submit {
                idempotency_key: Id::new(),
                label: "warm E2E".to_owned(),
            },
            cancel,
        )
        .await?
    else {
        anyhow::bail!("submit response");
    };
    Ok(client
        .wait(&job.id, Duration::from_secs(60), cancel)
        .await?)
}

async fn report(
    client: &Client,
    id: &Id,
    path: &std::path::Path,
    cancel: &CancellationToken,
) -> Result<Value> {
    let mut output = tokio::fs::File::create(path).await?;
    client.report_to(id, &mut output, cancel).await?;
    crate::decode_report(&tokio::fs::read(path).await?)
}
