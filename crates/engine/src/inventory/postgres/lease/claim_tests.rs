use super::super::encode_scope;
use super::STANDALONE_CLAIM;
use crate::inventory::SweepId;
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, Row, postgres::PgConnection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn scope(operation: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::Global,
        ServiceId::parse("fixture")?,
        OperationId::parse(operation)?,
        None,
    )?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_standalone_claim_returns_auth_and_claim_rows() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        create_claim_tables(&mut connection).await?;
        let sweep = SweepId::new("standalone-claim".to_owned())?;
        sqlx::query("INSERT INTO inventory.sweeps(sweep_id,account) VALUES($1,$2)")
            .bind(sweep.as_str())
            .bind("123456789012")
            .execute(&mut connection)
            .await?;
        for operation in ["A", "B", "C"] {
            insert_work(&mut connection, &sweep, &scope(operation)?).await?;
        }

        let rows = execute_claim(&mut connection, &sweep, 1).await?;
        let status = validation_row(&rows)?;
        assert!(status.try_get::<bool, _>("authorized")?);
        assert_eq!(
            status.try_get::<Vec<String>, _>("active_sweeps")?,
            vec![sweep.as_str().to_owned()]
        );
        let claimed = claimed_rows(&rows)?;
        assert_eq!(claimed.len(), 1);
        let selected = claimed.first().ok_or("claim returned no row")?;
        assert_eq!(
            selected.try_get::<Vec<u8>, _>("scope_key")?,
            encode_scope(&scope("B")?)?
        );

        sqlx::query("UPDATE inventory.work_queue SET state=2")
            .execute(&mut connection)
            .await?;
        let empty = execute_claim(&mut connection, &sweep, 1).await?;
        assert!(validation_row(&empty)?.try_get::<bool, _>("authorized")?);
        assert!(claimed_rows(&empty)?.is_empty());
        connection.close().await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_standalone_claim_blocks_multiple_active_sweeps() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        create_claim_tables(&mut connection).await?;
        let current = SweepId::new("current-sweep".to_owned())?;
        let other = SweepId::new("other-sweep".to_owned())?;
        sqlx::query("INSERT INTO inventory.sweeps(sweep_id,account) VALUES($1,$2)")
            .bind(current.as_str())
            .bind("123456789012")
            .execute(&mut connection)
            .await?;
        insert_work(&mut connection, &current, &scope("A")?).await?;
        insert_work(&mut connection, &other, &scope("B")?).await?;

        let rows = execute_claim(&mut connection, &current, 1).await?;
        let status = validation_row(&rows)?;
        assert!(!status.try_get::<bool, _>("authorized")?);
        assert_eq!(
            status.try_get::<Vec<String>, _>("active_sweeps")?,
            vec![current.as_str().to_owned(), other.as_str().to_owned()]
        );
        assert!(claimed_rows(&rows)?.is_empty());
        let generation: i64 =
            sqlx::query_scalar("SELECT generation FROM inventory.work_queue WHERE sweep_id=$1")
                .bind(current.as_str())
                .fetch_one(&mut connection)
                .await?;
        assert_eq!(generation, 0);
        connection.close().await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}

async fn create_claim_tables(connection: &mut PgConnection) -> TestResult {
    sqlx::query("CREATE SCHEMA inventory")
        .execute(&mut *connection)
        .await?;
    sqlx::query("CREATE TABLE inventory.sweeps(sweep_id text PRIMARY KEY,account text NOT NULL)")
        .execute(&mut *connection)
        .await?;
    sqlx::query(
        "CREATE TABLE inventory.work_queue (
            sweep_id text NOT NULL, scope_key bytea NOT NULL, token bytea,
            bindings bytea NOT NULL, context bytea NOT NULL, state bigint NOT NULL,
            generation bigint NOT NULL, authority_generation bigint NOT NULL,
            authority_complete bigint NOT NULL, lease_until bigint NOT NULL,
            last_complete bigint NOT NULL, early_start boolean NOT NULL DEFAULT false,
            PRIMARY KEY(sweep_id,scope_key))",
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "CREATE INDEX work_queue_active_account ON inventory.work_queue((substring(scope_key FROM 5 FOR 12)),sweep_id) WHERE state IN(0,1)",
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "CREATE INDEX work_queue_pending_order ON inventory.work_queue(sweep_id,last_complete,early_start DESC,scope_key) WHERE state<>2",
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}

async fn insert_work(
    connection: &mut PgConnection,
    sweep: &SweepId,
    scope: &ScopeKey,
) -> TestResult {
    sqlx::query("INSERT INTO inventory.work_queue(sweep_id,scope_key,token,bindings,context,state,generation,authority_generation,authority_complete,lease_until,last_complete) VALUES($1,$2,NULL,$3,'',0,0,0,0,0,-1)")
        .bind(sweep.as_str())
        .bind(encode_scope(scope)?)
        .bind(Vec::<u8>::new())
        .execute(&mut *connection)
        .await?;
    Ok(())
}

async fn execute_claim(
    connection: &mut PgConnection,
    sweep: &SweepId,
    limit: i64,
) -> TestResult<Vec<sqlx::postgres::PgRow>> {
    Ok(sqlx::query(STANDALONE_CLAIM)
        .bind(sweep.as_str())
        .bind(60_000_i64)
        .bind(limit)
        .fetch_all(&mut *connection)
        .await?)
}

fn validation_row(rows: &[sqlx::postgres::PgRow]) -> TestResult<&sqlx::postgres::PgRow> {
    for row in rows {
        if row.try_get::<bool, _>("is_validation")? {
            return Ok(row);
        }
    }
    Err("claim result omitted validation row".into())
}

fn claimed_rows(rows: &[sqlx::postgres::PgRow]) -> TestResult<Vec<&sqlx::postgres::PgRow>> {
    let mut claimed = Vec::with_capacity(rows.len());
    for row in rows {
        if !row.try_get::<bool, _>("is_validation")? {
            claimed.push(row);
        }
    }
    Ok(claimed)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn guarded_claim_sql_counts_ready_and_leased_at_both_batch_sizes() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        create_claim_tables(&mut connection).await?;
        sqlx::query("SET search_path TO inventory")
            .execute(&mut connection)
            .await?;
        let sweep = SweepId::new("fleet-depth".into())?;
        for operation in ["A", "B", "C"] {
            insert_work(&mut connection, &sweep, &scope(operation)?).await?;
        }
        for (statement, limit, expected) in [
            (super::super::CLAIM_WITH_DEPTH, 1_i64, 1),
            (super::super::CLAIM_BULK_WITH_DEPTH, 512, 2),
            (super::super::CLAIM_WITH_DEPTH, 1, 0),
        ] {
            let rows = sqlx::query(statement)
                .bind(sweep.as_str())
                .bind(60_000_i64)
                .bind(limit)
                .fetch_all(&mut connection)
                .await?;
            let depth = super::super::decode_depth(rows.first(), true)?;
            if rows.len() != expected || depth != (expected > 0).then_some(3) {
                return Err("unexpected guarded lease count or depth".into());
            }
        }
        connection.close().await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}
