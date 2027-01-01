use super::{
    RunContext, SuiteResult,
    types::{Case, Shape, State},
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry};
use inventory_harness::postgres::TestDatabase;
use sqlx::{AssertSqlSafe, PgPool, postgres::PgPoolOptions};
use std::{num::NonZeroUsize, sync::Arc};
use tokio::io::AsyncWriteExt;

pub(super) struct Fixture {
    pub store: Arc<PgStore>,
    pub pool: PgPool,
    pub url: String,
    pub name: String,
    pub version: u64,
    pub setup: FixtureSetup,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FixtureSetup {
    pub registry_ns: u64,
    pub schema_ns: u64,
    pub pool_open_ns: u64,
    pub validation_ns: u64,
}

fn write_config(case: &Case) -> SuiteResult<PgWriteConfig> {
    Ok(match case {
        Case::Write(write_case) => PgWriteConfig::new(u32::from(write_case.pool))?
            .with_copy_min_rows(
                NonZeroUsize::new(usize::from(write_case.copy_min_rows))
                    .ok_or("zero COPY threshold")?,
            ),
        Case::Grouped { .. }
        | Case::Read(_)
        | Case::Export(_)
        | Case::Ready(_)
        | Case::ReadyCurrent(_)
        | Case::Retirement(_)
        | Case::Overlap(_) => PgWriteConfig::default(),
    })
}

impl Fixture {
    pub async fn create(
        case: &Case,
        catalog: &RuntimeCatalog<'_>,
        database: &TestDatabase,
    ) -> SuiteResult<Self> {
        let config = write_config(case)?;
        let url = DatabaseUrl::parse(database.url())?;
        let (store, registry_ns, schema_ns) = if matches!(case, Case::ReadyCurrent(_)) {
            let started = std::time::Instant::now();
            let store = PgStore::open(&url, config, catalog).await?;
            (store, 0, super::elapsed(started)?)
        } else {
            let registry_started = std::time::Instant::now();
            let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
            let registry_ns = super::elapsed(registry_started)?;
            let schema_started = std::time::Instant::now();
            let store = PgStore::create_fresh(&url, registry, config).await?;
            (store, registry_ns, super::elapsed(schema_started)?)
        };
        let pool_started = std::time::Instant::now();
        let pool = match PgPoolOptions::new()
            .max_connections(1)
            .connect(database.url())
            .await
        {
            Ok(pool) => pool,
            Err(error) => {
                store.close().await;
                return Err(error.into());
            }
        };
        let pool_open_ns = super::elapsed(pool_started)?;
        let fixture = Self {
            store: Arc::new(store),
            pool,
            url: database.url().into(),
            name: database.name().into(),
            version: 0,
            setup: FixtureSetup {
                registry_ns,
                schema_ns,
                pool_open_ns,
                validation_ns: 0,
            },
        };
        let validation_started = std::time::Instant::now();
        match fixture.validate(case, catalog).await {
            Ok(version) => Ok(Self {
                version,
                setup: FixtureSetup {
                    validation_ns: super::elapsed(validation_started)?,
                    ..fixture.setup
                },
                ..fixture
            }),
            Err(error) => {
                let cleanup = fixture.close().await;
                match cleanup {
                    Ok(()) => Err(error),
                    Err(failed_cleanup) => Err(format!("{error}; {failed_cleanup}").into()),
                }
            }
        }
    }

    async fn validate(&self, case: &Case, catalog: &RuntimeCatalog<'_>) -> SuiteResult<u64> {
        if self.store.synchronous_commit_setting().await? != "on" {
            return Err("database benchmark requires synchronous_commit=on".into());
        }
        let settings: (String, String, String) = sqlx::query_as(
            "SELECT current_setting('server_version_num'),current_setting('fsync'),current_setting('full_page_writes')"
        ).fetch_one(&self.pool).await?;
        if settings.1 != "on" || settings.2 != "on" {
            return Err("database benchmark requires fsync=on and full_page_writes=on".into());
        }
        if matches!(case, Case::Read(_) | Case::Export(_)) {
            disable_fixture_autovacuum(&self.pool, catalog).await?;
        }
        Ok(settings.0.parse::<u64>()?)
    }

    pub async fn wal_position(&self) -> SuiteResult<u64> {
        let position: i64 = sqlx::query_scalar(
            "SELECT pg_wal_lsn_diff(pg_current_wal_insert_lsn(), '0/0')::bigint",
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(u64::try_from(position)?)
    }

    pub async fn wal_delta(&self, start: u64) -> SuiteResult<u64> {
        self.wal_position()
            .await?
            .checked_sub(start)
            .ok_or_else(|| "WAL position regressed".into())
    }

    pub async fn close(self) -> SuiteResult {
        self.pool.close().await;
        Arc::try_unwrap(self.store)
            .map_err(|_| "database writer retained store after drain")?
            .close()
            .await;
        Ok(())
    }

    pub fn workload(
        &self,
        shape: Shape,
        context: &RunContext,
    ) -> SuiteResult<crate::pipeline::Workload> {
        Ok(crate::pipeline::Workload {
            database: crate::pipeline::BenchDatabase::parse(&self.url)?,
            catalog: context.catalog.clone(),
            pages: usize::from(shape.pages),
            rows: usize::from(shape.rows),
            concurrency: usize::from(shape.scopes),
            same_account: false,
            tagged: true,
            graph: None,
        })
    }

    pub async fn state(&self, state: State) -> SuiteResult {
        match state {
            State::Loaded => {}
            State::Analyzed => {
                sqlx::query("ANALYZE").execute(&self.pool).await?;
            }
            State::Vacuumed => {
                sqlx::query("VACUUM (ANALYZE)").execute(&self.pool).await?;
            }
        }
        Ok(())
    }
}

async fn disable_fixture_autovacuum(pool: &PgPool, catalog: &RuntimeCatalog<'_>) -> SuiteResult {
    let table = catalog
        .schemas()
        .iter()
        .find(|schema| schema.kind().as_str() == "AWS::DynamoDB::Table")
        .ok_or("DynamoDB table schema missing")?
        .table()
        .as_str();
    for name in ["resources", "tags", "resource_scopes", table] {
        let parsed_name = inventory_core::inventory::SqlName::parse(name)?;
        let sql = format!(
            "ALTER TABLE inventory.\"{}\" SET (autovacuum_enabled=false)",
            parsed_name.as_str()
        );
        sqlx::query(AssertSqlSafe(sql)).execute(pool).await?;
    }
    Ok(())
}

pub(super) async fn register_database(context: &RunContext, name: &str) -> SuiteResult {
    let mut ledger = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(context.scratch.join("db-names"))
        .await?;
    ledger
        .write_all(format!("pending\t{name}\n").as_bytes())
        .await?;
    ledger.sync_all().await?;
    Ok(())
}

pub(super) async fn confirm_database(context: &RunContext, name: &str) -> SuiteResult {
    let mut ledger = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(context.scratch.join("db-names"))
        .await?;
    ledger
        .write_all(format!("owned\t{name}\n").as_bytes())
        .await?;
    ledger.sync_all().await?;
    Ok(())
}
