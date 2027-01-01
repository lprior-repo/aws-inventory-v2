#[path = "execution_index_bench/legacy.rs"]
mod legacy;

use inventory_core::catalog::runtime::{ExecutionIndex, RuntimeCatalog};
use std::{error::Error, fs::File, hint::black_box, io::Read, time::Instant};

type Failure = Box<dyn Error>;

struct Sample {
    build_ns: u128,
    query_ns: u128,
    queries: u64,
    consumers: u64,
}

fn main() -> Result<(), Failure> {
    let args = std::env::args().skip(1).take(4).collect::<Vec<_>>();
    let path = args
        .first()
        .ok_or("usage: execution_index_bench CATALOG [SAMPLES] [ROUNDS]")?;
    if args.len() > 3 {
        return Err("too many arguments".into());
    }
    let samples = argument(args.get(1), 31, 1_000)?;
    let rounds = argument(args.get(2), 16, 10_000)?;
    let bytes = read(path)?;
    let started = Instant::now();
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    println!(
        "{{\"catalog_bytes\":{},\"plans\":{},\"decode_ns\":{}}}",
        bytes.len(),
        catalog.plans().len(),
        started.elapsed().as_nanos()
    );
    let mut expected = None;
    for mode in ["legacy", "prepared_names", "prepared_ids"] {
        let actual = report(&catalog, mode, samples, rounds)?;
        if expected.is_some_and(|item_expected| item_expected != actual) {
            return Err("benchmark modes performed unequal query or result work".into());
        }
        expected = Some(actual);
    }
    Ok(())
}

fn argument(value: Option<&String>, default: usize, maximum: usize) -> Result<usize, Failure> {
    let parsed_value = value.map_or(Ok(default), |parsed_value_2| {
        parsed_value_2.parse::<usize>()
    })?;
    if parsed_value == 0 || parsed_value > maximum {
        return Err("benchmark argument exceeds bound".into());
    }
    Ok(parsed_value)
}

fn read(path: &str) -> Result<Vec<u8>, Failure> {
    let maximum = inventory_core::catalog::MAX_CATALOG_BYTES;
    let limit = u64::try_from(maximum)?
        .checked_add(1)
        .ok_or("catalog length overflow")?;
    let mut bytes = Vec::new();
    File::open(path)?.take(limit).read_to_end(&mut bytes)?;
    if bytes.len() > maximum {
        return Err("catalog exceeds byte bound".into());
    }
    Ok(bytes)
}

fn sample(catalog: &RuntimeCatalog<'_>, mode: &str, rounds: usize) -> Result<Sample, Failure> {
    let started = Instant::now();
    if mode == "legacy" {
        let index = legacy::ConsumerIndex::build(catalog)?;
        let build_ns = started.elapsed().as_nanos();
        let next_started = Instant::now();
        let (queries, consumers) = names(catalog, rounds, |service, operation, branch| {
            black_box(
                index
                    .candidates_for_branch(service, operation, branch)
                    .count(),
            )
        })?;
        return Ok(Sample {
            build_ns,
            query_ns: next_started.elapsed().as_nanos(),
            queries,
            consumers,
        });
    }
    let index = ExecutionIndex::build(catalog)?;
    let build_ns = started.elapsed().as_nanos();
    let next_started = Instant::now();
    let (queries, consumers) = if mode == "prepared_ids" {
        by_id(&index, rounds)?
    } else {
        names(catalog, rounds, |service, operation, branch| {
            black_box(
                index
                    .candidates_for_branch(service, operation, branch)
                    .count(),
            )
        })?
    };
    Ok(Sample {
        build_ns,
        query_ns: next_started.elapsed().as_nanos(),
        queries,
        consumers,
    })
}

fn names(
    catalog: &RuntimeCatalog<'_>,
    rounds: usize,
    mut lookup: impl FnMut(&str, &str, Option<&str>) -> usize,
) -> Result<(u64, u64), Failure> {
    let (mut queries, mut consumers) = (0_u64, 0_u64);
    for _ in 0..rounds {
        for plan in catalog.plans() {
            for branch in plan
                .branches()
                .iter()
                .map(Some)
                .chain(plan.branches().is_empty().then_some(None))
            {
                let count = lookup(
                    black_box(plan.service_name()),
                    black_box(plan.operation_name()),
                    black_box(branch.map(|item_branch| item_branch.discriminator.as_str())),
                );
                queries = queries.checked_add(1).ok_or("query counter overflow")?;
                consumers = consumers
                    .checked_add(u64::try_from(count)?)
                    .ok_or("consumer counter overflow")?;
            }
        }
    }
    Ok((queries, consumers))
}

fn by_id(index: &ExecutionIndex<'_, '_>, rounds: usize) -> Result<(u64, u64), Failure> {
    let (mut queries, mut consumers) = (0_u64, 0_u64);
    for _ in 0..rounds {
        for stage in index.stages() {
            let count = black_box(index.consumers(black_box(stage.id())).count());
            queries = queries.checked_add(1).ok_or("query counter overflow")?;
            consumers = consumers
                .checked_add(u64::try_from(count)?)
                .ok_or("consumer counter overflow")?;
        }
    }
    Ok((queries, consumers))
}

fn report(
    catalog: &RuntimeCatalog<'_>,
    mode: &str,
    count: usize,
    rounds: usize,
) -> Result<(u64, u64), Failure> {
    for _ in 0..3 {
        black_box(sample(catalog, mode, rounds)?);
    }
    let mut builds = Vec::new();
    let mut queries = Vec::new();
    builds.try_reserve_exact(count)?;
    queries.try_reserve_exact(count)?;
    let mut totals = None;
    for _ in 0..count {
        let sample = sample(catalog, mode, rounds)?;
        if totals.is_some_and(|item_totals| item_totals != (sample.queries, sample.consumers)) {
            return Err("query work changed between samples".into());
        }
        totals = Some((sample.queries, sample.consumers));
        builds.push(sample.build_ns);
        queries.push(sample.query_ns);
    }
    builds.sort_unstable();
    queries.sort_unstable();
    let (query_count, consumers) = totals.ok_or("no benchmark samples")?;
    println!(
        "{{\"mode\":\"{mode}\",\"samples\":{count},\"rounds\":{rounds},\"queries\":{query_count},\"consumers\":{consumers},\"build_ns_p50\":{},\"build_ns_p95\":{},\"build_ns_p99\":{},\"query_ns_p50\":{},\"query_ns_p95\":{},\"query_ns_p99\":{}}}",
        percentile(&builds, 50)?,
        percentile(&builds, 95)?,
        percentile(&builds, 99)?,
        percentile(&queries, 50)?,
        percentile(&queries, 95)?,
        percentile(&queries, 99)?
    );
    Ok((query_count, consumers))
}

fn percentile(values: &[u128], percentile: usize) -> Result<u128, Failure> {
    let index = values
        .len()
        .checked_sub(1)
        .and_then(|last| last.checked_mul(percentile))
        .and_then(|product| product.checked_div(100))
        .ok_or("percentile overflow")?;
    values
        .get(index)
        .copied()
        .ok_or_else(|| "percentile index absent".into())
}
