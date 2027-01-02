mod batching;

use crate::postgres_support::catalog;

use super::*;
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig};
use inventory_harness::postgres::{TestDatabase, admin_url};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[test]
fn bounded_record_visit_future_preserves_send_callbacks() {
    fn require_send<F: Send>(future: F) -> F {
        future
    }
    fn assert_send(snapshot: &mut Snapshot, bounds: &RecordVisitBounds) {
        let _future =
            require_send(snapshot.visit_records_bounded(1, bounds, |_| Ok::<(), StoreError>(())));
    }
    let _ = assert_send;
}

#[test]
fn compact_row_budget_includes_identity_name_and_tag_utf8_bytes() -> TestResult {
    let key = resource_key(["111111111111", "us-east-1", "AWS::S3::Bucket", "bücket"])?;
    let tags = [ResourceTag {
        key: "é".into(),
        value: "雪".into(),
    }];
    let identity_bytes = 12 + 9 + "AWS::S3::Bucket".len() + "bücket".len();
    let base = size_of::<ResourceRow>() + identity_bytes;
    assert_eq!(row_payload_bytes(&key, None, &[]), base);
    assert_eq!(row_payload_bytes(&key, Some("雪"), &[]), base + 3);
    assert_eq!(
        row_payload_bytes(&key, Some("雪"), &tags),
        base + size_of::<ResourceTag>() + 8
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_reports_omitted_scope_from_latest_sweep_with_original_observation_age()
-> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES
        ('z-complete','111111111111',100),('m-failed','111111111111',200),
        ('a-omitted','111111111111',300),('another','222222222222',400)",
    )
    .execute(&writer)
    .await?;

    fn key(account: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        for (length, name) in [
            (12_u32, account),
            (9, "us-east-1"),
            (3, "ec2"),
            (19, "DescribeRouteTables"),
        ] {
            bytes.extend(length.to_be_bytes());
            bytes.extend(name.as_bytes());
        }
        bytes.push(0);
        bytes
    }

    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES
        ('z-complete',$1,'complete',110),('m-failed',$1,'failed',210),
        ('a-omitted',$1,'unobserved',110),('another',$2,'complete',420)",
    )
    .bind(key("111111111111"))
    .bind(key("222222222222"))
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let report = snapshot.scope_freshness(500, 1).await?;
    assert_eq!(report.total_scopes, 2);
    assert_eq!(report.counts.complete, 1);
    assert_eq!(report.counts.failed, 0);
    assert_eq!(report.counts.unobserved, 1);
    let scope = report.scopes.first().ok_or("missing omitted scope")?;
    assert_eq!(scope.account, "111111111111");
    assert_eq!(scope.sweep_id, "a-omitted");
    assert_eq!(scope.observed_at_ms, 110);
    assert_eq!(scope.last_complete_at_ms, Some(110));
    assert_eq!(scope.age_ms, 390);
    snapshot.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_separates_unfinished_work_from_observed_history() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    let key = |account: &str, operation: &str| -> TestResult<Vec<u8>> {
        let mut bytes = Vec::new();
        for value in [account, "us-east-1", "ec2", operation] {
            bytes.extend(u32::try_from(value.len())?.to_be_bytes());
            bytes.extend(value.as_bytes());
        }
        bytes.push(0);
        Ok(bytes)
    };
    let observed = key("111111111111", "DescribeVpcs")?;
    let never_observed = key("111111111111", "DescribeSubnets")?;
    let other_account = key("222222222222", "DescribeVpcs")?;
    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES
        ('old','111111111111',100),('current','111111111111',200)",
    )
    .execute(&writer)
    .await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at)
        VALUES ('old',$1,'complete',110),('old',$2,'complete',120)",
    )
    .bind(&observed)
    .bind(key("111111111111", "DescribeRouteTables")?)
    .execute(&writer)
    .await?;
    sqlx::query(
        "INSERT INTO inventory.work_queue(sweep_id,scope_key,bindings,state,generation,lease_until)
        VALUES ('old',$1,''::bytea,2,0,0),('current',$1,''::bytea,0,0,0),
        ('current',$2,''::bytea,1,1,400),('pre-manifest',$3,''::bytea,0,0,0)",
    )
    .bind(&observed)
    .bind(&never_observed)
    .bind(&other_account)
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut before = reader.snapshot().await?;
    let query = ScopeFreshnessQuery {
        search: "describevpcs".to_owned(),
        ..ScopeFreshnessQuery::default()
    };
    let initial = before.scope_coverage(500, 1, &query).await?;
    assert_eq!(
        initial.pending_work,
        PendingScopeCounts {
            queued: 2,
            leased: 1
        }
    );
    assert_eq!(initial.observation_history.total_scopes, 2);
    assert_eq!(initial.observation_history.counts.complete, 2);
    assert_eq!(initial.observation_history.matching_scopes, 1);
    let row = initial
        .observation_history
        .scopes
        .first()
        .ok_or("missing history")?;
    assert_eq!((row.sweep_id.as_str(), row.observed_at_ms), ("old", 110));
    assert_eq!(row.age_ms, 390);

    let mut settle = writer.begin().await?;
    sqlx::query(
        "UPDATE inventory.work_queue SET state=2 WHERE sweep_id='current' AND scope_key=$1",
    )
    .bind(&never_observed)
    .execute(&mut *settle)
    .await?;
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at)
        VALUES ('current',$1,'inaccessible',220)",
    )
    .bind(&never_observed)
    .execute(&mut *settle)
    .await?;
    settle.commit().await?;
    assert_eq!(before.scope_coverage(500, 1, &query).await?, initial);
    before.finish().await?;
    let mut after = reader.snapshot().await?;
    let fresh = after.scope_coverage(500, 1, &query).await?;
    assert_eq!(
        fresh.pending_work,
        PendingScopeCounts {
            queued: 2,
            leased: 0
        }
    );
    assert_eq!(fresh.observation_history.total_scopes, 3);
    assert_eq!(fresh.observation_history.counts.inaccessible, 1);
    assert_eq!(
        fresh.observation_history.scopes,
        initial.observation_history.scopes
    );
    after.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_freshness_reports_a_tied_failure_over_a_complete_without_retained_order()
