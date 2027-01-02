use inventory_control::{Contract, ControlStore, Id, Options, OptionsSpec, ServiceName};
use sqlx::{postgres::PgConnectOptions, postgres::PgPoolOptions};

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub struct Fixture {
    pub store: ControlStore,
    pub pool: sqlx::PgPool,
    pub name: ServiceName,
    pub url: String,
}

impl Fixture {
    pub async fn new(spec: OptionsSpec) -> TestResult<Self> {
        let url = inventory_harness::postgres::admin_url().map_err(|e| e.to_string())?;
        let name = ServiceName::parse(&format!("test-{}", Id::new()))?;
        let store = ControlStore::open(
            &url,
            name.clone(),
            Contract::new(&[1; 32], &[2; 32], 0, 1)?,
            Options::new(spec)?,
        )
        .await?;
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(4)
            .connect(&url)
            .await?;
        Ok(Self {
            store,
            pool,
            name,
            url,
        })
    }
    pub async fn expire(&self) -> TestResult {
        sqlx::query("UPDATE inventory.fleet_control_services SET lease_until=clock_timestamp()-interval '1 second' WHERE name=$1")
            .bind(self.name.as_str()).execute(&self.pool).await?;
        Ok(())
    }
    pub async fn finish(self) -> TestResult {
        self.store.close().await;
        sqlx::query("DELETE FROM inventory.fleet_control_jobs WHERE service=$1")
            .bind(self.name.as_str())
            .execute(&self.pool)
            .await?;
        sqlx::query("DELETE FROM inventory.fleet_control_services WHERE name=$1")
            .bind(self.name.as_str())
            .execute(&self.pool)
            .await?;
        self.pool.close().await;
        Ok(())
    }
}

pub struct IsolatedDatabase {
    pub pool: sqlx::PgPool,
    pub url: String,
    name: String,
    admin: sqlx::PgPool,
}

impl IsolatedDatabase {
    pub async fn new() -> TestResult<Self> {
        let base_url = inventory_harness::postgres::admin_url().map_err(|e| e.to_string())?;
        let base = base_url.parse::<PgConnectOptions>()?;
        let name = format!("control_{}", Id::new().as_str().replace('-', ""));
        let admin = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(base.clone())
            .await?;
        // The database name is generated from a canonical UUID and contains only
        // ASCII letters, digits, and underscores.
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .execute(&admin)
            .await?;
        let database_options = base.database(&name);
        // Preserve TLS/query parameters from the harness URL. PgConnectOptions' lossy
        // URL rendering omits some TLS settings used by the local fixture.
        let (authority_and_path, query) = base_url
            .split_once('?')
            .map_or((base_url.as_str(), None), |(left, right)| {
                (left, Some(right))
            });
        let path_start = authority_and_path
            .rfind('/')
            .ok_or("PostgreSQL URL is missing its database path")?;
        let authority = authority_and_path
            .get(..path_start)
            .ok_or("PostgreSQL URL database separator is not on a character boundary")?;
        let mut url = format!("{authority}/{name}");
        if let Some(present_query) = query {
            url.push('?');
            url.push_str(present_query);
        }
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect_with(database_options)
            .await?;
        Ok(Self {
            pool,
            url,
            name,
            admin,
        })
    }

    pub async fn finish(self) -> TestResult {
        self.pool.close().await;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS {} WITH (FORCE)",
            self.name
        )))
        .execute(&self.admin)
        .await?;
        self.admin.close().await;
        Ok(())
    }
}
