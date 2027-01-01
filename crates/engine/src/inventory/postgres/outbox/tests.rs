use super::{ACK_BATCH, MAX_PROJECTION_ROWS};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::{Connection, PgConnection, Row};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn batch_ack_only_removes_matching_ordinary_revisions() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        let mut connection = PgConnection::connect(database.url()).await?;
        sqlx::raw_sql(
            "CREATE TEMP TABLE metadata(key text PRIMARY KEY,value bytea NOT NULL); \
             CREATE TEMP TABLE projection_outbox(resource_key bytea PRIMARY KEY,revision bigint NOT NULL,deleted boolean NOT NULL,full_rebuild boolean NOT NULL); \
             INSERT INTO projection_outbox VALUES(decode('01','hex'),11,false,false),(decode('02','hex'),12,false,false); \
             INSERT INTO metadata VALUES('projection_outbox_pending_count',convert_to('2','UTF8'))",
        )
        .execute(&mut connection)
        .await?;
        let mut tx = connection.begin().await?;
        let row = sqlx::query(ACK_BATCH)
            .bind(MAX_PROJECTION_ROWS)
            .bind(vec![vec![1_u8], vec![2_u8], vec![4_u8]])
            .bind(vec![11_i64, 999, 44])
            .fetch_one(&mut *tx)
            .await?;
        assert_eq!(row.try_get::<i64, _>("affected")?, 1);
        let pending: Vec<u8> = sqlx::query_scalar(
            "SELECT value FROM metadata WHERE key='projection_outbox_pending_count'",
        )
        .fetch_one(&mut *tx)
        .await?;
        assert_eq!(pending.as_slice(), b"1");
        let remaining_revision: i64 = sqlx::query_scalar(
            "SELECT revision FROM projection_outbox WHERE resource_key=decode('02','hex')",
        )
        .fetch_one(&mut *tx)
        .await?;
        assert_eq!(remaining_revision, 12);

        let next_row = sqlx::query(ACK_BATCH)
            .bind(MAX_PROJECTION_ROWS)
            .bind(vec![vec![1_u8], vec![2_u8], vec![2_u8]])
            .bind(vec![11_i64, 12, 12])
            .fetch_one(&mut *tx)
            .await?;
        assert_eq!(next_row.try_get::<i64, _>("affected")?, 1);
        let next_pending: Vec<u8> = sqlx::query_scalar(
            "SELECT value FROM metadata WHERE key='projection_outbox_pending_count'",
        )
        .fetch_one(&mut *tx)
        .await?;
        assert_eq!(next_pending.as_slice(), b"0");

        sqlx::query("INSERT INTO projection_outbox VALUES(decode('00','hex'),17,false,true)")
            .execute(&mut *tx)
            .await?;
        sqlx::query("UPDATE metadata SET value=convert_to('1','UTF8') WHERE key='projection_outbox_pending_count'")
            .execute(&mut *tx)
            .await?;
        let fetched_row = sqlx::query(ACK_BATCH)
            .bind(MAX_PROJECTION_ROWS)
            .bind(vec![vec![0_u8]])
            .bind(vec![17_i64])
            .fetch_one(&mut *tx)
            .await?;
        assert_eq!(fetched_row.try_get::<i64, _>("affected")?, 0);
        let marker_count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM projection_outbox WHERE full_rebuild")
                .fetch_one(&mut *tx)
                .await?;
        assert_eq!(marker_count, 1);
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
