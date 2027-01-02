use super::*;
use crate::worker::tests::isolation::supervised_async;
use crate::worker::tests::real::fixtures::{ACCOUNT, Fixture, REGION, TestResult, root};
use inventory_harness::postgres::url_with_credentials;

fn thread_id(worker: &Worker) -> TestResult<thread::ThreadId> {
    Ok(worker
        .active
        .as_ref()
        .and_then(|s| s.thread.as_ref())
        .ok_or("no worker")?
        .thread()
        .id())
}

fn result<T>(pending: &Pending<T>) -> TestResult<Result<T, String>> {
    Ok(pending.receiver.recv_timeout(Duration::from_secs(10))?)
}

async fn wait_for_block(writer: &sqlx::PgPool) -> TestResult<bool> {
    let waiting = "SELECT EXISTS(SELECT FROM pg_locks WHERE relation='inventory.resources'::regclass AND NOT granted AND database=(SELECT oid FROM pg_database WHERE datname=current_database()))";
    for _ in 0..250 {
        if sqlx::query_scalar::<_, bool>(waiting)
            .fetch_one(writer)
            .await?
        {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Ok(false)
}

fn finish_cancel_cycle<T>(worker: &mut Worker, pending: &mut Pending<T>, stop: bool) -> TestResult {
    if stop {
        worker.stop();
        assert!(matches!(
            pending.receiver.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
        return Ok(());
    }
    pending.invalidate();
    assert!(matches!(result(pending)?, Err(message) if message.contains("cancelled")));
    Ok(())
}

async fn cancel_cycle(
    worker: &mut Worker,
    writer: &sqlx::PgPool,
    fixture: &Fixture,
    stop: bool,
) -> TestResult {
    let mut tx = writer.begin().await?;
    sqlx::query("LOCK TABLE inventory.resources IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    let mut pending = worker.impact(fixture.url(), root(), SignalToUI::default())?;
    let blocked = wait_for_block(writer).await?;
    assert!(blocked, "trace never reached the locked relation");
    finish_cancel_cycle(worker, &mut pending, stop)?;
    tx.rollback().await?;
    let next = worker.path(fixture.url(), root(), root(), SignalToUI::default())?;
    result(&next)??;
    Ok(())
}

fn accept_pending(listener: &std::net::TcpListener) -> TestResult<std::net::TcpStream> {
    for _ in 0..500 {
        match listener.accept() {
            Ok((socket, _)) => return Ok(socket),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err("no pending connection".into())
}

#[test]
fn deployed_traces_require_a_complete_snapshot_and_keep_their_own_scope() -> TestResult {
    let mut worker = Worker::default();
    assert!(matches!(
        worker.trace_source(false)?,
        TraceSource::Database(None)
    ));
    assert!(worker.trace_source(true).is_err());
    let mut estate = Estate::default();
    worker.set_deployments(Some(&estate));
    assert!(worker.trace_source(true).is_err());
    estate.nodes = vec![Row::default()].into();
    worker.set_deployment_count(Some(1));
    estate.edges_truncated = true;
    worker.set_deployments(Some(&estate));
    assert!(worker.trace_source(true).is_err());
    estate.edges_truncated = false;
    worker.set_deployments(Some(&estate));
    let TraceSource::Estate(snapshot) = worker.trace_source(true)? else {
        return Err("missing deployed scope".into());
    };
    worker.set_deployment_count(None);
    assert!(worker.trace_source(true).is_err());
    worker.set_deployment_count(Some(2));
    assert!(worker.trace_source(true).is_err());
    worker.set_deployment_count(Some(1));
    assert!(matches!(worker.trace_source(true)?, TraceSource::Estate(_)));
    worker.set_deployments(None);
    assert!(worker.trace_source(true).is_err());
    assert!(Arc::ptr_eq(&snapshot.rows, &estate.nodes));
    Ok(())
}

#[test]
fn backpressure_and_cancellation_apply_before_a_job_starts() -> TestResult {
    let (jobs, mut queued) = queue::channel(QUEUE_LIMIT);
    let mut worker = Worker {
        deployments: None,
        deployment_count: None,
        active: Some(Session {
            target: "fixture".into(),
            jobs,
            shutdown: oneshot::channel().0,
            thread: None,
        }),
        retiring: Vec::new(),
    };
    let mut pending = worker.impact("fixture", root(), SignalToUI::default())?;
    let second = worker.path("fixture", root(), root(), SignalToUI::default())?;
    assert!(matches!(
        worker.impact("fixture", root(), SignalToUI::default()),
        Err(message) if message.contains("full")
    ));
    pending.invalidate();
    let Job::Impact(_, _, mut ticket) = queued.try_recv()? else {
        return Err("wrong queue order".into());
    };
    assert!(matches!(
        ticket.cancelled.try_recv(),
        Err(oneshot::error::TryRecvError::Closed)
    ));
    drop(queued);
    assert!(matches!(
        second.receiver.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    Ok(())
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
fn topology_session_reuses_one_thread_and_refreshes_data_and_credentials() -> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "trace-reuse",
                ACCOUNT,
                REGION,
                &[("shared", "root")],
                &[],
                1,
            )
            .await?;
        let mut worker = Worker::default();
        let started = Instant::now();
        let first = worker.path(fixture.url(), root(), root(), SignalToUI::default())?;
        result(&first)??;
        let cold = started.elapsed();
        let id = thread_id(&worker)?;
        let mut repeated = Vec::new();
        for _ in 0..8 {
            let next_started = Instant::now();
            let again = worker.path(fixture.url(), root(), root(), SignalToUI::default())?;
            result(&again)??;
            repeated.push(next_started.elapsed());
            assert_eq!(id, thread_id(&worker)?);
        }
        cmdb_ui::output::stderr(format_args!(
            "one topology thread, first path {cold:?}, repeated paths {repeated:?}\n"
        ));
        let writer = sqlx::PgPool::connect(fixture.url()).await?;
        sqlx::query("UPDATE inventory.metadata SET value='0' WHERE key='schema_version'")
            .execute(&writer)
            .await?;
        let incompatible = worker.path(fixture.url(), root(), root(), SignalToUI::default())?;
        assert!(matches!(result(&incompatible)?, Err(message) if message.contains("unsupported")));
        sqlx::query("UPDATE inventory.metadata SET value='14' WHERE key='schema_version'")
            .execute(&writer)
            .await?;
        sqlx::query("DELETE FROM inventory.resources WHERE id='shared'")
            .execute(&writer)
            .await?;
        let impact = worker.impact(fixture.url(), root(), SignalToUI::default())?;
        assert!(matches!(result(&impact)?, Err(message) if message.contains("no longer exists")));
        assert_eq!(id, thread_id(&worker)?);
        let changed =
            url_with_credentials(fixture.url(), "missing_topology_fixture_role", "invalid")?;
        let refused = worker.impact(&changed, root(), SignalToUI::default())?;
        assert!(matches!(result(&refused)?, Err(message) if message.contains("PostgreSQL")));
        assert_ne!(id, thread_id(&worker)?);
        worker.stop();
        assert!(worker.active.is_none());
        writer.close().await;
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
fn topology_cancels_blocked_reads_and_shuts_down_without_waiting_for_sql() -> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "trace-cancel",
                ACCOUNT,
                REGION,
                &[("shared", "root")],
                &[],
                1,
            )
            .await?;
        let mut worker = Worker::default();
        let writer = sqlx::PgPool::connect(fixture.url()).await?;
        for stop in [false, true] {
            cancel_cycle(&mut worker, &writer, &fixture, stop).await?;
        }
        worker.stop();
        writer.close().await;
        fixture.finish().await
    })
}

#[tokio::test(start_paused = true)]
async fn trace_deadline_includes_time_already_spent_in_queue() -> TestResult {
    let (reply, receiver) = mpsc::sync_channel(1);
    let (cancel, cancelled) = oneshot::channel();
    let expires = Instant::now()
        .checked_add(TRACE_TIMEOUT)
        .ok_or("deadline overflow")?;
    let ticket = Ticket::<()> {
        expires,
        cancelled,
        reply,
        wake: SignalToUI::default(),
    };
    tokio::time::advance(Duration::from_secs(6)).await;
    ticket.run("Path", std::future::pending()).await;
    assert!(Instant::now() >= expires);
    assert!(Instant::now().duration_since(expires) < Duration::from_millis(5));
    assert_eq!(
        receiver.try_recv()?,
        Err("Path search timed out after 8 seconds".to_owned())
    );
    drop(cancel);
    Ok(())
}

#[test]
fn changing_database_or_stopping_interrupts_a_blocked_connect() -> TestResult {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    listener.set_nonblocking(true)?;
    let mut worker = Worker::default();
    let mut blocked = Vec::new();
    for user in ["first", "second"] {
        let target = format!(
            "postgres://{user}@{}/inventory?sslmode=disable",
            listener.local_addr()?
        );
        let started = Instant::now();
        let request = worker.impact(&target, root(), SignalToUI::default())?;
        assert!(started.elapsed() < Duration::from_secs(2));
        let connection = accept_pending(&listener)?;
        blocked.push((request, connection));
    }
    let started = Instant::now();
    worker.stop();
    assert!(started.elapsed() < Duration::from_secs(2));
    for (pending, _socket) in blocked {
        assert!(matches!(
            pending.receiver.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }
    Ok(())
}

#[test]
fn delayed_runtime_shutdown_cannot_block_ui_or_accumulate_workers() -> TestResult {
    let mut worker = Worker::default();
    let mut delayed = Vec::new();
    for _ in 0..2 {
        let (jobs, _queue) = queue::channel(QUEUE_LIMIT);
        let (shutdown, stopped) = oneshot::channel();
        let (ready, waiting) = mpsc::channel();
        let (release, blocked) = mpsc::channel::<()>();
        let thread = thread::spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() else {
                return;
            };
            drop(runtime.spawn_blocking(move || {
                if ready.send(()).is_ok() {
                    let _released = blocked.recv_timeout(Duration::from_secs(5));
                }
            }));
            let _stopped = runtime.block_on(stopped);
            drop(runtime);
        });
        waiting.recv_timeout(Duration::from_secs(2))?;
        delayed.push(release);
        worker.active = Some(Session {
            target: "fixture".into(),
            jobs,
            shutdown,
            thread: Some(thread),
        });
        let started = Instant::now();
        worker.stop();
        assert!(started.elapsed() < Duration::from_secs(2));
    }
    assert!(matches!(
        worker.impact("third", root(), SignalToUI::default()),
        Err(message) if message.contains("still stopping")
    ));
    drop(delayed);
    for thread in worker.retiring.drain(..) {
        thread.join().map_err(|_| "runtime test thread panicked")?;
    }
    Ok(())
}
