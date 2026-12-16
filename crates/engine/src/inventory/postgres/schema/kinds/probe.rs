//! Opt-in cold DDL measurement. Batch time bounds the advisory lock hold
//! from above. Registry construction, shared DDL, ingestion and ANALYZE are
//! all outside the timer.
use super::{KindSchema, create_batch};
use inventory_core::inventory::{Column, Kind, ScalarType, SqlName};
use inventory_core::record::FieldId;
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::PgPool;
use std::{sync::Arc, time::Instant};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn schema(index: u32) -> TestResult<Arc<KindSchema>> {
    let columns = (1..=6)
        .map(|i| Ok(Column::new(vec![FieldId::new(i)?], ScalarType::Text)?))
        .collect::<TestResult<Vec<_>>>()?;
    Ok(Arc::new(KindSchema::new(
        Kind::parse(&format!("AWS::Fixture::Kind{index}"))?,
        SqlName::parse(&format!("kind_{index}"))?,
        columns,
    )?))
}

#[tokio::test]
#[ignore = "PostgreSQL cold/resumed DDL probe"]
async fn kind_batch_probe() -> TestResult {
    let schemas = (0..2175).map(schema).collect::<TestResult<Vec<_>>>()?;
    for batch in [500, 750, 1000] {
        let db = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPool::connect(db.url()).await?;
        let result = measure(&pool, &schemas, batch).await;
        pool.close().await;
        db.finish().await?;
        result?;
    }
    Ok(())
}

async fn measure(pool: &PgPool, schemas: &[Arc<KindSchema>], batch: usize) -> TestResult {
    sqlx::raw_sql("CREATE SCHEMA inventory;
        CREATE TABLE inventory.kinds(kind text PRIMARY KEY,table_name text NOT NULL UNIQUE);
        CREATE TABLE inventory.kind_schemas(kind text PRIMARY KEY,table_name text NOT NULL,definition bytea NOT NULL)")
        .execute(pool).await?;
    let registry = super::super::tests::startup_registry()?;
    for phase in ["fresh", "resumed"] {
        let mut times = Vec::new();
        for chunk in schemas.chunks(batch) {
            let start = Instant::now();
            create_batch(pool, &registry, chunk, None).await?;
            times.push(start.elapsed().as_micros());
        }
        println!("KIND_DDL {phase} batch={batch} txn_us={times:?}");
        let count:i64=sqlx::query_scalar("SELECT count(*) FROM inventory.kinds JOIN inventory.kind_schemas USING(kind,table_name)").fetch_one(pool).await?;
        if count != i64::try_from(schemas.len())? {
            return Err("kind metadata mismatch".into());
        }
    }
    Ok(())
}
