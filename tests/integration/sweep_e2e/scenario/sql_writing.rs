use super::super::barrier_proxy::BarrierProxy;
use super::super::process::RunningCli;
use super::*;
use inventory_engine::sql::{Bounds, ReaderUrl, SqlValue, run as run_sql};
use sqlx::{Connection, PgConnection};
use std::time::Duration;

const WRITER_PAUSE_KEY: i64 = 73_148_592;
const COMPLETION_PAUSE_KEY: i64 = 73_148_593;
const READER_BOUND: Duration = Duration::from_secs(2);

pub(super) async fn run(
    environment: &Environment,
    oracle: &TypedSeedOracle,
    expected: &InventorySnapshot,
) -> Result<()> {
    let database = create_database().await?;
    let mut owner = PgConnection::connect(database.url()).await?;
    let role = format!("sql_reader_{}", uuid::Uuid::new_v4().simple());
    let created = sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE ROLE \"{role}\" LOGIN PASSWORD 'inventory-sql-test' NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS"
    ))).execute(&mut owner).await;
    let result = match created {
        Ok(_) => {
            writing(
                environment,
                &database,
                &mut owner,
                database.url(),
                &role,
                oracle,
            )
            .await
        }
        Err(error) => Err(error.into()),
    };
    let cleaned = cleanup(&mut owner, &role).await;
    let closed = owner.close().await.map_err(Into::into);
    result.and(cleaned).and(closed)?;
    ensure!(
        &database_snapshot(&database, oracle).await? == expected,
        "sweep with concurrent readers differs from uninterrupted inventory"
    );
    database.finish().await?;
    Ok(())
}

pub(super) async fn verify_durable_completion(
    environment: &Environment,
    _oracle: &TypedSeedOracle,
) -> Result<()> {
    verify_durable_completion_case(environment, false).await?;
    verify_durable_completion_case(environment, true).await
}

async fn verify_durable_completion_case(
    environment: &Environment,
    direct_single_page: bool,
) -> Result<()> {
    let database = create_database().await?;
    let result = async {
        let mut owner = PgConnection::connect(database.url()).await?;
        let result = gated_completion(environment, &database, &mut owner, direct_single_page).await;
        let removed = remove_completion_pause(&mut owner).await;
        let closed = owner.close().await.map_err(Into::into);
        result.and(removed).and(closed)
    }
    .await;
    let finished = database.finish().await.map_err(Into::into);
    result.and(finished)?;
    Ok(())
}

async fn gated_completion(
    environment: &Environment,
    database: &Database,
    owner: &mut PgConnection,
    direct_single_page: bool,
) -> Result<()> {
    let mut proxy = BarrierProxy::start(
        &environment.endpoint,
        &environment.ca_bundle,
        Duration::ZERO,
    )
    .await?;
    let mut isolated = environment.clone();
    isolated.graph_name = format!("{}-commit-{}", environment.graph_name, uuid::Uuid::new_v4());
    let endpoint_url = proxy.endpoint();
    let endpoint = EndpointOverride {
        url: &endpoint_url,
        ca_bundle: proxy.ca_bundle(),
    };
    let mut arguments = sweep_args_for(&isolated, database, 100, false, Some(endpoint))?;
    if direct_single_page {
        arguments.extend([
            "--direct-page-commits".to_owned(),
            "--max-in-flight-pages".to_owned(),
            "1".to_owned(),
        ]);
    }
    let mut process = spawn_cli(&isolated, &arguments).await?;
    let checkpoint = proxy.wait_for_continuation().await;
    let committed = match checkpoint {
        Ok(checkpoint) => super::wait_for_page_commit(owner, &checkpoint).await,
        Err(error) => Err(error),
    };
    let gate = match committed {
        Ok(()) => install_completion_pause(owner).await,
        Err(error) => Err(error),
    };
    let released = proxy.release();
    let sweep = match gate {
        Ok(()) => wait_for_completion_block(owner, direct_single_page).await,
        Err(error) => Err(error),
    };
    finish_completion_gate(process, proxy, owner, database, released, sweep).await
}

