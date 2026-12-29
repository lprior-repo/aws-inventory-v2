#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#![forbid(unsafe_code)]

#[allow(dead_code)]
#[path = "postgres_support/mod.rs"]
mod support;

use inventory_read::{PageBudget, QuerySpec, Reader, ReaderOptions};
use serde_json::json;
use std::time::Instant;
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[tokio::test]
#[ignore = "explicit bounded header-table probe; requires INVENTORY_POSTGRES_URL and a quiet runner"]
async fn million_header_keyset_probe() -> TestResult {
    let count = std::env::var("INVENTORY_READ_PROBE_ROWS")
        .ok()
        .map(|value| value.parse::<u32>())
        .transpose()?
        .unwrap_or(1_000_000);
    if !(10_000..=2_000_000).contains(&count) {
        return Err("probe row bound is 10000..=2000000".into());
    }
    let fixture = support::Fixture::new().await?;
    sqlx::query("DELETE FROM inventory.resources")
        .execute(&fixture.pool)
        .await?;
    let populate = Instant::now();
    sqlx::query("INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) SELECT lpad(((g-1)/$2+1)::text,12,'0'),'global','AWS::Example::Kind0','resource-'||lpad(((g-1)%$2+1)::text,8,'0'),'Fixture '||g::text,decode(repeat('01',32),'hex'),1,1 FROM generate_series(1,$1::bigint) g")
        .bind(i64::from(count)).bind(i64::from(count.div_ceil(10_000))).execute(&fixture.pool).await?;
    sqlx::query("ANALYZE inventory.resources")
        .execute(&fixture.pool)
        .await?;
    let populate_ms = populate.elapsed().as_secs_f64() * 1000.0;
    let table_bytes: i64 =
        sqlx::query_scalar("SELECT pg_total_relation_size('inventory.resources')::bigint")
            .fetch_one(&fixture.pool)
            .await?;
    let reader = Reader::open(fixture.url(), ReaderOptions::default()).await?;
    let query = reader.prepare(QuerySpec::default())?;
    let cancel = CancellationToken::new();
    let budget = PageBudget {
        max_rows: 1_000,
        max_bytes: 1_048_576,
    };
    let mut snapshot = reader.snapshot(&query, &cancel).await?;
    let started = Instant::now();
    let mut after = None;
    let mut rows = 0_u64;
    let mut pages = 0_u64;
    let mut latencies = Vec::new();
    let mut last_key = None;
    for _ in 0..2_001 {
        let start = Instant::now();
        let page = snapshot.page(after.as_ref(), budget, &cancel).await?;
        latencies.push(start.elapsed().as_secs_f64() * 1000.0);
        assert!(page.retained_bytes <= budget.max_bytes);
        for row in page.rows {
            if let Some(last) = &last_key {
                assert!(last < &row.key);
            }
            last_key = Some(row.key);
            rows = rows.checked_add(1).ok_or("row overflow")?;
        }
        pages = pages.checked_add(1).ok_or("page overflow")?;
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    assert!(after.is_none());
    assert_eq!(rows, u64::from(count));
    let elapsed = started.elapsed();
    let catalog_digest = snapshot.catalog_digest();
    snapshot.finish(&cancel).await?;
    let explanation = explain(&fixture).await?;
    assert!(explanation.contains("Index Scan") || explanation.contains("Index Only Scan"));
    assert!(!explanation.contains("Seq Scan"));
    latencies.sort_by(f64::total_cmp);
    let result = json!({"kind":"native_postgres_header_keyset_probe","profile":if cfg!(debug_assertions){"debug"}else{"release"},
        "fixture":"resource header table only; not AWS traffic, ingestion, or detail throughput",
        "rows":rows,"pages":pages,"accounts":count.div_ceil(count.div_ceil(10_000)),"page_rows":budget.max_rows,"page_bytes":budget.max_bytes,
        "populate_ms":populate_ms,"table_and_index_bytes":table_bytes,"traversal_seconds":elapsed.as_secs_f64(),
        "rows_per_second":f64::from(count)/elapsed.as_secs_f64(),"page_ms_p50":quantile(&latencies,50)?,
        "page_ms_p95":quantile(&latencies,95)?,"page_ms_max":latencies.last(),"explain":explanation,
        "process_status":rss(),"catalog_digest":catalog_digest});
    println!("{}", serde_json::to_string(&result)?);
    if let Ok(path) = std::env::var("INVENTORY_READ_PROBE_OUTPUT") {
        tokio::fs::write(path, serde_json::to_vec_pretty(&result)?).await?;
    }
    reader.close().await;
    fixture.finish().await
}

fn quantile(values: &[f64], percentile: usize) -> TestResult<f64> {
    let index = values
        .len()
        .checked_sub(1)
        .ok_or("empty samples")?
        .saturating_mul(percentile)
        / 100;
    values
        .get(index)
        .copied()
        .ok_or_else(|| "missing percentile".into())
}

async fn explain(fixture: &support::Fixture) -> TestResult<String> {
    let lines:Vec<String>=sqlx::query_scalar("EXPLAIN (ANALYZE,BUFFERS,FORMAT TEXT) SELECT account,region,kind,id,name,content_hash,first_seen,last_changed FROM inventory.resources WHERE (account,region,kind,id)>($1,$2,$3,$4) ORDER BY account,region,kind,id LIMIT 1001")
        .bind("000000005000").bind("global").bind("AWS::Example::Kind0").bind("resource-00000050")
        .fetch_all(&fixture.pool).await?;
    Ok(lines.join("\n"))
}

fn rss() -> String {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("VmRSS:") || line.starts_with("VmHWM:"))
        .collect::<Vec<_>>()
        .join("\n")
}
