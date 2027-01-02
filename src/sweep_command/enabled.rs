mod backend;
mod progress;
mod summary;

use crate::cli::SweepArgs;
use crate::graph_rebuild::drain_projection;
use anyhow::Result;
use inventory_engine::inventory::{PgStore, ProjectionStore};
use inventory_graph::falkor::FalkorDb;
use inventory_sweep::SweepSummary;
use std::io::Write;
use tokio_util::sync::CancellationToken;

pub(super) async fn run(options: SweepArgs) -> Result<std::process::ExitCode> {
    if let Err(error) = options.validate() {
        writeln!(
            &mut std::io::stderr().lock(),
            "invalid sweep arguments: {error}"
        )?;
        return Ok(std::process::ExitCode::from(2));
    }
    if let Some(endpoint) = options.graph_url.as_ref().map(|url| url.as_str())
        && let Err(error) = FalkorDb::connect(endpoint, &options.graph_name)
    {
        writeln!(
            &mut std::io::stderr().lock(),
            "invalid sweep arguments: {error}"
        )?;
        return Ok(std::process::ExitCode::from(2));
    }
    Box::pin(backend::run(&options)).await
}

async fn finish(
    store: &PgStore,
    options: &SweepArgs,
    mut summary: SweepSummary,
    shadow_synchronous_commit: Option<&str>,
    cancel: &CancellationToken,
) -> Result<std::process::ExitCode> {
    if options.rebuild {
        store.request_graph_rebuild().await?;
    }
    let projection_attempted = options.graph_url.is_some();
    let mut graph_failed = false;
    if let Some(endpoint) = options.graph_url.as_ref().map(|url| url.as_str())
        && let Err(error) =
            drain_projection(store, endpoint, &options.graph_name, Some(100_000), cancel).await
    {
        if cancel.is_cancelled() {
            return Err(error);
        }
        writeln!(
            &mut std::io::stderr().lock(),
            "graph projection failed: {error:#}"
        )?;
        graph_failed = true;
    }
    let state = store.projection_state().await?;
    summary.graph_pending = state.pending;
    let writer_synchronous_commit = if std::env::var_os("INVENTORY_BENCH_REPORT_WRITER_SYNC_COMMIT")
        .is_some_and(|value| value == "1")
    {
        match shadow_synchronous_commit {
            Some(value) => Some(value.to_owned()),
            None => Some(store.synchronous_commit_setting().await?),
        }
    } else {
        None
    };
    let code = report(
        options,
        summary,
        projection_attempted,
        &state,
        writer_synchronous_commit.as_deref(),
    )?;
    if graph_failed && code == std::process::ExitCode::SUCCESS {
        return Ok(std::process::ExitCode::from(5));
    }
    Ok(code)
}

fn report(
    options: &SweepArgs,
    summary: SweepSummary,
    attempted: bool,
    state: &inventory_engine::inventory::ProjectionState,
    writer_synchronous_commit: Option<&str>,
) -> Result<std::process::ExitCode> {
    let rebuild_pending = options.rebuild && state.rebuild_required;
    let context = ExitContext {
        drain: options.drain,
        projection_attempted: attempted,
        rebuild_pending,
        state,
    };
    let code = exit_code(&summary.outcomes, summary.work_remaining, &context);
    summary::print_summary(summary, writer_synchronous_commit)?;
    Ok(code)
}

struct ExitContext<'a> {
    drain: bool,
    projection_attempted: bool,
    rebuild_pending: bool,
    state: &'a inventory_engine::inventory::ProjectionState,
}