async fn finish_completion_gate(
    mut process: RunningCli,
    mut proxy: BarrierProxy,
    owner: &mut PgConnection,
    database: &Database,
    released: Result<()>,
    sweep: Result<String>,
) -> Result<()> {
    let diagnostics = if sweep.is_err() {
        Some(completion_gate_diagnostic(&mut process, owner).await)
    } else {
        None
    };
    let running = process.is_running();
    let output_empty = process.stdout_is_empty();
    let unlocked: Result<bool> = sqlx::query_scalar::<_, bool>("SELECT pg_advisory_unlock($1)")
        .bind(COMPLETION_PAUSE_KEY)
        .fetch_one(&mut *owner)
        .await
        .map_err(anyhow::Error::from);
    let summary = finish_cli(process).await;
    let stopped = proxy.shutdown().await;
    let result = async {
        released?;
        let sweep = match sweep {
            Ok(sweep) => sweep,
            Err(error) => {
                let diagnostic = diagnostics
                    .map(|result| {
                        result.unwrap_or_else(|failure| {
                            format!("diagnostic collection failed: {failure:#}")
                        })
                    })
                    .unwrap_or_else(|| "diagnostic unavailable".to_owned());
                return Err(error.context(format!(
                    "final durable acknowledgement diagnostics: {diagnostic}"
                )));
            }
        };
        ensure!(running?, "CLI exited before final durable acknowledgement");
        ensure!(
            output_empty?,
            "CLI emitted summary before final durable acknowledgement"
        );
        ensure!(unlocked?, "completion gate lock was not held by this test");
        let summary = summary?;
        assert_no_failures(&summary)?;
        assert_completion_summary(&summary)?;
        completion_was_durable(database.url(), &sweep).await?;
        Ok::<(), anyhow::Error>(())
    }
    .await;
    result.and(stopped)
}

async fn completion_gate_diagnostic(
    process: &mut RunningCli,
    owner: &mut PgConnection,
) -> Result<String> {
    let child = process.diagnostic()?;
    let sweeps: String = sqlx::query_scalar(
        "SELECT coalesce(string_agg(format(\
            'sweep=%s completed=%s generated=%s unfinished_all=%s outcomes=%s complete=%s',\
            sweep_id,completed,generated,unfinished_all,outcomes,complete),E'\\n'),'<no generated scopes>') \
         FROM (SELECT s.sweep_id,s.completed, \
            count(q.scope_key) FILTER (WHERE q.generation>0) AS generated, \
            count(q.scope_key) FILTER (WHERE q.state<>2) AS unfinished_all, \
            count(o.scope_key) FILTER (WHERE q.generation>0) AS outcomes, \
            count(o.scope_key) FILTER (WHERE q.generation>0 AND o.outcome='complete') AS complete \
          FROM inventory.sweeps s LEFT JOIN inventory.work_queue q \
            ON q.sweep_id=s.sweep_id \
          LEFT JOIN inventory.scope_outcomes o \
            ON (o.sweep_id,o.scope_key)=(q.sweep_id,q.scope_key) \
          GROUP BY s.sweep_id,s.completed ORDER BY s.sweep_id LIMIT 20) state",
    )
    .fetch_one(&mut *owner)
    .await?;
    let activity: String = sqlx::query_scalar(
        "SELECT coalesce(string_agg(format(\
            'pid=%s app=%s state=%s wait=%s/%s blocked_by=%s waiting_locks=%s query=%s', \
            pid,application_name,state,wait_event_type,wait_event,blockers,waiting_locks,left(query,256)),E'\\n'), \
            '<no waiting sessions>') FROM ( \
          SELECT a.pid,a.application_name,a.state,a.wait_event_type,a.wait_event, \
            pg_blocking_pids(a.pid)::text AS blockers, \
            (SELECT string_agg(format('%s:%s/%s/%s',l.locktype,l.classid,l.objid,l.objsubid),',') \
             FROM pg_locks l WHERE l.pid=a.pid AND NOT l.granted) AS waiting_locks,a.query \
          FROM pg_stat_activity a \
          WHERE a.datname=current_database() AND \
            (a.wait_event IS NOT NULL OR a.application_name LIKE 'inventory-e2e-final-ack:%') \
          ORDER BY a.pid LIMIT 20) sessions",
    )
    .fetch_one(&mut *owner)
    .await?;
    Ok(format!(
        "{child}\nPostgreSQL sweeps:\n{sweeps}\nPostgreSQL activity and locks:\n{activity}"
    ))
}