-> TestResult {
    use inventory_core::inventory::{
        AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
    };
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES
        ('a-failed','111111111111',1),('z-complete','111111111111',2)",
    )
    .execute(&writer)
    .await?;
    let mut key = Vec::new();
    for field in ["111111111111", "us-east-1", "ec2", "DescribeTied"] {
        key.extend(u32::try_from(field.len())?.to_be_bytes());
        key.extend(field.as_bytes());
    }
    key.push(0);
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at) VALUES
        ('z-complete',$1,'complete',100),('a-failed',$1,'failed',100)",
    )
    .bind(&key)
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let report = snapshot.scope_freshness(500, 1).await?;
    assert_eq!(report.total_scopes, 1);
    assert_eq!(report.counts.failed, 1);
    assert_eq!(report.counts.complete, 0);
    let scope = report.scopes.first().ok_or("missing freshness scope")?;
    assert_eq!(scope.sweep_id.as_str(), "a-failed");
    assert_eq!(scope.outcome, ScopeOutcome::Failed);
    let latest = snapshot
        .latest_scope_observation(&ScopeKey::new(
            AccountId::parse("111111111111")?,
            Region::parse("us-east-1")?,
            ServiceId::parse("ec2")?,
            OperationId::parse("DescribeTied")?,
            None,
        )?)
        .await?
        .ok_or("missing latest observation")?;
    assert_eq!(latest.outcome, ScopeOutcome::Failed);
    assert_eq!(latest.sweep_id.as_str(), "a-failed");
    snapshot.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

pub(super) async fn database() -> TestResult<TestDatabase> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let (registry, _) = catalog::registry(1, None)?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    store.close().await;
    Ok(database)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_reader_pool_when_all_connections_are_used_then_settings_and_writes_are_read_only()
