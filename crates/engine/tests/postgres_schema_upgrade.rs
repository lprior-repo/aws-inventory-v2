#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

mod postgres_support;

use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::{
    inventory::{
        AccountId, Kind, MAX_TAG_KEY_CHARS, MAX_TAG_VALUE_CHARS, Observation, OperationId, Region,
        ResourceId, ResourceKey, ScopeKey, ServiceId, Tag, TagCoverage, TagObservation,
    },
    record::{Exclusions, FieldId, Key, Record, Value},
};
use inventory_engine::inventory::{
    DatabaseUrl, PageCommit, PgStore, PgWriteConfig, SweepId, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use postgres_support::{TestResult, registry};
use sqlx::PgPool;
use std::time::Duration;

struct Expected {
    record: Vec<u8>,
    tag: Tag,
}

async fn run(check: impl AsyncFn(&PgPool, &DatabaseUrl, &Expected) -> TestResult) -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    let pool = PgPool::connect(database.url()).await?;
    let seeded = seed(&store).await;
    store.close().await;
    let result = match seeded {
        Ok(expected) => check(&pool, &url, &expected).await,
        Err(error) => Err(error),
    };
    pool.close().await;
    database.finish().await?;
    result
}

async fn seed(store: &PgStore) -> TestResult<Expected> {
    seed_sweep(store, "schema-upgrade").await
}

async fn seed_sweep(store: &PgStore, sweep: &str) -> TestResult<Expected> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let key = ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: Kind::parse("AWS::Example::Kind0")?,
        id: ResourceId::parse("kept")?,
    };
    let scope = ScopeKey::new(
        account,
        region,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings0")?,
        None,
    )?;
    let resolved_sweep = SweepId::new(sweep.into())?;
    store
        .seed_works(&[WorkSpec::new(
            resolved_sweep.clone(),
            scope,
            None,
            Vec::new(),
        )?])
        .await?;
    let lease = store
        .claim(&resolved_sweep, 1, 10_000)
        .await?
        .ok_or("missing fixture lease")?;
    let record = Record::encode(&Value::Map(
        [(Key::Field(FieldId::new(4)?), Value::Text("kept".into()))].into(),
    ))?;
    let tag = Tag::new(
        "\u{1f680}".repeat(MAX_TAG_KEY_CHARS),
        "\u{1f30d}".repeat(MAX_TAG_VALUE_CHARS),
    )?;
    let expected = Expected {
        record: record.as_bytes().to_vec(),
        tag: tag.clone(),
    };
    store
        .commit_page(PageCommit {
            lease,
            observations: vec![Observation::new(
                key.clone(),
                record,
                &Exclusions::none(),
                None,
            )?],
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: vec![TagObservation::new(key, TagCoverage::Complete, vec![tag])?],
            next_token: None,
            continuation_digest: None,
            children: Vec::new(),
            done: true,
            observed_at_ms: 2,
        })
        .await?;
    Ok(expected)
}

async fn assert_preserved(pool: &PgPool, expected: &Expected) -> TestResult {
    let (record, key, value): (Vec<u8>, String, String) = sqlx::query_as(
        "SELECT k.record,t.tag_key,t.tag_value FROM inventory.kind_0 k JOIN inventory.tags t USING(account,region,id) WHERE k.id='kept' AND t.kind='AWS::Example::Kind0'",
    )
    .fetch_one(pool)
    .await?;
    assert_eq!(record, expected.record);
    assert_eq!(key, expected.tag.key());
    assert_eq!(value, expected.tag.value());
    let compound_index: bool =
        sqlx::query_scalar("SELECT to_regclass('inventory.tags_key_value') IS NOT NULL")
            .fetch_one(pool)
            .await?;
    assert!(compound_index, "production tag index was removed");
    Ok(())
}

async fn lookup_index(pool: &PgPool) -> TestResult<i64> {
    let (oid, valid): (i64, bool) = sqlx::query_as(
        "SELECT indexrelid::bigint,indisvalid FROM pg_index WHERE indexrelid='inventory.resources_kind'::regclass",
    )
    .fetch_one(pool)
    .await?;
    assert!(valid, "restored lookup index is invalid");
    Ok(oid)
}