async fn wait_for_completion_block(
    owner: &mut PgConnection,
    direct_single_page: bool,
) -> Result<String> {
    let sweep = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let blocked: Option<String> = sqlx::query_scalar(
                "SELECT s.sweep_id FROM inventory.sweeps s \
                 WHERE s.completed=0 AND EXISTS (SELECT 1 FROM inventory.work_queue q \
                   WHERE q.sweep_id=s.sweep_id AND q.generation>0) \
                 AND EXISTS(SELECT 1 FROM pg_stat_activity a \
                   WHERE a.datname=current_database() AND a.application_name= \
                     'inventory-e2e-final-ack:'||s.sweep_id AND a.state='active' \
                     AND a.wait_event='advisory' AND EXISTS(SELECT 1 FROM pg_locks l \
                       WHERE l.pid=a.pid AND l.locktype='advisory' AND NOT l.granted \
                         AND l.objid::bigint=$1)) LIMIT 1",
            )
            .bind(COMPLETION_PAUSE_KEY)
            .fetch_optional(&mut *owner)
            .await?;
            if let Some(sweep) = blocked {
                return Ok::<String, anyhow::Error>(sweep);
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .context("final durable sweep acknowledgement did not reach its commit gate")??;
    let (queued, unfinished, terminal, complete): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE q.generation>0), \
         count(*) FILTER (WHERE q.state<>2), \
         count(*) FILTER (WHERE q.generation>0 AND q.state=2), \
         count(*) FILTER (WHERE q.generation>0 AND q.state=2 AND o.outcome='complete') \
         FROM inventory.work_queue q LEFT JOIN inventory.scope_outcomes o \
         USING (sweep_id,scope_key) WHERE q.sweep_id=$1",
    )
    .bind(&sweep)
    .fetch_one(&mut *owner)
    .await?;
    ensure!(
        queued == 2 && unfinished > 0 && terminal == complete,
        "blocked completion must be waiting for the terminal transaction while every visible terminal scope has a complete outcome"
    );
    if direct_single_page {
        ensure!(
            unfinished == 1 && terminal == 1,
            "single-page direct commit must expose prior durable terminal work and exactly one remaining scope"
        );
    }
    Ok(sweep)
}

async fn install_completion_pause(owner: &mut PgConnection) -> Result<()> {
    sqlx::query(
         "CREATE FUNCTION inventory.durable_completion_pause() RETURNS trigger LANGUAGE plpgsql AS $$ \
         DECLARE siblings integer; complete_siblings integer; BEGIN \
           IF OLD.state<>2 AND NEW.state=2 AND NEW.generation>0 THEN \
             SELECT count(*),count(*) FILTER (WHERE q.state=2 AND o.outcome='complete') \
             INTO siblings,complete_siblings FROM inventory.work_queue q \
             LEFT JOIN inventory.scope_outcomes o USING (sweep_id,scope_key) \
             WHERE q.sweep_id=NEW.sweep_id AND q.generation>0 AND q.scope_key<>NEW.scope_key; \
             IF siblings>0 AND complete_siblings=siblings THEN \
               PERFORM set_config('application_name','inventory-e2e-final-ack:'||NEW.sweep_id,true); \
               PERFORM set_config('lock_timeout','15s',true); \
               PERFORM pg_advisory_xact_lock(73148593::bigint); \
             END IF; \
           END IF; RETURN NEW; END; $$",
    )
    .execute(&mut *owner)
    .await?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(COMPLETION_PAUSE_KEY)
        .execute(&mut *owner)
        .await?;
    sqlx::query(
        "CREATE CONSTRAINT TRIGGER durable_completion_pause AFTER UPDATE ON inventory.work_queue \
         DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION inventory.durable_completion_pause()",
    )
    .execute(&mut *owner)
    .await?;
    Ok(())
}

