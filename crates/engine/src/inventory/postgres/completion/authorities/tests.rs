use super::*;
use crate::inventory::{WorkSpec, postgres::work::seed};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_core::record::ContentHash;
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, PgConnection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn work(sweep: &SweepId, index: usize) -> TestResult<WorkSpec> {
    let mut scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::Global,
        ServiceId::parse("fixture")?,
        OperationId::parse(&format!("Describe{}", index / 4))?,
        None,
    )?;
    // The two context discriminators with identical bindings must collapse.
    match index % 4 {
        0 => {}
        1 => scope = scope.with_branch("branch".to_owned())?,
        value => scope = scope.with_context(ContentHash::from_bytes([u8::try_from(value)?; 32])),
    }
    Ok(WorkSpec::new(sweep.clone(), scope, None, vec![9])?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_aggregate_matches_legacy_authority_for_mixed_writers() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = compare(database.url()).await;
    database.finish().await?;
    result
}

async fn compare(url: &str) -> TestResult {
    let mut conn = PgConnection::connect(url).await?;
    let sweep = SweepId::new("mixed".to_owned())?;
    for count in [1, 999, 1000, 1001, 23_893, 100_000] {
        let mut tx = conn.begin().await?;
        sqlx::raw_sql(
            "CREATE TEMP TABLE work_queue(
             sweep_id text, scope_key bytea, token bytea, bindings bytea, context bytea,
             state bigint,generation bigint,lease_until bigint,last_complete bigint,
             planned_root_scope_key bytea,authority_key bytea,authority_generation bigint,authority_complete bigint,
             early_start boolean NOT NULL DEFAULT false,
             PRIMARY KEY(sweep_id,scope_key)) ON COMMIT DROP;
             CREATE TEMP TABLE scope_outcomes(sweep_id text,scope_key bytea,outcome text,
             observed_at bigint,detail text,PRIMARY KEY(sweep_id,scope_key)) ON COMMIT DROP",
        )
        .execute(&mut *tx)
        .await?;
        let works = (0..count)
            .map(|i| work(&sweep, i))
            .collect::<TestResult<Vec<_>>>()?;
        for batch in works.chunks(5000) {
            seed::insert(&mut tx, &sweep, batch, 0, false).await?;
        }
        sqlx::raw_sql(
            "WITH input AS (SELECT scope_key,row_number() OVER (ORDER BY scope_key) AS i FROM work_queue),
             updated AS (UPDATE work_queue w SET
               generation=CASE WHEN i%13=0 THEN 0 ELSE 2 END,
               authority_generation=CASE WHEN i%13=0 THEN 0 WHEN i%17=0 THEN 1 ELSE 2 END,
               authority_complete=(i%7<>0)::int,
               authority_key=CASE WHEN i%3=0 THEN NULL ELSE w.authority_key END
             FROM input WHERE w.scope_key=input.scope_key RETURNING w.scope_key,i)
             INSERT INTO scope_outcomes(sweep_id,scope_key,outcome)
             SELECT 'mixed',scope_key,CASE i%11 WHEN 2 THEN 'failed' WHEN 3 THEN 'partial'
                WHEN 4 THEN 'unsupported' WHEN 5 THEN 'inaccessible' ELSE 'complete' END
             FROM updated WHERE i%5<>0"
        ).execute(&mut *tx).await?;
        let mut expected = BTreeMap::new();
        let mut rows = sqlx::query(
            "SELECT w.scope_key,bindings,outcome,authority_complete FROM work_queue w
             LEFT JOIN scope_outcomes USING(sweep_id,scope_key)
             WHERE generation>0 AND authority_generation=generation",
        )
        .fetch(&mut *tx);
        while let Some(row) = rows.try_next().await? {
            let scope = persisted_scope(row.try_get("scope_key")?)?;
            let source = ownership_scope_bytes(&scope, row.try_get("bindings")?)?;
            reduce(
                &mut expected,
                source,
                row.try_get::<Option<&str>, _>("outcome")? == Some("complete"),
                row.try_get::<i64, _>("authority_complete")? != 0,
            );
        }
        drop(rows);
        stage(&mut tx, &sweep).await?;
        let mut actual =
            sqlx::query("SELECT source,complete,prefix FROM inventory_complete_authorities")
                .fetch(&mut *tx);
        while let Some(row) = actual.try_next().await? {
            assert_eq!(
                expected.remove(row.try_get::<&[u8], _>("source")?),
                Some((row.try_get("complete")?, row.try_get("prefix")?))
            );
        }
        drop(actual);
        assert!(expected.is_empty());
        tx.rollback().await?;
    }
    conn.close().await?;
    Ok(())
}
