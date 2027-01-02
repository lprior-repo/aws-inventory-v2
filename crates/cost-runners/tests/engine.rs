use inventory_cost_runners::{CostRunner, RunOptions, fixture, model};

#[tokio::test]
async fn runner_executes_all_questions_against_fixture_dataset()
-> Result<(), Box<dyn std::error::Error>> {
    let runner = CostRunner::new()?;
    let dataset = fixture::full_fixture()?;
    let report = runner.run_all(&dataset, RunOptions::default()).await?;

    let summary = report.summary();
    if summary.total != 20 * 5 {
        return Err("expected every subject and question to run".into());
    }
    if summary.complete == 0 || summary.rows == 0 {
        return Err("expected successful runs with rows".into());
    }
    let first = report.results.first().ok_or("no results")?;
    if first.subject.pack_number() != 1 || !first.status.is_success() || first.row_count() != 4 {
        return Err("expected first subject to complete with four rows".into());
    }
    Ok(())
}

#[test]
fn result_model_converts_outcome_status() {
    assert!(model::RunStatus::Complete.is_success());
    assert!(!model::RunStatus::CoverageIncomplete.is_success());
    assert_eq!(model::RunStatus::Complete.label(), "complete");
}
