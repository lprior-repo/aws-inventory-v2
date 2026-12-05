use super::{Case, CatalogOperation, Observation, Profile, SuiteResult, ensure, measure};
use inventory_core::catalog::{
    MAX_CATALOG_BYTES,
    runtime::{ExecutionIndex, RuntimeCatalog},
};
use std::{hint::black_box, io::Read, path::Path};

pub(super) fn cases(_profile: Profile) -> Vec<Case> {
    [
        CatalogOperation::Decode,
        CatalogOperation::ExecutionIndex,
        CatalogOperation::LookupAll,
        CatalogOperation::LookupMisses,
        CatalogOperation::ConsumersByName,
        CatalogOperation::ConsumersById,
    ]
    .into_iter()
    .map(|operation| Case::Catalog { operation })
    .collect()
}

pub(super) fn run(operation: CatalogOperation, path: &Path) -> SuiteResult<Observation> {
    let bytes = read(path)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    ensure(
        !catalog.plans().is_empty(),
        "catalog benchmark requires callable plans",
    )?;
    let index = ExecutionIndex::build(&catalog)?;
    verify_index(&index)?;
    let mut observation = match operation {
        CatalogOperation::Decode => decode(&bytes, &catalog),
        CatalogOperation::ExecutionIndex => build_index(&catalog, &index),
        CatalogOperation::LookupAll => lookup(&catalog, false),
        CatalogOperation::LookupMisses => lookup(&catalog, true),
        CatalogOperation::ConsumersByName => consumers(&index, true),
        CatalogOperation::ConsumersById => consumers(&index, false),
    }?;
    let stats = index.stats();
    observation
        .counters
        .insert("catalog_fixture_bytes".into(), u64::try_from(bytes.len())?);
    observation
        .counters
        .insert("catalog_plans".into(), u64::try_from(stats.plans)?);
    observation
        .counters
        .insert("catalog_stages".into(), u64::try_from(stats.stages)?);
    observation.counters.insert(
        "catalog_dependency_edges".into(),
        u64::try_from(stats.dependency_edges)?,
    );
    observation.counters.insert(
        "catalog_consumer_links".into(),
        u64::try_from(stats.consumer_links)?,
    );
    Ok(observation)
}

fn read(path: &Path) -> SuiteResult<Vec<u8>> {
    let limit = u64::try_from(MAX_CATALOG_BYTES)?
        .checked_add(1)
        .ok_or("catalog read bound overflow")?;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(limit)
        .read_to_end(&mut bytes)?;
    ensure(
        !bytes.is_empty() && bytes.len() <= MAX_CATALOG_BYTES,
        "catalog fixture empty or exceeds byte bound",
    )?;
    Ok(bytes)
}

fn decode(bytes: &[u8], expected: &RuntimeCatalog<'_>) -> SuiteResult<Observation> {
    measure(
        1,
        bytes.len(),
        || Ok(RuntimeCatalog::from_bytes(black_box(bytes))?),
        |actual| {
            ensure(
                actual.plans().len() == expected.plans().len(),
                "decoded catalog plan count mismatch",
            )?;
            ensure(
                actual.schemas().len() == expected.schemas().len(),
                "decoded catalog schema count mismatch",
            )?;
            ensure(
                actual.source_digest() == expected.source_digest(),
                "decoded catalog source digest mismatch",
            )?;
            ensure(
                actual
                    .plans()
                    .iter()
                    .zip(expected.plans())
                    .all(|(actual, expected)| {
                        actual.service_name() == expected.service_name()
                            && actual.operation_name() == expected.operation_name()
                    }),
                "decoded catalog plan identity mismatch",
            )?;
            Ok(4)
        },
    )
}

fn build_index(
    catalog: &RuntimeCatalog<'_>,
    expected: &ExecutionIndex<'_, '_>,
) -> SuiteResult<Observation> {
    measure(
        4,
        0,
        || Ok(ExecutionIndex::build(black_box(catalog))?),
        |actual| {
            ensure(
                actual.stats() == expected.stats(),
                "execution index graph counts mismatch",
            )?;
            ensure(
                actual.topology() == expected.topology(),
                "execution index topology changed",
            )?;
            verify_index(actual)?;
            Ok(u64::try_from(actual.stages().len())?
                .checked_add(2)
                .ok_or("index check count overflow")?)
        },
    )
}

