use inventory_cost_runners::{CostRunner, RunOptions, fixture, report};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runner = CostRunner::new()?;
    let dataset = fixture::instances_fixture()?;
    let report = runner.run_all(&dataset, RunOptions::default()).await?;
    println!("{}", report::render(&report));
    Ok(())
}
