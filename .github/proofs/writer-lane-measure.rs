use super::*;
use futures_util::{StreamExt, TryStreamExt, stream};
use std::{fmt::Write as _, time::Instant};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires disposable PostgreSQL"]
async fn measure_same_account_writer_lanes() -> TestResult {
    let lanes = std::env::var("WRITER_LANES")?.parse()?;
    let batch = std::env::var("WRITER_BATCH_PAGES")?.parse()?;
    let flush_us = std::env::var("WRITER_FLUSH_US")?.parse()?;
    const PAGES: u16 = 64;
    run_config(PgWriteConfig::new(8)?, async |fixture| {
        let pages = fixture.pages(ACCOUNT, PAGES).await?;
        let writer = Writer::start(
            Arc::clone(&fixture.store),
            WriterOptions {
                lanes,
                max_batch_pages: batch,
                flush_interval_us: flush_us,
                ..WriterOptions::default()
            },
        )?;
        let handle = writer.handle();
        let start = Instant::now();
        let latencies: Vec<u128> = stream::iter(pages)
            .map(|page| {
                let writer = &handle;
                async move {
                    let start = Instant::now();
                    let result = writer.enqueue(page).await?.wait().await?.0;
                    if result.stats.resources_inserted != 1 || result.repeated_token {
                        return Err(StoreError::Invalid("writer acknowledgement changed"));
                    }
                    Ok(start.elapsed().as_micros())
                }
            })
            .buffer_unordered(usize::from(PAGES))
            .try_collect()
            .await?;
        let wall = start.elapsed().as_micros();
        drop(handle);
        let stats = writer.drain(GRACE).await?;
        let expected = i64::from(PAGES);
        assert_eq!(fixture.counts().await?, (expected, expected, expected, expected));
        assert_eq!(stats.committed_pages, u64::from(PAGES));
        assert_eq!(stats.ambiguous_pages, 0);
        let observations: Vec<(String, String, Vec<u8>)> = sqlx::query_as(
            "SELECT region,id,content_hash FROM inventory.resources ORDER BY region COLLATE \"C\",id COLLATE \"C\"",
        )
        .fetch_all(&fixture.pool)
        .await?;
        let mut digest = sha2::Sha256::new();
        for (region, id, hash) in observations {
            digest.update(region);
            digest.update([0]);
            digest.update(id);
            digest.update([0]);
            digest.update(hash);
        }
        let mut encoded_digest = String::with_capacity(64);
        for byte in digest.finalize().iter() {
            write!(&mut encoded_digest, "{byte:02x}")?;
        }
        let summary = serde_json::json!({
            "lanes": lanes,
            "batch": batch,
            "flush_us": flush_us,
            "pages": PAGES,
            "wall_us": wall,
            "page_us": latencies,
            "attempts": stats.commit_attempts,
            "batches": stats.successful_batches,
            "sha256": encoded_digest,
        });
        println!("WRITER-LANES {summary}");
        Ok(())
    })
    .await
}
