use super::{delete_kind_batch, push_literal, stage};
use crate::inventory::SweepId;
use inventory_core::inventory::AccountId;
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, PgConnection, Postgres, Transaction};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
async fn create_completion_fixture_tables(connection: &mut PgConnection) -> TestResult {
    sqlx::raw_sql(
        "CREATE SCHEMA inventory; \
         SET search_path TO inventory, public; \
         CREATE TEMP TABLE resources(account text,region text,kind text,id text); \
         CREATE TEMP TABLE resource_scopes(account text,region text,kind text,id text,scope_key bytea,missing_complete bigint,observed_sweep text,completed_sweep text,work_scope_key bytea); \
         CREATE TEMP TABLE resource_parents(parent_account text,parent_region text,parent_kind text,parent_id text,child_account text,child_region text,child_kind text,child_id text,scope_key bytea); \
         CREATE TEMP TABLE inventory_complete_authorities(source bytea,complete boolean,prefix boolean); \
         CREATE TEMP TABLE resource_facets(account text,region text,kind text,id text,source_key bytea); \
         CREATE TEMP TABLE work_queue(sweep_id text,scope_key bytea); \
         CREATE TEMP TABLE edges(from_account text,from_region text,from_kind text,from_id text,to_account text,to_region text,to_kind text,to_id text)",
    )
    .execute(connection)
    .await?;
    Ok(())
}

async fn retire_key_ids(tx: &mut Transaction<'_, Postgres>) -> TestResult<Vec<String>> {
    let ids: Vec<String> =
        sqlx::query_scalar("SELECT id FROM inventory_retire_keys ORDER BY id")
            .fetch_all(&mut **tx)
            .await?;
    Ok(ids)
}