async fn remove_completion_pause(owner: &mut PgConnection) -> Result<()> {
    sqlx::query("DROP TRIGGER IF EXISTS durable_completion_pause ON inventory.work_queue")
        .execute(&mut *owner)
        .await?;
    sqlx::query("DROP FUNCTION IF EXISTS inventory.durable_completion_pause()")
        .execute(&mut *owner)
        .await?;
    Ok(())
}

fn assert_completion_summary(summary: &str) -> Result<()> {
    ensure!(
        summary_value(summary, "graph_pending")? == 0
            && summary_value(summary, "work_remaining")? == 0,
        "CLI summary was emitted before durable work and projection finished"
    );
    Ok(())
}

async fn completion_was_durable(url: &str, sweep: &str) -> Result<()> {
    use sqlx::postgres::PgPoolOptions;
    let pool = PgPoolOptions::new().max_connections(1).connect(url).await?;
    let completed: bool =
        sqlx::query_scalar("SELECT completed=1 FROM inventory.sweeps WHERE sweep_id=$1")
            .bind(sweep)
            .fetch_one(&pool)
            .await?;
    let (queued, unfinished_all, terminal, outcomes, complete): (i64, i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT count(*) FILTER (WHERE q.generation>0), \
         count(*) FILTER (WHERE q.state<>2), \
         count(*) FILTER (WHERE q.generation>0 AND q.state=2), \
         count(o.scope_key) FILTER (WHERE q.generation>0), \
         count(o.scope_key) FILTER (WHERE q.generation>0 AND o.outcome='complete') \
         FROM inventory.work_queue q LEFT JOIN inventory.scope_outcomes o \
         USING (sweep_id,scope_key) WHERE q.sweep_id=$1",
        )
        .bind(sweep)
        .fetch_one(&pool)
        .await?;
    pool.close().await;
    ensure!(
        completed
            && queued > 0
            && unfinished_all == 0
            && terminal == queued
            && outcomes == queued
            && complete == queued,
        "CLI success did not follow durable outcomes for every terminal queue scope"
    );
    Ok(())
}

async fn writing(
    environment: &Environment,
    database: &Database,
    owner: &mut PgConnection,
    owner_url: &str,
    role: &str,
    oracle: &TypedSeedOracle,
) -> Result<()> {
    let mut isolated = environment.clone();
    isolated.graph_name = format!("{}-sql-{}", environment.graph_name, uuid::Uuid::new_v4());
    let mut proxy = BarrierProxy::start(
        &environment.endpoint,
        &environment.ca_bundle,
        Duration::from_millis(100),
    )
    .await?;
    let endpoint_url = proxy.endpoint();
    let endpoint = EndpointOverride {
        url: &endpoint_url,
        ca_bundle: proxy.ca_bundle(),
    };
    let arguments = sweep_args_for(&isolated, database, 100, false, Some(endpoint))?;
    let sweep = tokio::spawn(async move { run_cli(&isolated, &arguments).await });
    let result = observe_reads(&mut proxy, owner, owner_url, role).await;
    let unlocked = sqlx::query("SELECT pg_advisory_unlock_all()")
        .execute(&mut *owner)
        .await
        .map(|_| ())
        .map_err(Into::into);
    let released = proxy.release();
    let completed = sweep
        .await
        .context("joining concurrent sweep task")
        .and_then(|result| result)
        .and_then(|summary| assert_no_failures(&summary));
    let stopped = proxy.shutdown().await;
    result
        .and(unlocked)
        .and(released)
        .and(completed)
        .and(stopped)?;
    sql_reader::verify_vpc_ids(owner_url, role, oracle).await
}

