use super::{delete_kind_batch, push_literal, stage};
use crate::inventory::SweepId;
use inventory_core::inventory::AccountId;
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, PgConnection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn sql_literals_escape_quotes_and_backslashes_independent_of_session_settings() {
    let mut literal = String::new();
    push_literal(&mut literal, "kind\\'\n");
    assert_eq!(literal, "E'kind\\\\''\n'");
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn no_prior_account_resources_skip_recursive_retirement_staging() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        sqlx::raw_sql(
            "CREATE SCHEMA inventory; \
             SET search_path TO inventory, public; \
             CREATE TEMP TABLE resources(account text,region text,kind text,id text); \
             CREATE TEMP TABLE resource_scopes(account text,region text,kind text,id text,scope_key bytea)",
        )
        .execute(&mut connection)
        .await?;
        let mut tx = connection.begin().await?;
        let sweep = SweepId::new("fresh-account".to_owned())?;
        let roster = super::super::authorities::ValidatedCompletionRoster::for_sweep(&sweep);
        assert!(!stage(
            &mut tx,
            &sweep,
            &AccountId::parse("123456789012")?,
            &roster,
        )
        .await?);
        let empty_keys: bool = sqlx::query_scalar(
            "SELECT NOT EXISTS(SELECT 1 FROM inventory_retire_keys)",
        )
        .fetch_one(&mut *tx)
        .await?;
        let empty_sources: bool = sqlx::query_scalar(
            "SELECT NOT EXISTS(SELECT 1 FROM inventory_retire_sources)",
        )
        .fetch_one(&mut *tx)
        .await?;
        assert!(empty_keys && empty_sources);
        tx.rollback().await?;
        connection.close().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn kind_deletes_batch_in_one_sql_round_trip_and_preserve_kind_isolation() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        sqlx::raw_sql(
            "CREATE SCHEMA inventory; \
             CREATE TABLE inventory.resource_a(account text,region text,id text); \
             CREATE TABLE inventory.resource_b(account text,region text,id text); \
             CREATE TEMP TABLE inventory_retire_keys(account text,region text,kind text,id text); \
             INSERT INTO inventory.resource_a VALUES('123456789012','global','a'),('123456789012','global','keep-a'); \
             INSERT INTO inventory.resource_b VALUES('123456789012','global','b'),('123456789012','global','keep-b'); \
             INSERT INTO inventory_retire_keys VALUES \
               ('123456789012','global','aws::svc::A','a'), \
               ('123456789012','global','aws::svc::B','b')",
        )
        .execute(&mut connection)
        .await?;
        let mut tx = connection.begin().await?;
        delete_kind_batch(
            &mut tx,
            &[("aws::svc::A", "resource_a"), ("aws::svc::B", "resource_b")],
        )
        .await?;
        let remaining_a: Vec<String> =
            sqlx::query_scalar("SELECT id FROM inventory.resource_a ORDER BY id")
                .fetch_all(&mut *tx)
                .await?;
        let remaining_b: Vec<String> =
            sqlx::query_scalar("SELECT id FROM inventory.resource_b ORDER BY id")
                .fetch_all(&mut *tx)
                .await?;
        assert_eq!(remaining_a, vec!["keep-a".to_owned()]);
        assert_eq!(remaining_b, vec!["keep-b".to_owned()]);
        tx.rollback().await?;
        connection.close().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}
