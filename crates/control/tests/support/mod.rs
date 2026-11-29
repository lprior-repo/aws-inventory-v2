use inventory_control::{Contract, ControlStore, Id, Options, OptionsSpec, ServiceName};

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub struct Fixture {
    pub store: ControlStore,
    pub pool: sqlx::PgPool,
    pub name: ServiceName,
    pub url: String,
}

impl Fixture {
    pub async fn new(spec: OptionsSpec) -> TestResult<Self> {
        let url = std::env::var("INVENTORY_POSTGRES_URL")?;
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
