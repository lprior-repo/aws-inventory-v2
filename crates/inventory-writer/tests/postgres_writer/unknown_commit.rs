use super::{Fixture, TestResult, page, run};
use crate::support::work;
use inventory_engine::inventory::InventoryStore;
use std::time::Duration;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL; isolated PostgreSQL database"]
async fn unknown_commit_is_verified_before_retry() -> TestResult {
    run(async |fixture| {
        let writer = fixture.writer(1)?;
        let handle = writer.handle();
        let works = [work("123456789012", 0)?, work("123456789012", 1)?];
        InventoryStore::seed_works(&handle, &works).await?;
        let sweep = works.first().ok_or("work absent")?.sweep();
        let leases = InventoryStore::claim_batch(&handle, sweep, 100, 60_000, 2).await?;
        let page_lease = leases.first().ok_or("lease absent")?.clone();
        let page = page(page_lease, 0)?;
        let mut holder = fixture.pool.acquire().await?;
        sqlx::query("SELECT pg_advisory_xact_lock(14,2)").execute(&mut *holder).await?;
        let ack = InventoryStore::commit_page(&handle, page.page);
        tokio::time::sleep(Duration::from_secs(1)).await;
        sqlx::query("SELECT 1").execute(&mut *holder).await?;
        drop(holder);
        let ack = tokio::time::timeout(Duration::from_secs(5), ack).await;
        check!(ack.is_ok());
        let stats = writer.drain(Duration::from_secs(5)).await?;
        check_eq!(stats.committed_pages, 1);
        check_eq!(stats.ambiguous_pages, 0);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources").fetch_one(&fixture.pool).await?;
        check_eq!(count, 1);
        Ok(())
    }).await
}
