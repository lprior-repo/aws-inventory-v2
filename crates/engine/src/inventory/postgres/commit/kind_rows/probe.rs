use super::{Column, KindSchema, Observation, Prepared, ResourceKey, ScalarType, persist_groups};
use crate::inventory::facets::Aggregate;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, SqlName};
use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{AssertSqlSafe, Connection, PgPool};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn prepared(kind: &Kind, index: usize, wide: bool) -> TestResult<Prepared> {
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: kind.clone(),
        id: ResourceId::parse(&format!("r-{index}"))?,
    };
    let field = if wide {
        Value::Bytes(vec![5; 1024])
    } else {
        Value::Null
    };
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        field,
    )])))?;
    let observation = Observation::new(key, record, &Exclusions::none(), None)?;
    Ok(Prepared {
        aggregate: Aggregate {
            observation,
            references: Vec::new(),
        },
        hash: [1; 32],
        content_changed: true,
        first_seen: 1,
        last_changed: 1,
        new: true,
    })
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn alternating_copy_and_unnest_preserve_registry_order_and_payloads() -> TestResult {
    let db = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(db.url()).await?;
    let result = check(&pool).await;
    pool.close().await;
    db.finish().await?;
    result
}

async fn check(pool: &PgPool) -> TestResult {
    let mut connection = pool.acquire().await?;
    let mut tx = connection.begin().await?;
    sqlx::raw_sql("CREATE SCHEMA inventory;
        CREATE TEMP TABLE writes(seq bigserial,kind text,width int);
        CREATE FUNCTION inventory.record_write() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN INSERT INTO writes(kind,width) VALUES(TG_TABLE_NAME,octet_length(NEW.f_1)); RETURN NEW; END $$;")
        .execute(&mut *tx).await?;
    let mut kinds = Vec::new();
    let mut expected = Vec::new();
    for (index, count) in [255, 256, 255, 264].into_iter().enumerate() {
        let kind = Kind::parse(&format!("AWS::Fixture::Kind{index}"))?;
        let table = format!("kind_{index}");
        let ddl=format!("CREATE TABLE inventory.{table}(account text,region text,id text,content_hash bytea,
            first_seen bigint,last_changed bigint,record bytea,f_1 bytea,PRIMARY KEY(account,region,id));
            CREATE TRIGGER ordered BEFORE INSERT ON inventory.{table} FOR EACH ROW EXECUTE FUNCTION inventory.record_write();");
        sqlx::raw_sql(AssertSqlSafe(ddl)).execute(&mut *tx).await?;
        let wide = count >= 256;
        let rows = (0..count)
            .map(|i| prepared(&kind, i, wide))
            .collect::<TestResult<Vec<_>>>()?;
        let schema = KindSchema::new(
            kind,
            SqlName::parse(&table)?,
            vec![Column::new(vec![FieldId::new(1)?], ScalarType::Blob)?],
        )?;
        kinds.push((schema, rows));
        expected.extend(std::iter::repeat_n((table, wide.then_some(1024)), count));
    }
    let groups = kinds
        .iter()
        .map(|(schema, rows)| (schema, rows.iter().collect()))
        .collect();
    persist_groups(&mut tx, groups, Some(256)).await?;
    let actual: Vec<(String, Option<i32>)> =
        sqlx::query_as("SELECT kind,width FROM writes ORDER BY seq")
            .fetch_all(&mut *tx)
            .await?;
    if actual != expected {
        return Err("kind order or typed value mismatch".into());
    }
    tx.commit().await?;
    let gone: bool = sqlx::query_scalar("SELECT to_regclass('pg_temp.stg_kind_1') IS NULL")
        .fetch_one(&mut *connection)
        .await?;
    assert!(gone);
    Ok(())
}