async fn surviving_ids(tx: &mut Transaction<'_, Postgres>) -> TestResult<Vec<String>> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM resources r WHERE NOT EXISTS(SELECT 1 FROM inventory_retire_keys d WHERE (d.account,d.region,d.kind,d.id)=(r.account,r.region,r.kind,r.id)) ORDER BY id",
    )
    .fetch_all(&mut **tx)
    .await?;
    Ok(ids)
}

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

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cycle_unsighted_pair_both_deleted() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        create_completion_fixture_tables(&mut connection).await?;
        sqlx::raw_sql(
            "INSERT INTO resources VALUES \
               ('123456789012','global','aws::svc::Test','cycle-a'), \
               ('123456789012','global','aws::svc::Test','cycle-b'); \
             INSERT INTO resource_scopes VALUES \
               ('123456789012','global','aws::svc::Test','cycle-a','\\x01'::bytea,2,'old-sweep','old-sweep','\\x01'::bytea), \
               ('123456789012','global','aws::svc::Test','cycle-b','\\x02'::bytea,2,'old-sweep','old-sweep','\\x02'::bytea); \
             INSERT INTO resource_parents VALUES \
               ('123456789012','global','aws::svc::Test','cycle-a','123456789012','global','aws::svc::Test','cycle-b','\\x02'::bytea), \
               ('123456789012','global','aws::svc::Test','cycle-b','123456789012','global','aws::svc::Test','cycle-a','\\x01'::bytea); \
             INSERT INTO inventory_complete_authorities VALUES ('\\x01'::bytea,true,true),('\\x02'::bytea,true,true)",
        )
        .execute(&mut connection)
        .await?;
        let mut tx = connection.begin().await?;
        let sweep = SweepId::new("new-sweep".to_owned())?;
        let roster = super::super::authorities::ValidatedCompletionRoster::for_sweep(&sweep);
        assert!(stage(
            &mut tx,
            &sweep,
            &AccountId::parse("123456789012")?,
            &roster,
        )
        .await?);
        assert_eq!(retire_key_ids(&mut tx).await?, vec!["cycle-a".to_owned(), "cycle-b".to_owned()]);
        assert_eq!(surviving_ids(&mut tx).await?, Vec::<String>::new());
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
async fn child_with_one_live_parent_survives() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        create_completion_fixture_tables(&mut connection).await?;
        sqlx::raw_sql(
            "INSERT INTO resources VALUES \
               ('123456789012','global','aws::svc::Test','gone'), \
               ('123456789012','global','aws::svc::Test','live'), \
               ('123456789012','global','aws::svc::Test','child'); \
             INSERT INTO resource_scopes VALUES \
               ('123456789012','global','aws::svc::Test','gone','\\x01'::bytea,2,'old-sweep','old-sweep','\\x01'::bytea), \
               ('123456789012','global','aws::svc::Test','live','\\x02'::bytea,0,'new-sweep','new-sweep','\\x02'::bytea), \
               ('123456789012','global','aws::svc::Test','child','\\x03'::bytea,0,'old-sweep','old-sweep','\\x03'::bytea); \
             INSERT INTO resource_parents VALUES \
               ('123456789012','global','aws::svc::Test','gone','123456789012','global','aws::svc::Test','child','\\x03'::bytea), \
               ('123456789012','global','aws::svc::Test','live','123456789012','global','aws::svc::Test','child','\\x03'::bytea); \
             INSERT INTO inventory_complete_authorities VALUES ('\\x01'::bytea,true,true),('\\x02'::bytea,true,true),('\\x03'::bytea,true,true)",
        )
        .execute(&mut connection)
        .await?;
        let mut tx = connection.begin().await?;
        let sweep = SweepId::new("new-sweep".to_owned())?;
        let roster = super::super::authorities::ValidatedCompletionRoster::for_sweep(&sweep);
        assert!(stage(
            &mut tx,
            &sweep,
            &AccountId::parse("123456789012")?,
            &roster,
        )
        .await?);
        assert_eq!(retire_key_ids(&mut tx).await?, vec!["gone".to_owned()]);
        assert_eq!(surviving_ids(&mut tx).await?, vec!["child".to_owned(), "live".to_owned()]);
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
async fn child_with_every_parent_gone_deleted() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        create_completion_fixture_tables(&mut connection).await?;
        sqlx::raw_sql(
            "INSERT INTO resources VALUES \
               ('123456789012','global','aws::svc::Test','gone-1'), \
               ('123456789012','global','aws::svc::Test','gone-2'), \
               ('123456789012','global','aws::svc::Test','child'); \
             INSERT INTO resource_scopes VALUES \
               ('123456789012','global','aws::svc::Test','gone-1','\\x01'::bytea,2,'old-sweep','old-sweep','\\x01'::bytea), \
               ('123456789012','global','aws::svc::Test','gone-2','\\x02'::bytea,2,'old-sweep','old-sweep','\\x02'::bytea), \
               ('123456789012','global','aws::svc::Test','child','\\x03'::bytea,0,'old-sweep','old-sweep','\\x03'::bytea); \
             INSERT INTO resource_parents VALUES \
               ('123456789012','global','aws::svc::Test','gone-1','123456789012','global','aws::svc::Test','child','\\x03'::bytea), \
               ('123456789012','global','aws::svc::Test','gone-2','123456789012','global','aws::svc::Test','child','\\x03'::bytea); \
             INSERT INTO inventory_complete_authorities VALUES ('\\x01'::bytea,true,true),('\\x02'::bytea,true,true),('\\x03'::bytea,true,true)",
        )
        .execute(&mut connection)
        .await?;
        let mut tx = connection.begin().await?;
        let sweep = SweepId::new("new-sweep".to_owned())?;
        let roster = super::super::authorities::ValidatedCompletionRoster::for_sweep(&sweep);
        assert!(stage(
            &mut tx,
            &sweep,
            &AccountId::parse("123456789012")?,
            &roster,
        )
        .await?);
        assert_eq!(retire_key_ids(&mut tx).await?, vec!["child".to_owned(), "gone-1".to_owned(), "gone-2".to_owned()]);
        assert_eq!(surviving_ids(&mut tx).await?, Vec::<String>::new());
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
