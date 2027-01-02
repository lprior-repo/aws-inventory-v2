use inventory_assessment::query::library::capture::read_resources;
use inventory_core::inventory::Kind;
use inventory_harness::postgres::{TestDatabase, admin_url};
use inventory_read::native::{NativeReadOptions, NativeReader};
use sqlx::PgPool;
use std::error::Error;
use std::time::Duration;

type TestResult = Result<(), Box<dyn Error>>;

async fn seed() -> TestResult<TestDatabase> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(database.url()).await?;
    for statement in [
        "CREATE SCHEMA inventory",
        "CREATE TABLE inventory.metadata(key text PRIMARY KEY,value bytea NOT NULL)",
        "INSERT INTO inventory.metadata(key,value) VALUES('catalog_digest',decode('0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20','hex'))",
        "CREATE TABLE inventory.resources(account text NOT NULL,region text NOT NULL,kind text NOT NULL,id text NOT NULL,name text,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,PRIMARY KEY(account,region,kind,id))",
    ] {
        sqlx::query(statement).execute(&pool).await?;
    }
    for (kind, id) in [("ec2:Instance", "i-1"), ("ec2:Instance", "i-2"), ("s3:Bucket", "b-1")] {
        sqlx::query(
            "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) VALUES('123456789012','us-east-1',$1,$2,'x',decode('0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20','hex'),1,1)",
        )
        .bind(kind)
        .bind(id)
        .execute(&pool)
        .await?;
    }
    Ok(database)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn read_resources_returns_only_the_asked_kind() -> TestResult {
    let database = seed().await?;
    let reader = NativeReader::open(database.url(), NativeReadOptions::default()).await?;
    let mut snapshot = reader.snapshot().await?;
    let kind = Kind::parse("ec2:Instance")?;
    let resources = read_resources(&mut snapshot, &kind, None, None).await?;
    let rows = match resources {
        Ok(Ok(rows)) => rows,
        Ok(Err(reason)) => panic!("read_resources failed: {reason}"),
        Err(error) => panic!("read_resources failed: {error:?}"),
    };
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|(key, _)| key.kind.as_str() == "ec2:Instance"));
    Ok(())
}
