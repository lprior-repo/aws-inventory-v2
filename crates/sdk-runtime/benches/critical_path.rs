use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use inventory_core::catalog::runtime::{ExecutionIndex, RuntimeCatalog};
use inventory_engine::inventory::{CompleteCatalog, SchemaRegistry};
use std::hint::black_box;

// Match the same generated full catalog used by the inventory CLI. File I/O is
// intentionally outside these measurements so each iteration measures parse,
// store registry construction, or plan-index preparation.
const CATALOG_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/aws-api.catalog");
const REPRESENTATIVE_OPERATION: &str = "ec2:DescribeReplaceRootVolumeTasks";

fn complete_catalog(bytes: &[u8]) -> CompleteCatalog<'_> {
    match CompleteCatalog::from_bytes(bytes) {
        Ok(catalog) => catalog,
        Err(error) => {
            eprintln!("invalid benchmark catalog: {error}");
            std::process::exit(1);
        }
    }
}

fn execution_index<'a, 'b>(catalog: &'a RuntimeCatalog<'b>) -> ExecutionIndex<'a, 'b> {
    match ExecutionIndex::build(catalog) {
        Ok(index) => index,
        Err(error) => {
            eprintln!("could not prepare benchmark execution index: {error}");
            std::process::exit(1);
        }
    }
}

fn critical_path(c: &mut Criterion) {
    let bytes = match std::fs::read(CATALOG_PATH) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("generate catalog/aws-api.catalog before benchmarking: {error}");
            std::process::exit(1)
        }
    };
    let full = complete_catalog(&bytes);
    let representative = [REPRESENTATIVE_OPERATION.to_owned()];
    if full
        .lookup("ec2", "DescribeReplaceRootVolumeTasks")
        .is_none()
    {
        eprintln!("representative operation is absent from the full catalog");
        std::process::exit(1);
    }

    let mut catalog_group = c.benchmark_group("inventory_cli_catalog");
    catalog_group.throughput(Throughput::Bytes(
        u64::try_from(bytes.len()).unwrap_or(u64::MAX),
    ));
    catalog_group.bench_function("complete_decode", |b| {
        b.iter(|| {
            let decoded = complete_catalog(black_box(bytes.as_slice()));
            black_box((decoded.plans().len(), decoded.schemas().len()));
        });
    });
    catalog_group.finish();
    c.bench_function("inventory_cli_schema_registry", |b| {
        b.iter(|| match SchemaRegistry::from_complete(black_box(&full)) {
            Ok(registry) => black_box(registry),
            Err(error) => {
                eprintln!("failed to construct store registry: {error}");
                std::process::exit(1)
            }
        });
    });

    let mut plans = c.benchmark_group("inventory_cli_plan_preparation");
    plans.bench_function("full_execution_index", |b| {
        b.iter(|| {
            let index = execution_index(black_box(&full));
            black_box(index.stats());
        });
    });
    plans.bench_with_input(
        BenchmarkId::new("selected_operation_index", REPRESENTATIVE_OPERATION),
        &representative,
        |b, selectors| {
            b.iter(|| {
                let selected = match full.selected_services(black_box(selectors)) {
                    Ok(catalog) => catalog,
                    Err(error) => {
                        eprintln!("representative selector failed: {error}");
                        std::process::exit(1);
                    }
                };
                let index = execution_index(&selected);
                black_box((selected.plans().len(), index.stats()));
            });
        },
    );
    plans.finish();
}

criterion_group!(benches, critical_path);
criterion_main!(benches);