fn exit_code(
    outcomes: &inventory_sweep::ScopeOutcomes,
    work_remaining: u64,
    context: &ExitContext<'_>,
) -> std::process::ExitCode {
    let ExitContext {
        drain,
        projection_attempted,
        rebuild_pending,
        state,
    } = context;
    if work_remaining > 0 {
        return std::process::ExitCode::from(4);
    }
    if *drain && (state.pending > 0 || state.rebuild_required) {
        return std::process::ExitCode::from(3);
    }
    if !outcomes.is_collection_complete(work_remaining) {
        return std::process::ExitCode::from(2);
    }
    if *rebuild_pending || (*projection_attempted && (state.pending > 0 || state.rebuild_required))
    {
        return std::process::ExitCode::from(5);
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::ExitContext;
    use inventory_engine::inventory::ProjectionState;
    use inventory_sweep::ScopeOutcomes;
    use std::process::ExitCode;

    fn exit_code(
        outcomes: &ScopeOutcomes,
        work_remaining: u64,
        drain: bool,
        projection_attempted: bool,
        rebuild_pending: bool,
        state: &ProjectionState,
    ) -> ExitCode {
        let context = ExitContext {
            drain,
            projection_attempted,
            rebuild_pending,
            state,
        };
        super::exit_code(outcomes, work_remaining, &context)
    }

    #[test]
    fn given_failed_scope_without_partial_when_drained_then_exit_is_incomplete() {
        let outcomes = ScopeOutcomes {
            failed: 1,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 0,
            rebuild_required: false,
        };
        assert_eq!(
            exit_code(&outcomes, 0, true, false, false, &state),
            ExitCode::from(2)
        );
    }

    #[test]
    fn given_partial_scope_with_otherwise_complete_scopes_then_exit_is_incomplete() {
        let outcomes = ScopeOutcomes {
            complete: 7,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 0,
            rebuild_required: false,
        };
        assert_eq!(
            exit_code(&outcomes, 0, false, false, false, &state),
            ExitCode::SUCCESS
        );
        let partial = ScopeOutcomes {
            partial: 1,
            ..outcomes
        };
        assert_eq!(
            exit_code(&partial, 0, false, false, false, &state),
            ExitCode::from(2)
        );
    }

    #[test]
    fn given_complete_scopes_when_drain_and_pending_then_exit_is_graph_pending() {
        let outcomes = ScopeOutcomes {
            complete: 7,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 3,
            rebuild_required: false,
        };
        assert_eq!(
            exit_code(&outcomes, 0, true, true, false, &state),
            ExitCode::from(3)
        );
        assert_eq!(
            exit_code(&outcomes, 0, false, false, false, &state),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn given_complete_scopes_when_graph_attempted_and_pending_then_exit_is_pending() {
        let outcomes = ScopeOutcomes {
            complete: 7,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 3,
            rebuild_required: false,
        };
        assert_eq!(
            exit_code(&outcomes, 0, false, true, false, &state),
            ExitCode::from(5)
        );
    }

    #[test]
    fn given_complete_scopes_when_drain_and_rebuild_required_then_exit_is_graph_pending() {
        let outcomes = ScopeOutcomes {
            complete: 7,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 0,
            rebuild_required: true,
        };
        assert_eq!(
            exit_code(&outcomes, 0, true, true, true, &state),
            ExitCode::from(3)
        );

        assert_eq!(
            exit_code(&outcomes, 0, false, false, true, &state),
            ExitCode::from(5)
        );
    }

    #[test]
    fn given_rebuild_requested_when_rebuild_pending_without_graph_then_exit_is_pending() {
        let outcomes = ScopeOutcomes {
            complete: 7,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 0,
            rebuild_required: true,
        };
        assert_eq!(
            exit_code(&outcomes, 0, false, false, true, &state),
            ExitCode::from(5)
        );
    }

    #[test]
    fn given_complete_scopes_when_graph_attempted_and_rebuild_then_exit_is_pending() {
        let outcomes = ScopeOutcomes {
            complete: 7,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 0,
            rebuild_required: true,
        };
        assert_eq!(
            exit_code(&outcomes, 0, false, true, true, &state),
            ExitCode::from(5)
        );
    }

    #[test]
    fn given_complete_scopes_when_drain_and_drained_then_exit_is_success() {
        let outcomes = ScopeOutcomes {
            complete: 7,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 0,
            rebuild_required: false,
        };
        assert_eq!(
            exit_code(&outcomes, 0, true, false, false, &state),
            ExitCode::SUCCESS
        );
    }

    #[test]
    fn given_slice_ended_with_work_remaining_when_exit_code_chosen_then_four_outranks_every_other_status()
     {
        let failed = ScopeOutcomes {
            complete: 3,
            failed: 2,
            ..ScopeOutcomes::default()
        };
        let pending = ProjectionState {
            pending: 9,
            rebuild_required: true,
        };
        assert_eq!(
            exit_code(&failed, 5, true, true, true, &pending),
            ExitCode::from(4)
        );
        assert_eq!(
            exit_code(&failed, 0, true, true, true, &pending),
            ExitCode::from(3)
        );
    }

    #[test]
    fn incomplete_collection_outranks_an_attempted_undrained_projection() {
        let outcomes = ScopeOutcomes {
            unsupported: 1,
            unobserved: 1,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 3,
            rebuild_required: false,
        };
        assert_eq!(
            exit_code(&outcomes, 0, false, true, false, &state),
            ExitCode::from(2)
        );
    }

    #[test]
    fn overflowing_scope_counts_never_produce_a_success_exit() {
        let outcomes = ScopeOutcomes {
            partial: u64::MAX,
            inaccessible: 1,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 0,
            rebuild_required: false,
        };
        assert_eq!(
            exit_code(&outcomes, 0, false, false, false, &state),
            ExitCode::from(2)
        );
    }

    #[test]
    fn given_complete_scopes_when_graph_complete_then_exit_is_success() {
        let outcomes = ScopeOutcomes {
            complete: 7,
            ..ScopeOutcomes::default()
        };
        let state = ProjectionState {
            pending: 0,
            rebuild_required: false,
        };
        assert_eq!(
            exit_code(&outcomes, 0, false, true, false, &state),
            ExitCode::SUCCESS
        );
    }
}
