use super::super::process::{crash_cli, run_cli_lease_blocked};
use super::super::{barrier_proxy::BarrierProxy, state};
use super::*;

#[derive(Clone, Copy)]
enum Stop {
    Cancel,
    Crash,
}

pub(super) async fn run(
    environment: &Environment,
    oracle: &TypedSeedOracle,
    expected: &InventorySnapshot,
) -> Result<()> {
    let crashed = isolated_graph(environment, "crash");
    crash_preserves_checkpoint(&crashed).await?;
    let cancelled = isolated_graph(environment, "cancel");
    cancelled_resume_matches_full(&cancelled, oracle, expected).await
}

fn isolated_graph(environment: &Environment, scenario: &str) -> Environment {
    let mut isolated = environment.clone();
    let suffix = uuid::Uuid::new_v4();
    isolated.graph_name = format!("{}-{scenario}-{suffix}", environment.graph_name);
    isolated
}

async fn cancelled_resume_matches_full(
    environment: &Environment,
    oracle: &TypedSeedOracle,
    expected: &InventorySnapshot,
) -> Result<()> {
    let database = create_database().await?;
    let mut proxy = BarrierProxy::start(
        &environment.endpoint,
        &environment.ca_bundle,
        std::time::Duration::ZERO,
    )
    .await?;
    let checkpoint = interrupt(&mut proxy, environment, &database, Stop::Cancel).await?;
    let resumed = run_cli(environment, &sweep_args(environment, &database, 100, true)?).await?;
    verify_resumed(&resumed, expected)?;
    ensure!(
        &database_snapshot(&database, oracle).await? == expected,
        "resumed checkpoint differs from uninterrupted canonical inventory"
    );
    assert_graph(
        &database,
        &environment.graph_url,
        &environment.graph_name,
        oracle,
    )
    .await?;
    state::assert_sweep_finished(&database, &checkpoint.sweep_id).await?;
    database.finish().await?;
    Ok(())
}

async fn crash_preserves_checkpoint(environment: &Environment) -> Result<()> {
    let database = create_database().await?;
    let mut proxy = BarrierProxy::start(
        &environment.endpoint,
        &environment.ca_bundle,
        std::time::Duration::ZERO,
    )
    .await?;
    let live = interrupt(&mut proxy, environment, &database, Stop::Crash).await?;
    // Other scopes can commit between observing the blocked page and SIGKILL.
    // Isolate the effects of the rejected takeover using the post-crash state.
    let checkpoint = state::active_checkpoint(&database).await?;
    ensure!(
        checkpoint.sweep_id == live.sweep_id
            && checkpoint.resources_observed >= live.resources_observed
            && checkpoint.work_pending > 0,
        "crash lost committed progress or the pending sweep"
    );
    let before = state::checkpoint_snapshot(&database).await?;
    run_cli_lease_blocked(environment, &sweep_args(environment, &database, 100, true)?).await?;
    ensure!(
        state::active_checkpoint(&database).await? == checkpoint,
        "rejected crash takeover changed the committed checkpoint"
    );
    ensure!(
        state::checkpoint_snapshot(&database).await? == before,
        "rejected crash takeover changed resources, edges, or missing counters"
    );
    database.finish().await?;
    Ok(())
}

async fn interrupt(
    proxy: &mut BarrierProxy,
    environment: &Environment,
    database: &Database,
    stop: Stop,
) -> Result<state::ActiveCheckpoint> {
    let stopped = stop_at_checkpoint(proxy, environment, database, stop).await;
    let shutdown = proxy.shutdown().await;
    let checkpoint = stopped?;
    shutdown?;
    Ok(checkpoint)
}

fn verify_resumed(summary: &str, expected: &InventorySnapshot) -> Result<()> {
    ensure!(
        summary_value(summary, "graph_pending")? == 0,
        "resumed CLI did not project through configured Falkor endpoint"
    );
    assert_no_failures(summary)?;
    ensure!(
        summary_value(summary, "rows")? == u64::try_from(expected.resources.len())?,
        "resumed summary rows differ from uninterrupted SQL counts"
    );
    Ok(())
}

async fn stop_at_checkpoint(
    proxy: &mut BarrierProxy,
    environment: &Environment,
    database: &Database,
    stop: Stop,
) -> Result<state::ActiveCheckpoint> {
    let endpoint_url = proxy.endpoint();
    let endpoint = EndpointOverride {
        url: &endpoint_url,
        ca_bundle: proxy.ca_bundle(),
    };
    let arguments = sweep_args_for(environment, database, 100, false, Some(endpoint))?;
    let process = spawn_cli(environment, &arguments).await?;
    let active = observe_checkpoint(proxy, database).await;
    match stop {
        Stop::Cancel => cancel_cli(process).await?,
        Stop::Crash => crash_cli(process).await?,
    }
    active
}

async fn observe_checkpoint(
    proxy: &mut BarrierProxy,
    database: &Database,
) -> Result<state::ActiveCheckpoint> {
    let observed = proxy.wait_for_continuation().await?;
    use sqlx::Connection;
    let mut connection = sqlx::PgConnection::connect(database.url()).await?;
    wait_for_page_commit(&mut connection, &observed).await?;
    connection.close().await?;
    let active = state::active_checkpoint(database).await?;
    ensure!(
        active.resources_observed > 0 && active.work_pending > 0,
        "first native page was not committed before interruption"
    );
    super::sql_reader::verify_committed_checkpoint(database).await?;
    Ok(active)
}
