use crate::BenchDatabase;
use cmdb_view::Database;
use inventory_read::model::{PageRequest, ResourceFilter};
use std::error::Error;
use std::time::Instant;

pub(crate) async fn measure(target: BenchDatabase) -> Result<(), Box<dyn Error>> {
    let database = Database::open(target.dsn()).await?;
    let started = Instant::now();
    let counts = database.counts().await?;
    let counts_time = started.elapsed();
    let next_started = Instant::now();
    let request = PageRequest {
        limit: 500,
        after: None,
    };
    let page = database
        .page_rows(&ResourceFilter::default(), request)
        .await?;
    let page_time = next_started.elapsed();
    println!(
        "accounts={} regions={} services={} resources={} counts_us={} page_rows={} page_us={}",
        counts.accounts,
        counts.regions,
        counts.services,
        counts.resources,
        counts_time.as_micros(),
        page.rows.len(),
        page_time.as_micros()
    );
    Ok(())
}