-> TestResult {
    let database = database().await?;
    let reader = Database::open(database.url()).await?;
    let mut connections = Vec::with_capacity(4);
    for _ in 0..4 {
        let mut connection = reader.pool.acquire().await?;
        let settings: (String, String) = sqlx::query_as("SELECT current_setting('search_path'),current_setting('default_transaction_read_only')")
            .fetch_one(&mut *connection).await?;
        assert_eq!(settings, ("inventory".to_owned(), "on".to_owned()));
        connections.push(connection);
    }
    let connection = connections.first_mut().ok_or("missing reader connection")?;
    let error = sqlx::query(
        "INSERT INTO inventory.metadata(key,value) VALUES('reader-write',decode('00','hex'))",
    )
    .execute(&mut **connection)
    .await
    .err()
    .ok_or("expected read-only error")?;
    let resolved_error = error.as_database_error().ok_or("expected database error")?;
    assert_eq!(resolved_error.code().as_deref(), Some("25006"));
    drop(connections);
    let mut snapshot = reader.snapshot().await?;
    let settings: (String, String) = sqlx::query_as(
        "SELECT current_setting('transaction_isolation'),current_setting('transaction_read_only')",
    )
    .fetch_one(&mut *snapshot.tx)
    .await?;
    assert_eq!(settings, ("repeatable read".to_owned(), "on".to_owned()));
    snapshot.finish().await?;
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_incompatible_schema_when_opening_reader_then_version_fails_closed()
-> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='schema_version'")
        .bind(b"999".as_slice())
        .execute(&writer)
        .await?;
    let error = Database::open(database.url())
        .await
        .err()
        .ok_or("expected version error")?;
    assert_eq!(
        error.to_string(),
        "unsupported PostgreSQL inventory schema; expected 14"
    );
    sqlx::query("DELETE FROM inventory.metadata WHERE key='schema_version'")
        .execute(&writer)
        .await?;
    let next_error = Database::open(database.url())
        .await
        .err()
        .ok_or("expected absent version error")?;
    assert_eq!(
        next_error.to_string(),
        "unsupported PostgreSQL inventory schema; expected 14"
    );
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
async fn postgres_given_unparseable_connection_url_when_opening_reader_then_password_is_not_exposed()
-> TestResult {
    let target = "postgres://reader:secret-password@localhost:not-a-port/inventory";
    let error = super::Database::open(target)
        .await
        .err()
        .ok_or("expected connection error")?;
    assert_eq!(error.to_string(), "PostgreSQL connection failed");
    assert_eq!(format!("{error:?}"), "PostgresConnect");
    Ok(())
}

#[tokio::test]
async fn postgres_given_closed_port_when_opening_reader_then_password_is_not_exposed() -> TestResult
{
    let socket = tokio::net::TcpSocket::new_v4()?;
    socket.bind("127.0.0.1:0".parse()?)?;
    let port = socket.local_addr()?.port();
    let target = format!("postgres://reader:secret-password@127.0.0.1:{port}/inventory");
    let error = super::Database::open(&target)
        .await
        .err()
        .ok_or("expected connection error")?;
    assert_eq!(error.to_string(), "PostgreSQL connection failed");
    assert_eq!(format!("{error:?}"), "PostgresConnect");
    assert!(!error.to_string().contains("secret-password"));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_mixed_case_schemes_when_opening_then_dispatch_uses_postgres() -> TestResult
{
    let database = database().await?;
    let (_, authority) = database
        .url()
        .split_once("://")
        .ok_or("missing URL scheme")?;
    for scheme in ["postgres", "postgresql", "POSTGRES", "PoStGrEsQl"] {
        let reader = super::Database::open(&format!("{scheme}://{authority}")).await?;
        let mut snapshot = reader.snapshot().await?;
        assert_eq!(snapshot.counts().await?, DatabaseCounts::default());
        snapshot.finish().await?;
        assert!(crate::model::is_postgres_url(&format!(
            "{scheme}://{authority}"
        )));
    }
    assert!(!crate::model::is_postgres_url("inventory.db"));
    assert!(!crate::model::is_postgres_url("postgres-not-a-url.db"));
    assert!(!crate::model::is_postgres_url(
        "mysql://localhost/inventory"
    ));
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_absent_inventory_schema_when_opening_then_schema_diagnostic_is_redacted()
-> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let connection = PgPool::connect(database.url()).await?;
    let value: i32 = sqlx::query_scalar("SELECT 1")
        .fetch_one(&connection)
        .await?;
    assert_eq!(value, 1);
    let error = sqlx::query("SELECT value FROM inventory.metadata WHERE key='schema_version'")
        .fetch_optional(&connection)
        .await
        .err()
        .ok_or("expected missing metadata table")?;
    assert_eq!(
        error
            .as_database_error()
            .and_then(|item_error| item_error.code())
            .as_deref(),
        Some("42P01")
    );
    connection.close().await;
    probes::capture_pool();
    let result = super::Database::open(database.url()).await;
    let pool = probes::take_pool().ok_or("expected the production reader pool")?;
    assert!(
        pool.is_closed(),
        "metadata failure must close its reader pool"
    );
    let next_error = result
        .err()
        .ok_or("expected missing inventory schema to fail")?;
    assert_eq!(
        next_error.to_string(),
        "PostgreSQL inventory schema is missing"
    );
    assert_eq!(format!("{next_error:?}"), "PostgresSchema");
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_four_reader_leases_when_acquiring_a_fifth_then_it_waits_for_capacity()
-> TestResult {
    let database = database().await?;
    let reader = Database::open(database.url()).await?;
    assert_eq!(reader.pool.options().get_max_connections(), 4);
    let mut leases = Vec::with_capacity(4);
    for _ in 0..4 {
        leases.push(reader.pool.acquire().await?);
    }
    let _: tokio::time::error::Elapsed =
        tokio::time::timeout(std::time::Duration::from_millis(100), reader.pool.acquire())
            .await
            .err()
            .ok_or("expected a fifth lease to wait for capacity")?;
    drop(leases);
    let mut lease = reader.pool.acquire().await?;
    let value: i32 = sqlx::query_scalar("SELECT 1")
        .fetch_one(&mut *lease)
        .await?;
    assert_eq!(value, 1);
    drop(lease);
    reader.pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_missing_database_when_opening_then_database_diagnostic_is_redacted()
-> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let target = database.url().to_owned();
    database.finish().await?;
    let direct_error = PgPool::connect(&target)
        .await
        .err()
        .ok_or("expected absent database")?;
    assert_eq!(
        direct_error
            .as_database_error()
            .and_then(|error| error.code())
            .as_deref(),
        Some("3D000")
    );
    let error = super::Database::open(&target)
        .await
        .err()
        .ok_or("expected database error")?;
    assert_eq!(error.to_string(), "PostgreSQL database does not exist");
    assert_eq!(format!("{error:?}"), "PostgresDatabase");
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_given_non_login_role_when_opening_then_authentication_diagnostic_is_redacted()
-> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let administrator = PgPool::connect(database.url()).await?;
    let role = SqlName::parse(&format!("{}_role", database.name()))?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE ROLE {} NOLOGIN PASSWORD 'never-display-this-password'",
        role.as_str()
    )))
    .execute(&administrator)
    .await?;
    let target = inventory_harness::postgres::url_with_credentials(
        database.url(),
        role.as_str(),
        "never-display-this-password",
    )?;
    let direct_result = PgPool::connect(&target).await;
    let result = super::Database::open(&target).await;
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP ROLE {}", role.as_str())))
        .execute(&administrator)
        .await?;
    administrator.close().await;
    database.finish().await?;
    let direct_error = direct_result.err().ok_or("expected authentication error")?;
    assert_eq!(
        direct_error
            .as_database_error()
            .and_then(|error| error.code())
            .as_deref(),
        Some("28000")
    );
    let error = result.err().ok_or("expected authentication diagnostic")?;
    assert_eq!(error.to_string(), "PostgreSQL authentication failed");
    assert_eq!(format!("{error:?}"), "PostgresAuthentication");
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_limits_operator_hints_to_recognized_latest_observations() -> TestResult {
    use crate::model::ScopeIssue;
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query("INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES ('a','111111111111',1),('b','111111111111',2)")
        .execute(&writer).await?;
    let cases = [
        (
            "failed",
            "scope-failure:v1:service_error",
            Some(ScopeIssue::ServiceError),
        ),
        (
            "failed",
            "scope-failure:v1:not_found",
            Some(ScopeIssue::NotFound),
        ),
        ("failed", "scope-failure:v1:not_found:secret-detail", None),
        ("complete", "scope-failure:v1:service_error", None),
        (
            "failed",
            "transport: API executor error: API execution budget exhausted: transient: AWS service failure: Retryable (InternalFailure)",
            Some(ScopeIssue::ServiceError),
        ),
        (
            "failed",
            "other: API executor error: permanent API failure: HTTP 404 Not Found: secret-detail",
            Some(ScopeIssue::NotFound),
        ),
        (
            "failed",
            "other: API executor error: permanent API failure: HTTP 404 Not Found",
            Some(ScopeIssue::NotFound),
        ),
        (
            "failed",
            "throttled: secret-detail",
            Some(ScopeIssue::Throttled),
        ),
        (
            "failed",
            "transport: API executor error: API execution budget exhausted: attempt timeout",
            Some(ScopeIssue::Timeout),
        ),
        (
            "failed",
            "transport: API executor error: API attempt timed out",
            Some(ScopeIssue::Timeout),
        ),
        (
            "inaccessible",
            "denied: secret-detail",
            Some(ScopeIssue::AccessDenied),
        ),
        (
            "unobserved",
            "AWS service has no reviewed endpoint in this Region",
            Some(ScopeIssue::NoEndpoint),
        ),
        (
            "unobserved",
            inventory_engine::inventory::WorkSpec::REGION_UNAVAILABLE_DETAIL,
            Some(ScopeIssue::NoEndpoint),
        ),
        (
            "unobserved",
            "The system resolver returned no address for the AWS service endpoint",
            Some(ScopeIssue::Dns),
        ),
        (
            "unobserved",
            "Skipped after an earlier lookup returned no address for this AWS service endpoint",
            Some(ScopeIssue::Dns),
        ),
        ("complete", "throttled: secret-detail", None),
        ("failed", "secret-detail: throttled: secret-detail", None),
        ("inaccessible", "setup: secret-detail", None),
        ("failed", "", None),
    ];
    for (index, (outcome, detail, _)) in cases.iter().enumerate() {
        let mut key = Vec::new();
        let operation = format!("DescribeItems{index}");
        for field in ["111111111111", "us-east-1", "ec2", &operation] {
            key.extend(u32::try_from(field.len())?.to_be_bytes());
            key.extend(field.as_bytes());
        }
        key.push(0);
        sqlx::query(
            "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail)
            VALUES ('a',$1,'failed',10,'throttled: previous'),('b',$1,$2,$3,nullif($4,''))",
        )
        .bind(key)
        .bind(outcome)
        .bind(20 + i64::try_from(index)?)
        .bind(detail)
        .execute(&writer)
        .await?;
    }
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let report = snapshot.scope_freshness(100, cases.len()).await?;
    assert_eq!(report.scopes.len(), cases.len());
    assert_eq!(report.issue_counts.skipped_regions, 2);
    for (scope, (_, _, expected)) in report.scopes.iter().zip(cases) {
        assert_eq!(scope.sweep_id, "b");
        assert_eq!(scope.issue, expected, "{}", scope.operation);
        let wire = serde_json::to_value(scope)?;
        assert!(wire.get("issue").is_none());
        assert!(!wire.to_string().contains("secret-detail"));
    }
    snapshot.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_roundtrips_only_allowlisted_scope_failure_reasons_and_legacy_details()
-> TestResult {
    use crate::model::{ScopeFailureReason, ScopeProviderCode};

    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query("INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES ('failures','111111111111',1)")
        .execute(&writer).await?;
    let cases = [
        (
            "inaccessible",
            "scope-failure:v1:disabled:OptInRequired",
            Some(ScopeFailureReason::ConfirmedDisabled),
            Some(ScopeProviderCode::OptInRequired),
        ),
        (
            "inaccessible",
            "scope-failure:v1:denied:AccessDeniedException",
            Some(ScopeFailureReason::Denied),
            Some(ScopeProviderCode::AccessDeniedException),
        ),
        (
            "inaccessible",
            "scope-failure:v1:prerequisite",
            Some(ScopeFailureReason::Prerequisite),
            None,
        ),
        (
            "inaccessible",
            "denied: API executor error: access denied: AWS service failure: Fatal (OptInRequired): secret-value",
            Some(ScopeFailureReason::ConfirmedDisabled),
            Some(ScopeProviderCode::OptInRequired),
        ),
        (
            "inaccessible",
            "denied: API executor error: access denied: AWS service failure: AccessDenied (AccessDenied): secret-value",
            Some(ScopeFailureReason::Denied),
            Some(ScopeProviderCode::AccessDenied),
        ),
        (
            "inaccessible",
            "setup: API executor error: service prerequisite not met: secret-value",
            Some(ScopeFailureReason::Prerequisite),
            None,
        ),
        (
            "partial",
            "scope-failure:v1:absent",
            Some(ScopeFailureReason::Absent),
            None,
        ),
        (
            "failed",
            "scope-failure:v1:denied:OptInRequired",
            Some(ScopeFailureReason::Unknown),
            None,
        ),
        (
            "failed",
            "other: API executor error: permanent API failure: provider text (OptInRequired)",
            Some(ScopeFailureReason::Unknown),
            None,
        ),
        (
            "failed",
            "other: AWS service failure: Fatal (UnknownCode): provider message (OptInRequired)",
            Some(ScopeFailureReason::Unknown),
            None,
        ),
        (
            "failed",
            "other: AWS service failure: Fatal (UnknownCode): provider message (AccessDenied)",
            Some(ScopeFailureReason::Unknown),
            None,
        ),
        (
            "failed",
            "scope-failure:v1:throttled",
            Some(ScopeFailureReason::Throttled),
            None,
        ),
        (
            "failed",
            "scope-failure:v1:timeout",
            Some(ScopeFailureReason::Timeout),
            None,
        ),
        (
            "failed",
            "scope-failure:v1:transport",
            Some(ScopeFailureReason::Transport),
            None,
        ),
        (
            "failed",
            "scope-failure:v1:decode",
            Some(ScopeFailureReason::Decode),
            None,
        ),
        (
            "failed",
            "scope-failure:v1:input_shape:ValidationException",
            Some(ScopeFailureReason::InputShape),
            Some(ScopeProviderCode::ValidationException),
        ),
        (
            "failed",
            "scope-failure:v1:unknown",
            Some(ScopeFailureReason::Unknown),
            None,
        ),
        (
            "failed",
            "other: API executor error: permanent API failure: secret-value",
            Some(ScopeFailureReason::Unknown),
            None,
        ),
        (
            "failed",
            "other: AWS service failure: Fatal (OptInRequired): secret-value",
            Some(ScopeFailureReason::ConfirmedDisabled),
            Some(ScopeProviderCode::OptInRequired),
        ),
        (
            "failed",
            "scope-failure:v1:disabled:UnreviewedProviderCode",
            Some(ScopeFailureReason::Unknown),
            None,
        ),
    ];
    for (index, (outcome, detail, _, _)) in cases.iter().enumerate() {
        let mut key = Vec::new();
        let operation = format!("DescribeFailure{index}");
        for field in ["111111111111", "us-east-1", "ec2", &operation] {
            key.extend(u32::try_from(field.len())?.to_be_bytes());
            key.extend(field.as_bytes());
        }
        key.push(0);
        sqlx::query(
            "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail)
            VALUES ('failures',$1,$2,$3,$4)",
        )
        .bind(key)
        .bind(outcome)
        .bind(10 + i64::try_from(index)?)
        .bind(detail)
        .execute(&writer)
        .await?;
    }
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let report = snapshot.scope_freshness(100, cases.len()).await?;
    assert_eq!(report.scopes.len(), cases.len());
    assert_eq!(report.issue_counts.access_denied, 2);
    assert_eq!(report.issue_counts.setup_required, 2);
    for (scope, (_, _, expected_reason, expected_code)) in report.scopes.iter().zip(cases) {
        assert_eq!(scope.failure_reason, expected_reason, "{}", scope.operation);
        assert_eq!(scope.provider_code, expected_code, "{}", scope.operation);
        let wire = serde_json::to_value(scope)?;
        assert!(wire.get("issue").is_none());
        assert!(!wire.to_string().contains("secret-value"));
        assert!(!wire.to_string().contains("UnreviewedProviderCode"));
    }
    snapshot.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_filters_excluded_and_dns_failures_by_latest_canonical_details() -> TestResult {
    use crate::model::{ScopeFreshnessQuery, ScopeIssue, ScopeIssueCounts, ScopeOutcomeSelection};
    use inventory_engine::inventory::WorkSpec;

    const CACHED_DNS: &str =
        "Skipped after an earlier lookup returned no address for this AWS service endpoint";
    let direct_dns = inventory_engine::limiter::ApiError::EndpointAbsent.to_string();
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES
        ('old','111111111111',1),('new','111111111111',2)",
    )
    .execute(&writer)
    .await?;

    fn key(operation: &str) -> TestResult<Vec<u8>> {
        let mut bytes = Vec::new();
        for field in ["111111111111", "us-east-1", "ec2", operation] {
            bytes.extend(u32::try_from(field.len())?.to_be_bytes());
            bytes.extend(field.as_bytes());
        }
        bytes.push(0);
        Ok(bytes)
    }

    let cases = [
        (
            "ExcludedEndpoint",
            "new",
            "unobserved",
            WorkSpec::REGION_UNAVAILABLE_DETAIL,
            10_i64,
        ),
        ("DirectDns", "new", "unobserved", direct_dns.as_str(), 20),
        ("CachedDns", "new", "unobserved", CACHED_DNS, 30),
        (
            "UnknownDetail",
            "new",
            "unobserved",
            "unknown private-sentinel DNS detail",
            40,
        ),
        (
            "DnsPrefix",
            "new",
            "unobserved",
            "The system resolver returned no address for the AWS service endpoint: suffix",
            50,
        ),
        ("DnsWrongOutcome", "new", "failed", direct_dns.as_str(), 60),
        (
            "ExcludedWrongOutcome",
            "new",
            "complete",
            WorkSpec::REGION_UNAVAILABLE_DETAIL,
            70,
        ),
        (
            "OverrideExcluded",
            "old",
            "unobserved",
            WorkSpec::REGION_UNAVAILABLE_DETAIL,
            80,
        ),
        ("OverrideDns", "old", "unobserved", direct_dns.as_str(), 90),
        ("DnsTarget", "new", "unobserved", CACHED_DNS, 100),
        ("DnsOther", "new", "unobserved", "scope-failure:v1:dns", 110),
        (
            "EndpointSuffix",
            "new",
            "unobserved",
            "AWS service has no reviewed endpoint in this Region: suffix",
            120,
        ),
        (
            "Setup",
            "new",
            "inaccessible",
            "scope-failure:v1:prerequisite",
            130,
        ),
        (
            "Denied",
            "new",
            "inaccessible",
            "scope-failure:v1:denied",
            140,
        ),
        (
            "DeniedCode",
            "new",
            "inaccessible",
            "scope-failure:v1:denied:AccessDeniedException",
            150,
        ),
        (
            "Other",
            "new",
            "inaccessible",
            "unknown private-sentinel",
            160,
        ),
        (
            "MismatchedCode",
            "new",
            "inaccessible",
            "scope-failure:v1:denied:OptInRequired",
            170,
        ),
        (
            "SetupWrongOutcome",
            "new",
            "partial",
            "scope-failure:v1:prerequisite",
            180,
        ),
        (
            "DeniedWrongOutcome",
            "new",
            "failed",
            "scope-failure:v1:denied",
            190,
        ),
    ];
    for (operation, sweep, outcome, detail, observed_at) in cases {
        sqlx::query(
            "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail)
            VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(sweep)
        .bind(key(operation)?)
        .bind(outcome)
        .bind(observed_at)
        .bind(detail)
        .execute(&writer)
        .await?;
    }
    sqlx::query(
        "INSERT INTO inventory.scope_outcomes(sweep_id,scope_key,outcome,observed_at,detail)
        VALUES ('new',$1,'complete',81,NULL),('new',$2,'unobserved',91,'unknown later detail'),
        ('old',$3,'complete',95,NULL),('old',$4,'inaccessible',135,'scope-failure:v1:denied')",
    )
    .bind(key("OverrideExcluded")?)
    .bind(key("OverrideDns")?)
    .bind(key("DnsTarget")?)
    .bind(key("Other")?)
    .execute(&writer)
    .await?;

    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let all = snapshot.scope_freshness(500, cases.len()).await?;
    assert_eq!(
        all.issue_counts,
        ScopeIssueCounts {
            skipped_regions: 1,
            dns_failures: 4,
            setup_required: 1,
            access_denied: 2,
        }
    );
    let excluded = snapshot
        .scope_freshness_matching(
            500,
            20,
            &ScopeFreshnessQuery {
                outcomes: ScopeOutcomeSelection::Excluded,
                search: String::new(),
            },
        )
        .await?;
    assert_eq!(excluded.matching_scopes, 1);
    let [only] = excluded.scopes.as_slice() else {
        return Err("expected exactly one excluded check".into());
    };
    assert_eq!(only.operation, "ExcludedEndpoint");
    assert_eq!(only.issue, Some(ScopeIssue::NoEndpoint));
    assert_eq!(excluded.counts, all.counts);
    assert_eq!(excluded.total_scopes, all.total_scopes);

    let dns = snapshot
        .scope_freshness_matching(
            500,
            20,
            &ScopeFreshnessQuery {
                outcomes: ScopeOutcomeSelection::DnsFailure,
                search: String::new(),
            },
        )
        .await?;
    let dns_names: Vec<_> = dns
        .scopes
        .iter()
        .map(|scope| scope.operation.as_str())
        .collect();
    assert_eq!(dns.matching_scopes, 4);
    assert_eq!(
        dns_names,
        ["DirectDns", "CachedDns", "DnsTarget", "DnsOther"]
    );
    assert!(
        dns.scopes
            .iter()
            .all(|scope| scope.issue == Some(ScopeIssue::Dns))
    );
    assert_eq!(dns.counts, all.counts);
    assert_eq!(dns.total_scopes, all.total_scopes);

    let older = snapshot
        .scope_freshness_matching_before(
            500,
            1,
            &ScopeFreshnessQuery {
                outcomes: ScopeOutcomeSelection::DnsFailure,
                search: String::new(),
            },
            Some(100),
        )
        .await?;
    assert_eq!(older.matching_scopes, 2);
    assert_eq!(older.counts, all.counts);
    assert_eq!(older.issue_counts, all.issue_counts);
    let [oldest] = older.scopes.as_slice() else {
        return Err("expected the first matching DNS failure".into());
    };
    assert_eq!(oldest.operation, "DirectDns");

    let searched = snapshot
        .scope_freshness_matching(
            500,
            1,
            &ScopeFreshnessQuery {
                outcomes: ScopeOutcomeSelection::DnsFailure,
                search: "dnstarget".to_owned(),
            },
        )
        .await?;
    assert_eq!(searched.matching_scopes, 1);
    let [target] = searched.scopes.as_slice() else {
        return Err("expected exactly one DNS search result".into());
    };
    assert_eq!(target.operation, "DnsTarget");
    assert_eq!(target.age_ms, 400);
    assert_eq!(target.complete_age_ms, Some(405));
    assert_eq!(searched.counts, all.counts);
    assert_eq!(searched.issue_counts, all.issue_counts);

    let empty = snapshot
        .scope_freshness_matching_before(500, 1, &ScopeFreshnessQuery::default(), Some(10))
        .await?;
    assert_eq!(empty.matching_scopes, 0);
    assert!(empty.scopes.is_empty());
    assert_eq!(empty.issue_counts, all.issue_counts);
    let wire = serde_json::to_value(&all)?;
    assert!(wire.get("issue_counts").is_none());
    assert!(!wire.to_string().contains("private-sentinel"));
    assert!(
        wire.get("scopes")
            .and_then(serde_json::Value::as_array)
            .and_then(|scopes| scopes.first())
            .is_some_and(|scope| scope.get("issue").is_none())
    );

    snapshot.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn postgres_scan_progress_reports_ready_leased_and_finished_by_service() -> TestResult {
    let database = database().await?;
    let writer = PgPool::connect(database.url()).await?;
    sqlx::query(
        "INSERT INTO inventory.sweeps(sweep_id,account,started_at) VALUES \
         ('older','111111111111',100),('live','111111111111',200),('done','222222222222',50)",
    )
    .execute(&writer)
    .await?;
    let key = |service: &str, operation: &str| -> TestResult<Vec<u8>> {
        let mut bytes = Vec::new();
        for field in ["111111111111", "us-east-1", service, operation] {
            bytes.extend(u32::try_from(field.len())?.to_be_bytes());
            bytes.extend(field.as_bytes());
        }
        bytes.push(0);
        Ok(bytes)
    };
    let lambda = key("lambda", "ListFunctions")?;
    let lambda_other = key("lambda", "GetFunction")?;
    let ec2 = key("ec2", "DescribeVpcs")?;
    let s3 = key("s3", "ListBuckets")?;
    sqlx::query(
        "INSERT INTO inventory.work_queue(sweep_id,scope_key,bindings,state,generation,lease_until) \
         VALUES ('live',$1,''::bytea,0,0,0),('live',$2,''::bytea,1,0,0), \
                ('live',$3,''::bytea,2,0,0),('live',$4,''::bytea,2,0,0), \
                ('older',$1,''::bytea,0,0,0),('done',$1,''::bytea,2,0,0)",
    )
    .bind(&lambda)
    .bind(&lambda_other)
    .bind(&ec2)
    .bind(&s3)
    .execute(&writer)
    .await?;
    sqlx::query(
        "UPDATE inventory.sweeps SET completed=1,ended_at=CASE sweep_id WHEN 'done' THEN 60 ELSE 90 END \
         WHERE sweep_id IN ('done','older')",
    )
    .execute(&writer)
    .await?;
    let reader = Database::open(database.url()).await?;
    let mut snapshot = reader.snapshot().await?;
    let live = snapshot.sweep_progress("live").await?;
    assert_eq!(
        (live.sweep_id.as_str(), live.account.as_str()),
        ("live", "111111111111")
    );
    assert_eq!((live.ready, live.leased, live.finished), (1, 1, 2));
    assert_eq!(live.waiting_services, 1);
    assert_eq!(live.services.len(), 1);
    assert_eq!(live.services[0].service, "lambda");
    assert_eq!(
        (
            live.services[0].ready,
            live.services[0].leased,
            live.services[0].finished
        ),
        (1, 1, 0)
    );
    assert_eq!(snapshot.scan_progress().await?, Some(live.clone()));
    assert_eq!(
        snapshot.account_progress("111111111111").await?,
        Some(live.clone())
    );
    assert_eq!(
        snapshot
            .account_progress("222222222222")
            .await?
            .map(|s| s.sweep_id),
        Some("done".to_owned())
    );
    assert_eq!(snapshot.account_progress("333333333333").await?, None);
    snapshot.finish().await?;
    let mut settled = writer.begin().await?;
    sqlx::query(
        "UPDATE inventory.work_queue SET state=2 WHERE sweep_id='live' AND scope_key IN ($1,$2)",
    )
    .bind(&lambda)
    .bind(&lambda_other)
    .execute(&mut *settled)
    .await?;
    sqlx::query("UPDATE inventory.sweeps SET ended_at=250 WHERE sweep_id='live'")
        .execute(&mut *settled)
        .await?;
    settled.commit().await?;
    let mut snapshot = reader.snapshot().await?;
    let finished = snapshot.sweep_progress("live").await?;
    assert_eq!(
        (finished.ready, finished.leased, finished.finished),
        (0, 0, 4)
    );
    assert_eq!(finished.waiting_services, 0);
    assert!(finished.services.is_empty());
    assert_eq!(finished.ended_at_ms(), Some(250));
    let reported = snapshot
        .account_progress("111111111111")
        .await?
        .ok_or("expected the account sweep")?;
    assert_eq!(
        (reported.sweep_id.as_str(), reported.ended_at_ms()),
        ("live", Some(250))
    );
    assert_eq!(reported.pending(), 0);
    let newest = snapshot
        .scan_progress()
        .await?
        .ok_or("expected the most recent sweep")?;
    assert_eq!(
        (newest.sweep_id.as_str(), newest.ended_at_ms()),
        ("live", Some(250))
    );
    snapshot.finish().await?;
    reader.pool.close().await;
    writer.close().await;
    database.finish().await?;
    Ok(())
}
