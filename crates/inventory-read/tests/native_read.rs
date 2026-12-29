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

#[path = "native_read/mod.rs"]
mod cases;
#[allow(dead_code)]
#[path = "postgres_support/mod.rs"]
mod support;

use inventory_read::{PageBudget, QuerySpec, Reader, ReaderOptions};
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

async fn reader(fixture: &support::Fixture) -> TestResult<Reader> {
    Ok(Reader::open(fixture.url(), ReaderOptions::default()).await?)
}

fn page_size(max_rows: u16) -> PageBudget {
    PageBudget {
        max_rows,
        ..PageBudget::default()
    }
}

fn all() -> QuerySpec {
    QuerySpec::default()
}

async fn collect_keys(reader: &Reader) -> TestResult<Vec<inventory_core::inventory::ResourceKey>> {
    let query = reader.prepare(all())?;
    let cancel = CancellationToken::new();
    let mut cursor = None;
    let mut keys = Vec::new();
    for _ in 0..100 {
        let page = reader
            .live_page(&query, cursor.as_ref(), page_size(2), &cancel)
            .await?;
        keys.extend(page.rows.into_iter().map(|row| row.key));
        cursor = page.next;
        if cursor.is_none() {
            return Ok(keys);
        }
    }
    Err("test traversal failed to terminate".into())
}