async fn observe_reads(
    proxy: &mut BarrierProxy,
    owner: &mut PgConnection,
    owner_url: &str,
    role: &str,
) -> Result<()> {
    let checkpoint = proxy.wait_for_continuation().await?;
    wait_for_page_commit(owner, &checkpoint).await?;
    let reader = prepare_reader(owner, owner_url, role).await?;
    install_writer_pause(owner).await?;
    // CREATE TRIGGER waits for earlier writers. Only now is the committed
    // prefix stable, with every subsequent insert gated by our session lock.
    let expected: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources")
        .fetch_one(&mut *owner)
        .await?;
    ensure!(
        expected > 0,
        "committed inventory disappeared before the pause"
    );
    proxy.release()?;
    let writer = observe_writer(owner).await?;
    for _ in 0..3 {
        let output = tokio::time::timeout(
            READER_BOUND,
            run_sql(
                &reader,
                "SELECT count(*) AS n FROM resources",
                Bounds {
                    millis: 1_000,
                    ..Bounds::default()
                },
            ),
        )
        .await
        .context("reader blocked behind the sweep's open page transaction")??;
        ensure!(
            output.rows == vec![vec![SqlValue::Int(expected)]],
            "reader must see exactly the {expected} committed rows, got {:?}",
            output.rows
        );
        ensure!(
            writer_blocked(owner, writer).await?,
            "real sweep writer must remain inside its uncommitted page during every read"
        );
    }
    Ok(())
}

async fn prepare_reader(owner: &mut PgConnection, url: &str, role: &str) -> Result<ReaderUrl> {
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "GRANT USAGE ON SCHEMA inventory TO \"{role}\""
    )))
    .execute(&mut *owner)
    .await?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "GRANT SELECT ON ALL TABLES IN SCHEMA inventory TO \"{role}\""
    )))
    .execute(&mut *owner)
    .await?;
    Ok(ReaderUrl::establish(&sql_reader::reader_url(url, role)?).await?)
}

async fn install_writer_pause(owner: &mut PgConnection) -> Result<()> {
    sqlx::query(
        "CREATE FUNCTION inventory.sql_reader_pause() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM set_config('lock_timeout', '15s', true); PERFORM pg_advisory_xact_lock(73148592::bigint); RETURN NEW; END; $$"
    ).execute(&mut *owner).await?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(WRITER_PAUSE_KEY)
        .execute(&mut *owner)
        .await?;
    sqlx::query(
        "CREATE TRIGGER sql_reader_pause AFTER INSERT ON inventory.resources FOR EACH ROW EXECUTE FUNCTION inventory.sql_reader_pause()"
    ).execute(&mut *owner).await?;
    Ok(())
}

async fn observe_writer(owner: &mut PgConnection) -> Result<i32> {
    for _ in 0..500 {
        let pid: Option<i32> = sqlx::query_scalar(
            "SELECT a.pid FROM pg_stat_activity a JOIN pg_locks l ON l.pid=a.pid WHERE a.datname=current_database() AND a.state='active' AND a.xact_start IS NOT NULL AND a.wait_event='advisory' AND l.locktype='advisory' AND NOT l.granted AND l.objid::bigint=$1 LIMIT 1"
        ).bind(WRITER_PAUSE_KEY).fetch_optional(&mut *owner).await?;
        if let Some(pid) = pid {
            return Ok(pid);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    anyhow::bail!("sweep did not enter its open page transaction at the writer pause")
}

async fn writer_blocked(owner: &mut PgConnection, pid: i32) -> Result<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM pg_stat_activity a JOIN pg_locks l ON l.pid=a.pid WHERE a.pid=$1 AND a.xact_start IS NOT NULL AND a.state='active' AND a.wait_event='advisory' AND l.locktype='advisory' AND NOT l.granted AND l.objid::bigint=$2)"
    ).bind(pid).bind(WRITER_PAUSE_KEY).fetch_one(&mut *owner).await?)
}

async fn cleanup(owner: &mut PgConnection, role: &str) -> Result<()> {
    let trigger = sqlx::query("DROP TRIGGER IF EXISTS sql_reader_pause ON inventory.resources")
        .execute(&mut *owner)
        .await
        .map(|_| ())
        .map_err(Into::into);
    let function = sqlx::query("DROP FUNCTION IF EXISTS inventory.sql_reader_pause()")
        .execute(&mut *owner)
        .await
        .map(|_| ())
        .map_err(Into::into);
    let owned = sqlx::query(sqlx::AssertSqlSafe(format!("DROP OWNED BY \"{role}\"")))
        .execute(&mut *owner)
        .await
        .map(|_| ())
        .map_err(Into::into);
    let dropped = sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP ROLE IF EXISTS \"{role}\""
    )))
    .execute(&mut *owner)
    .await
    .map(|_| ())
    .map_err(Into::into);
    trigger.and(function).and(owned).and(dropped)
}