async fn cursor_index(pool: &PgPool) -> TestResult<i64> {
    let (oid, valid): (i64, bool) = sqlx::query_as(
        "SELECT indexrelid::bigint,indisvalid FROM pg_index WHERE indexrelid='inventory.resources_cursor_order'::regclass",
    )
    .fetch_one(pool)
    .await?;
    assert!(valid, "resource cursor index is invalid");
    Ok(oid)
}

async fn edge_endpoint_order_index(pool: &PgPool) -> TestResult<i64> {
    let (oid, valid): (i64, bool) = sqlx::query_as(
        "SELECT indexrelid::bigint,indisvalid FROM pg_index WHERE indexrelid='inventory.edges_to_ordered_endpoint'::regclass",
    )
    .fetch_one(pool)
    .await?;
    assert!(valid, "ordered edge endpoint index is invalid");
    Ok(oid)
}

async fn reopen(url: &DatabaseUrl) -> TestResult {
    let (_, catalog) = registry(1, None)?;
    let runtime = RuntimeCatalog::from_bytes(&catalog)?;
    PgStore::open(url, PgWriteConfig::default(), &runtime)
        .await?
        .close()
        .await;
    Ok(())
}

async fn assert_idempotent_reopen(
    pool: &PgPool,
    url: &DatabaseUrl,
    expected: &Expected,
) -> TestResult {
    let before = lookup_index(pool).await?;
    reopen(url).await?;
    assert_eq!(lookup_index(pool).await?, before, "index was recreated");
    assert_preserved(pool, expected).await
}

#[tokio::test]
async fn fresh_open_creates_ordering_indexes_valid() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let (registry, _) = registry(1, None)?;
    let store = PgStore::create(&url, registry, PgWriteConfig::default()).await?;
    store.close().await;
    let pool = PgPool::connect(database.url()).await?;
    let valid_indexes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_index i JOIN pg_class c ON c.oid=i.indexrelid \
         WHERE c.relnamespace='inventory'::regnamespace AND c.relname=ANY($1) AND i.indisvalid",
    )
    .bind(vec![
        "resources_cursor_order",
        "edges_to_ordered_endpoint",
        "projection_drain_order",
    ])
    .fetch_one(&pool)
    .await?;
    pool.close().await;
    database.finish().await?;
    assert_eq!(valid_indexes, 3);
    Ok(())
}

