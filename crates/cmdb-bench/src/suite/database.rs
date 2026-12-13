//! PostgreSQL samples use the production store, writer, reader and exporter.
//! Each sample owns a disposable database; fixture setup is timed only by Ready.

mod fixture;
mod grouped;
mod matrix;
mod overlap;
mod read;
mod retirement;
mod types;
mod write;

use super::{Observation, Profile, RunContext, SuiteResult};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_harness::postgres::TestDatabase;
use std::{io::Read, time::Instant};

pub(crate) use matrix::cases;
pub(crate) use types::Case;

pub(crate) async fn run(case: &Case, context: &RunContext) -> SuiteResult<Observation> {
    case.validate()?;
    let catalog_read_started = Instant::now();
    let bytes = catalog(context)?;
    let catalog_read_ns = elapsed(catalog_read_started)?;
    let catalog_parse_started = Instant::now();
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let catalog_parse_ns = elapsed(catalog_parse_started)?;
    let provision_started = Instant::now();
    let database = provision(context).await?;
    let process_setup = ProcessSetup {
        catalog_read_ns,
        catalog_parse_ns,
        database_provision_ns: elapsed(provision_started)?,
    };
    let result = run_owned(case, context, &catalog, &database, process_setup).await;
    let cleanup = database.finish().await;
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error.into()),
        (Err(error), Err(cleanup)) => {
            Err(format!("{error}; database cleanup failed: {cleanup}").into())
        }
    }
}

async fn provision(context: &RunContext) -> SuiteResult<TestDatabase> {
    let admin = context
        .postgres_admin
        .as_deref()
        .ok_or("PostgreSQL capability missing")?;
    let database = TestDatabase::create_registered(
        admin,
        |name| async move {
            fixture::register_database(context, &name)
                .await
                .map_err(|error| inventory_harness::HarnessError::invalid(error.to_string()))
        },
        |name| async move {
            fixture::confirm_database(context, &name)
                .await
                .map_err(|error| inventory_harness::HarnessError::invalid(error.to_string()))
        },
    )
    .await?;
    Ok(database)
}

async fn run_owned(
    case: &Case,
    context: &RunContext,
    catalog: &RuntimeCatalog<'_>,
    database: &TestDatabase,
    process_setup: ProcessSetup,
) -> SuiteResult<Observation> {
    let current = matches!(case, Case::ReadyCurrent(_));
    let preinstall_ns = if let Case::ReadyCurrent(shape) = case {
        let started = Instant::now();
        fixture::Fixture::create(&Case::Ready(*shape), catalog, database)
            .await?
            .close()
            .await?;
        elapsed(started)?
    } else {
        0
    };
    let ready_started = Instant::now();
    let fixture = fixture::Fixture::create(case, catalog, database).await?;
    let fixture_create_ns = elapsed(ready_started)?;
    let mut result = execute(case, context, catalog, &fixture, ready_started).await;
    if matches!(case, Case::Ready(_) | Case::ReadyCurrent(_))
        && let Ok(observation) = &mut result
    {
        observation.counters.extend([
            ("catalog_read_time_ns".into(), process_setup.catalog_read_ns),
            (
                "catalog_parse_time_ns".into(),
                process_setup.catalog_parse_ns,
            ),
            (
                "database_provision_time_ns".into(),
                process_setup.database_provision_ns,
            ),
            ("fixture_create_time_ns".into(), fixture_create_ns),
            ("schema_registry_time_ns".into(), fixture.setup.registry_ns),
            ("schema_preinstall_time_ns".into(), preinstall_ns),
            ("schema_and_indexes_included".into(), u64::from(!current)),
            (
                "schema_create_time_ns".into(),
                if current { 0 } else { fixture.setup.schema_ns },
            ),
            (
                "schema_open_time_ns".into(),
                if current { fixture.setup.schema_ns } else { 0 },
            ),
            (
                "fixture_pool_open_time_ns".into(),
                fixture.setup.pool_open_ns,
            ),
            (
                "fixture_validation_time_ns".into(),
                fixture.setup.validation_ns,
            ),
        ]);
    }
    let cleanup = fixture.close().await;
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Err(error), Ok(())) => Err(error),
        (Ok(_), Err(error)) => Err(error),
        (Err(error), Err(cleanup)) => {
            Err(format!("{error}; store cleanup failed: {cleanup}").into())
        }
    }
}

#[derive(Clone, Copy)]
struct ProcessSetup {
    catalog_read_ns: u64,
    catalog_parse_ns: u64,
    database_provision_ns: u64,
}

async fn execute(
    case: &Case,
    context: &RunContext,
    catalog: &RuntimeCatalog<'_>,
    fixture: &fixture::Fixture,
    ready_started: Instant,
) -> SuiteResult<Observation> {
    let mut observation = match case {
        Case::Grouped { rows, barrier } => {
            grouped::run(*rows, *barrier, catalog, fixture, context).await?
        }
        Case::Write(case) => write::run(case, catalog, fixture, context).await?,
        Case::Read(case) => read::run(case, catalog, fixture, context).await?,
        Case::Export(case) => read::export(case, catalog, fixture, context).await?,
        Case::Ready(shape) | Case::ReadyCurrent(shape) => {
            read::ready(*shape, catalog, fixture, context, ready_started).await?
        }
        Case::Retirement(case) => retirement::run(case, catalog, fixture, context).await?,
        Case::Overlap(case) => overlap::run(case, catalog, fixture, context).await?,
    };
    observation
        .counters
        .insert("postgres_version_num".into(), fixture.version);
    observation
        .counters
        .insert("synchronous_commit_on".into(), 1);
    observation.counters.insert("server_fsync_on".into(), 1);
    observation
        .counters
        .insert("server_full_page_writes_on".into(), 1);
    observation.counters.insert(
        "catalog_kind_tables".into(),
        u64::try_from(catalog.schemas().len())?,
    );
    observation.counters.insert(
        "fixture_autovacuum_disabled".into(),
        u64::from(matches!(case, Case::Read(_) | Case::Export(_))),
    );
    Ok(observation)
}

fn catalog(context: &RunContext) -> SuiteResult<Vec<u8>> {
    let bound = u64::try_from(inventory_core::catalog::MAX_CATALOG_BYTES)?;
    let mut bytes = Vec::new();
    std::fs::File::open(&context.catalog)?
        .take(bound.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.is_empty() || u64::try_from(bytes.len())? > bound {
        return Err("empty or oversized benchmark catalog".into());
    }
    Ok(bytes)
}

fn elapsed(started: Instant) -> SuiteResult<u64> {
    Ok(u64::try_from(started.elapsed().as_nanos())?)
}
