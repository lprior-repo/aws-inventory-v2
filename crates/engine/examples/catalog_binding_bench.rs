//! Catalog admission cost on an initialized PostgreSQL store. Database setup,
//! file I/O and runtime decoding are outside the repeated-validation timer.
//! Run through `inventory-harness postgres fixture --` in release mode.
//! Sample zero is the first uncached check. For the pre-cache baseline, replace
//! only the validation call with `validate_catalog(black_box(catalog.raw_bytes()))`.

use inventory_core::catalog::{MAX_CATALOG_BYTES, runtime::RuntimeCatalog};
use inventory_engine::inventory::{
    InventoryStore, SchemaRegistry,
    postgres::{DatabaseUrl, PgStore, PgWriteConfig},
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use std::{error::Error, fs::File, hint::black_box, io::Read, time::Instant};

type Failure = Box<dyn Error>;

fn count(value: Option<String>, maximum: usize) -> Result<usize, Failure> {
    let count = value.ok_or("missing sample or round count")?.parse()?;
    if !(1..=maximum).contains(&count) {
        return Err("sample or round count exceeds its bound".into());
    }
    Ok(count)
}

fn read_input(path: &str) -> Result<Vec<u8>, Failure> {
    let limit = u64::try_from(MAX_CATALOG_BYTES)?
        .checked_add(1)
        .ok_or("catalog input bound overflow")?;
    let mut bytes = Vec::new();
    File::open(path)?.take(limit).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_CATALOG_BYTES {
        return Err("catalog input exceeds its bound".into());
    }
    Ok(bytes)
}

async fn measure(
    store: &impl InventoryStore,
    catalog: &RuntimeCatalog<'_>,
    sample: usize,
    rounds: usize,
) -> Result<(), Failure> {
    let started = Instant::now();
    for _ in 0..rounds {
        black_box(store)
            .validate_runtime_catalog(black_box(catalog))
            .await?;
    }
    println!(
        "sample={sample} rounds={rounds} elapsed_ns={}",
        started.elapsed().as_nanos()
    );
    Ok(())
}

async fn run(
    url: &DatabaseUrl,
    bytes: &[u8],
    samples: usize,
    rounds: usize,
) -> Result<(), Failure> {
    let started = Instant::now();
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    println!("runtime_decode_ns={}", started.elapsed().as_nanos());
    let registry = SchemaRegistry::new(bytes, catalog.schemas().to_vec())?;
    let store = PgStore::create(url, registry, PgWriteConfig::default()).await?;
    let result = async {
        println!("catalog_bytes={} samples={samples}", bytes.len());
        measure(&store, &catalog, 0, 1).await?;
        for sample in 1..=samples {
            measure(&store, &catalog, sample, rounds).await?;
        }
        Ok(())
    }
    .await;
    store.close().await;
    result
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .ok_or("usage: catalog_binding_bench CATALOG SAMPLES ROUNDS")?;
    let samples = count(args.next(), 31)?;
    let rounds = count(args.next(), 10_000)?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let bytes = read_input(&path)?;
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = match DatabaseUrl::parse(database.url()) {
        Ok(url) => run(&url, &bytes, samples, rounds).await,
        Err(error) => Err(error.into()),
    };
    database.finish().await?;
    result
}