fn lookup(catalog: &RuntimeCatalog<'_>, missing: bool) -> SuiteResult<Observation> {
    let names = catalog
        .plans()
        .iter()
        .map(|plan| {
            (
                plan.service_name(),
                if missing {
                    format!("{}MissingBenchmarkOperation", plan.operation_name())
                } else {
                    plan.operation_name().to_owned()
                },
            )
        })
        .collect::<Vec<_>>();
    let expected = if missing { 0 } else { names.len() };
    let query_bytes = names
        .iter()
        .try_fold(0_usize, |sum, (service, operation)| {
            sum.checked_add(service.len())
                .and_then(|sum| sum.checked_add(operation.len()))
                .ok_or("lookup input byte overflow")
        })?;
    let mut observation = measure(
        64,
        query_bytes,
        || {
            Ok(black_box(&names)
                .iter()
                .filter(|(service, operation)| {
                    black_box(catalog.lookup(black_box(service), black_box(operation))).is_some()
                })
                .count())
        },
        |actual| {
            ensure(
                *actual == expected,
                "catalog lookup hit/miss count mismatch",
            )?;
            Ok(1)
        },
    )?;
    observation
        .counters
        .insert("lookups_per_batch".into(), u64::try_from(names.len())?);
    Ok(observation)
}

fn consumers(index: &ExecutionIndex<'_, '_>, named: bool) -> SuiteResult<Observation> {
    let expected = by_id(index)?;
    let queries = consumer_queries(index)?;
    ensure(
        by_name(index, &queries)? == expected,
        "named and numeric consumer lookups disagree",
    )?;
    // Only the named lookup has a meaningful byte-oriented input (its prepared
    // service/operation/branch strings). StageId inputs have no equivalent
    // wire-size semantic, so leave that operation's byte counter at zero.
    let input_bytes = if named {
        queries.iter().try_fold(0_usize, |total, query| {
            total
                .checked_add(query.service.len())
                .and_then(|total| total.checked_add(query.operation.len()))
                .and_then(|total| total.checked_add(query.branch.as_deref().map_or(0, str::len)))
                .ok_or("consumer lookup input byte overflow")
        })?
    } else {
        0
    };
    let mut observation = measure(
        16,
        input_bytes,
        || {
            if named {
                by_name(black_box(index), black_box(&queries))
            } else {
                by_id(black_box(index))
            }
        },
        |actual| {
            ensure(
                *actual == expected,
                "execution consumer lookup work count mismatch",
            )?;
            Ok(2)
        },
    )?;
    observation
        .counters
        .insert("lookups_per_batch".into(), expected.0);
    observation
        .counters
        .insert("consumers_per_batch".into(), expected.1);
    Ok(observation)
}

struct ConsumerQuery {
    service: String,
    operation: String,
    branch: Option<String>,
}

fn consumer_queries(index: &ExecutionIndex<'_, '_>) -> SuiteResult<Vec<ConsumerQuery>> {
    index
        .stages()
        .iter()
        .map(|stage| {
            let plan = index
                .plan(stage.plan_id())
                .ok_or("execution stage has no callable plan")?;
            Ok(ConsumerQuery {
                service: plan.service_name().to_owned(),
                operation: plan.operation_name().to_owned(),
                branch: stage
                    .branch()
                    .map(|branch| branch.discriminator.as_str().to_owned()),
            })
        })
        .collect()
}

fn by_id(index: &ExecutionIndex<'_, '_>) -> SuiteResult<(u64, u64)> {
    let total = index
        .stages()
        .iter()
        .try_fold(0_u64, |total, stage| -> SuiteResult<u64> {
            total
                .checked_add(u64::try_from(black_box(
                    index.consumers(black_box(stage.id())).count(),
                ))?)
                .ok_or_else(|| "consumer count overflow".into())
        })?;
    Ok((u64::try_from(index.stages().len())?, total))
}

fn by_name(index: &ExecutionIndex<'_, '_>, queries: &[ConsumerQuery]) -> SuiteResult<(u64, u64)> {
    ensure(
        queries.len() == index.stages().len(),
        "consumer lookup input does not match stage count",
    )?;
    let total =
        index
            .stages()
            .iter()
            .zip(queries)
            .try_fold(0_u64, |total, stage| -> SuiteResult<u64> {
                let count = black_box(
                    index
                        .candidates_for_branch(
                            black_box(&stage.1.service),
                            black_box(&stage.1.operation),
                            black_box(stage.1.branch.as_deref()),
                        )
                        .count(),
                );
                total
                    .checked_add(u64::try_from(count)?)
                    .ok_or_else(|| "consumer count overflow".into())
            })?;
    Ok((u64::try_from(index.stages().len())?, total))
}

fn verify_index(index: &ExecutionIndex<'_, '_>) -> SuiteResult {
    for stage in index.stages() {
        let plan = index
            .plan(stage.plan_id())
            .ok_or("index refers to missing plan")?;
        let branch = stage.branch().map(|branch| branch.discriminator.as_str());
        let mut named = index
            .candidates_for_branch(plan.service_name(), plan.operation_name(), branch)
            .map(|plan| {
                index
                    .plan_id(plan.service_name(), plan.operation_name())
                    .ok_or("consumer has no plan ordinal")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut numeric = index.consumers(stage.id()).collect::<Vec<_>>();
        named.sort_unstable();
        numeric.sort_unstable();
        ensure(
            named == numeric,
            "numeric and named execution consumer identities differ",
        )?;
    }
    Ok(())
}