#[tokio::test]
async fn concurrent_fresh_openers_both_succeed() -> TestResult {
    let database = TestDatabase::create(&admin_url()?).await?;
    let url = DatabaseUrl::parse(database.url())?;
    let (first_registry, _) = registry(1, None)?;
    let (second_registry, _) = registry(1, None)?;
    let (first, second) = tokio::try_join!(
        PgStore::create(&url, first_registry, PgWriteConfig::default()),
        PgStore::create(&url, second_registry, PgWriteConfig::default()),
    )?;
    first.close().await;
    second.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
async fn missing_lookup_index_is_restored_without_changing_valid_data() -> TestResult {
    run(async |pool, url, expected| {
        sqlx::query("DROP INDEX inventory.resources_kind")
            .execute(pool)
            .await?;
        reopen(url).await?;
        assert_preserved(pool, expected).await?;
        assert_idempotent_reopen(pool, url, expected).await
    })
    .await
}

#[tokio::test]
async fn missing_resource_cursor_index_is_restored_without_changing_valid_data() -> TestResult {
    run(async |pool, url, expected| {
        sqlx::query("DROP INDEX inventory.resources_cursor_order")
            .execute(pool)
            .await?;
        reopen(url).await?;
        assert_preserved(pool, expected).await?;
        let before = cursor_index(pool).await?;
        reopen(url).await?;
        assert_eq!(cursor_index(pool).await?, before, "index was recreated");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn missing_ordered_edge_endpoint_index_is_restored_and_reopen_is_idempotent() -> TestResult {
    run(async |pool, url, expected| {
        sqlx::query("DROP INDEX inventory.edges_to_ordered_endpoint")
            .execute(pool)
            .await?;
        reopen(url).await?;
        assert_preserved(pool, expected).await?;
        let before = edge_endpoint_order_index(pool).await?;
        reopen(url).await?;
        assert_eq!(
            edge_endpoint_order_index(pool).await?,
            before,
            "index was recreated"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn concurrent_reopen_does_not_deadlock_index_upgrade() -> TestResult {
    run(async |pool, url, expected| {
        sqlx::query("DROP INDEX inventory.resources_cursor_order")
            .execute(pool)
            .await?;
        sqlx::query("DROP INDEX inventory.edges_to_ordered_endpoint")
            .execute(pool)
            .await?;

        sqlx::query("DROP INDEX inventory.projection_drain_order")
            .execute(pool)
            .await?;

        sqlx::query("INSERT INTO inventory.metadata(key,value) VALUES('projection_outbox_pending_count',convert_to('99998','UTF8')) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
            .execute(pool).await?;
        tokio::time::timeout(Duration::from_secs(30), async {
            tokio::try_join!(reopen(url), reopen(url))
        })
        .await
        .map_err(|_| "concurrent schema upgrade timed out")??;
        let valid: bool = sqlx::query_scalar(
            "SELECT indisvalid FROM pg_index WHERE indexrelid='inventory.projection_drain_order'::regclass",
        ).fetch_one(pool).await?;
        assert!(valid);
        let counts: (i64,i64) = sqlx::query_as("SELECT convert_from(value,'UTF8')::bigint, (SELECT count(*) FROM inventory.projection_outbox) FROM inventory.metadata WHERE key='projection_outbox_pending_count'").fetch_one(pool).await?;
        assert_eq!(counts.0, counts.1);
        assert_preserved(pool, expected).await
    })
    .await
}

#[tokio::test]
async fn legacy_null_column_is_removed_without_changing_kind_rows() -> TestResult {
    run(async |pool, url, expected| {
        sqlx::query("ALTER TABLE inventory.kind_0 ADD COLUMN nested jsonb")
            .execute(pool)
            .await?;
        let original_index = lookup_index(pool).await?;
        reopen(url).await?;
        let legacy_column: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM information_schema.columns WHERE table_schema='inventory' AND table_name='kind_0' AND column_name='nested')",
        )
        .fetch_one(pool)
        .await?;
        assert!(!legacy_column, "legacy NULL-only column remains");
        assert_eq!(lookup_index(pool).await?, original_index);
        assert_preserved(pool, expected).await?;
        assert_idempotent_reopen(pool, url, expected).await
    })
    .await
}

#[tokio::test]
async fn database_without_observed_count_column_is_upgraded_and_can_finish_a_sweep() -> TestResult {
    run(async |pool, url, expected| {
        sqlx::query("ALTER TABLE inventory.sweeps DROP COLUMN resources_observed_distinct")
            .execute(pool)
            .await?;
        let (_, catalog) = registry(1, None)?;
        let runtime = RuntimeCatalog::from_bytes(&catalog)?;
        let store = PgStore::open(url, PgWriteConfig::default(), &runtime).await?;
        let manifest = store
            .create_sweep_manifest(&SweepId::new("after-upgrade".into())?, "123456789012")
            .await;
        let finished = seed_sweep(&store, "after-upgrade").await;
        store.close().await;
        manifest?;
        finished?;
        let counted: i64 = sqlx::query_scalar(
            "SELECT resources_observed_distinct FROM inventory.sweeps WHERE sweep_id='after-upgrade'",
        )
        .fetch_one(pool)
        .await?;
        assert_eq!(counted, 1);
        assert_preserved(pool, expected).await
    })
    .await
}

#[tokio::test]
async fn invalid_cursor_index_is_rebuilt_once_without_losing_data() -> TestResult {
    run(async |pool, url, expected| {
        sqlx::query("DROP INDEX inventory.resources_cursor_order").execute(pool).await?;
        let failed = sqlx::query("CREATE INDEX CONCURRENTLY resources_cursor_order ON inventory.resources ((1 / (length(id) - length(id))))").execute(pool).await;
        if !matches!(failed, Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("22012")) {return Err("expected injected index build error".into());}
        let invalid: bool = sqlx::query_scalar("SELECT NOT indisvalid FROM pg_index WHERE indexrelid='inventory.resources_cursor_order'::regclass").fetch_one(pool).await?;
        if !invalid {return Err("expected an invalid cursor index".into());}
        reopen(url).await?;
        let rebuilt = cursor_index(pool).await?;
        reopen(url).await?;
        if cursor_index(pool).await? != rebuilt {return Err("valid index was rebuilt twice".into());}
        assert_preserved(pool, expected).await
    }).await
}
