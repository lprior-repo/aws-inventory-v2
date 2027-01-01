use super::*;

#[path = "../../../../tests/integration/verify_cloud_control/store.rs"]
pub(super) mod store;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[tokio::test]
async fn given_unknown_database_scheme_when_opened_then_rejected() -> TestResult {
    let error = Reader::connect("mysql://localhost/inventory")
        .await
        .err()
        .ok_or("expected an error")?;
    assert_eq!(
        error.to_string(),
        "Cloud Control database must be a PostgreSQL URL"
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_engine_inventory_when_reading_then_kind_is_filtered_and_writes_are_rejected()
-> TestResult {
    use crate::postgres::{TestDatabase, admin_url};
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        store::postgres(
            database.url(),
            &[
                store::resource("123456789012", "us-east-1", "AWS::SNS::Topic", "topic")?,
                store::resource("123456789012", "global", "AWS::S3::Bucket", "bucket")?,
            ],
        )
        .await?;
        let mut reader = Reader::connect(database.url()).await?;
        assert_eq!(
            reader
                .identities("AWS::SNS::Topic", "us-east-1", None)
                .await?,
            BTreeSet::from(["topic".to_owned()])
        );
        assert!(
            reader
                .identities("AWS::EC2::VPC", "us-east-1", None)
                .await?
                .is_empty()
        );
        let setting = sqlx::query_scalar::<_, String>("SHOW transaction_read_only")
            .fetch_one(&mut reader.connection)
            .await?;
        let error = sqlx::query("DELETE FROM inventory.resources WHERE kind = 'AWS::SNS::Topic'")
            .execute(&mut reader.connection)
            .await
            .err()
            .ok_or("expected a read-only write error")?;
        assert_eq!(
            error
                .as_database_error()
                .and_then(|item_error| item_error.code())
                .as_deref(),
            Some("25006")
        );
        reader.close().await?;
        assert_eq!(setting, "on");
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
async fn given_postgres_identity_bound_when_reading_then_exact_limit_passes_and_next_row_fails()
-> TestResult {
    use crate::postgres::{TestDatabase, admin_url};
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = async {
        store::postgres(database.url(), &[]).await?;
        let mut connection = PgConnection::connect(database.url()).await?;
        for (kind, region, limit) in [
            ("AWS::SNS::Topic", "us-east-1", 100_000_i32),
            ("AWS::S3::Bucket", "global", 100_001_i32),
        ] {
            sqlx::query(
                "INSERT INTO inventory.resources(account,region,kind,id,content_hash,first_seen,last_changed) \
                 SELECT '123456789012',$1,$2,id::text,decode(repeat('00',32),'hex'),1,1 \
                 FROM generate_series(1,$3) AS ids(id)",
            )
            .bind(region)
            .bind(kind)
            .bind(limit)
            .execute(&mut connection)
            .await?;
        }
        connection.close().await?;
        let mut reader = Reader::connect(database.url()).await?;
        let accepted = reader
            .identities("AWS::SNS::Topic", "us-east-1", None)
            .await;
        let rejected = reader
            .identities("AWS::S3::Bucket", "us-east-1", None)
            .await;
        reader.close().await?;
        let expected: BTreeSet<_> = (1..=100_000).map(|id| id.to_string()).collect();
        assert_eq!(accepted?, expected);
        let error = rejected.err().ok_or("expected a bound error")?;
        assert_eq!(
            error.to_string(),
            "Cloud Control inventory identity bound exceeded"
        );
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    let cleanup = database.finish().await;
    result?;
    cleanup?;
    Ok(())
}
