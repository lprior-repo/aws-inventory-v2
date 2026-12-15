mod candidates;
#[cfg(test)]
mod claim_plans;
mod codec;
mod extensions;
mod kinds;
mod provenance;
mod shared;

use crate::inventory::{SchemaRegistry, StoreError};
use codec::decode_schema;
use inventory_core::inventory::KindSchema;
use sqlx::{PgConnection, PgPool, Postgres, Row, Transaction, postgres::PgRow};
use std::sync::Arc;

/// Publication state of the `inventory` schema.
///
/// `initialize` creates the shared tables first, then the per-kind tables in
/// bounded batches, and writes `schema_version` last in its own transaction. The
/// `schema_version` row is therefore the atomic "ready" record: a namespace
/// without it is an interrupted initialization that `initialize` resumes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SchemaState {
    Absent,
    Incomplete,
    Ready,
}

#[derive(Debug, Eq, PartialEq)]
enum Plan {
    Fresh,
    Resume,
}

fn plan(
    state: SchemaState,
    stored_digest: Option<&[u8]>,
    expected: &[u8; 32],
) -> Result<Plan, StoreError> {
    match (state, stored_digest) {
        (SchemaState::Absent, _) => Ok(Plan::Fresh),
        (SchemaState::Ready, _) => Err(StoreError::Invalid("inventory schema already exists")),
        (SchemaState::Incomplete, Some(stored)) if stored == expected.as_slice() => {
            Ok(Plan::Resume)
        }
        (SchemaState::Incomplete, Some(_)) => Err(StoreError::CatalogMismatch),
        (SchemaState::Incomplete, None) => Err(StoreError::Invalid(
            "incomplete inventory schema has no catalog digest",
        )),
    }
}

pub async fn state(pool: &PgPool) -> Result<SchemaState, StoreError> {
    Ok(read_state(pool).await?.0)
}

async fn read_state(pool: &PgPool) -> Result<(SchemaState, Option<Vec<u8>>), StoreError> {
    let mut connection = pool.acquire().await?;
    read_state_connection(&mut connection).await
}

async fn read_state_connection(
    connection: &mut PgConnection,
) -> Result<(SchemaState, Option<Vec<u8>>), StoreError> {
    let row = sqlx::query(
        "SELECT EXISTS(SELECT 1 FROM pg_namespace WHERE nspname='inventory') AS namespace, \
         to_regclass('inventory.metadata') IS NOT NULL AS metadata",
    )
    .fetch_one(&mut *connection)
    .await?;
    let namespace: bool = row.try_get("namespace")?;
    if !namespace {
        return Ok((SchemaState::Absent, None));
    }
    let metadata: bool = row.try_get("metadata")?;
    if !metadata {
        return Err(StoreError::Invalid(
            "inventory schema exists without metadata",
        ));
    }
    let row = sqlx::query(
        "SELECT EXISTS(SELECT 1 FROM inventory.metadata WHERE key='schema_version') AS ready, \
         (SELECT value FROM inventory.metadata WHERE key='catalog_digest' LIMIT 1) AS digest",
    )
    .fetch_one(&mut *connection)
    .await?;
    let ready: bool = row.try_get("ready")?;
    let digest: Option<Vec<u8>> = row.try_get("digest")?;
    Ok((
        if ready {
            SchemaState::Ready
        } else {
            SchemaState::Incomplete
        },
        digest,
    ))
}

pub async fn initialize(pool: &PgPool, registry: &SchemaRegistry) -> Result<(), StoreError> {
    let (state, stored) = read_state(pool).await?;
    if plan(state, stored.as_deref(), registry.digest())? == Plan::Fresh {
        initialize_shared(pool, registry, true).await?;
    }
    populate(pool, registry).await
}

pub async fn create_fresh(pool: &PgPool, registry: &SchemaRegistry) -> Result<(), StoreError> {
    if state(pool).await? != SchemaState::Absent {
        return Err(StoreError::Invalid("inventory schema already exists"));
    }
    initialize_shared(pool, registry, false).await?;
    populate(pool, registry).await
}

pub(super) async fn ensure_extensions(pool: &PgPool) -> Result<(), StoreError> {
    extensions::ensure(pool).await
}

async fn populate(pool: &PgPool, registry: &SchemaRegistry) -> Result<(), StoreError> {
    let (reviewed, created) = tokio::join!(
        persist_reviewed_catalog(pool, registry),
        kinds::create_all(pool, registry.schemas()),
    );
    reviewed?;
    created?;
    ensure_extensions(pool).await?;
    publish(pool).await
}

async fn persist_reviewed_catalog(
    pool: &PgPool,
    registry: &SchemaRegistry,
) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO inventory.metadata(key,value) VALUES('reviewed_catalog',$1) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value WHERE inventory.metadata.value IS DISTINCT FROM EXCLUDED.value")
        .bind(registry.permissions.catalog())
        .execute(pool)
        .await?;
    Ok(())
}

async fn publish(pool: &PgPool) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    kinds::lock(&mut tx).await?;
    sqlx::query("INSERT INTO inventory.metadata(key,value) VALUES('schema_version',$1) ON CONFLICT(key) DO NOTHING")
        .bind(b"14".as_slice())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

async fn initialize_shared(
    pool: &PgPool,
    registry: &SchemaRegistry,
    concurrent_ok: bool,
) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    kinds::lock(&mut tx).await?;
    let (current, stored) = read_state_connection(&mut tx).await?;
    if current != SchemaState::Absent {
        if concurrent_ok && stored.as_deref() == Some(registry.digest().as_slice()) {
            tx.commit().await?;
            return Ok(());
        }
        if concurrent_ok
            && stored.is_some()
            && stored.as_deref() != Some(registry.digest().as_slice())
        {
            return Err(StoreError::CatalogMismatch);
        }
        return Err(match (current, stored.as_deref()) {
            (SchemaState::Incomplete, None) => {
                StoreError::Invalid("incomplete inventory schema has no catalog digest")
            }
            (SchemaState::Incomplete, Some(digest)) if digest != registry.digest() => {
                StoreError::CatalogMismatch
            }
            _ => StoreError::Invalid("inventory schema already exists"),
        });
    }
    sqlx::query("CREATE SCHEMA inventory")
        .execute(&mut *tx)
        .await?;
    // One simple-protocol batch replaces a prepare and execute cycle for
    // every static statement. The surrounding transaction still publishes
    // the shared schema and its catalog identity atomically.
    let mut ddl = sqlx::QueryBuilder::<Postgres>::new("");
    for statement in shared::TABLES
        .iter()
        .chain(provenance::STATEMENTS)
        .chain(candidates::STATEMENTS)
    {
        ddl.push(*statement).push(";\n");
    }
    sqlx::raw_sql(ddl.into_sql()).execute(&mut *tx).await?;
    persist_registry(&mut tx, registry).await?;
    tx.commit().await?;
    Ok(())
}

async fn persist_registry(
    tx: &mut Transaction<'_, Postgres>,
    registry: &SchemaRegistry,
) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO inventory.metadata(key,value) VALUES('catalog_digest',$1)")
        .bind(registry.digest().as_slice())
        .execute(&mut **tx)
        .await?;
    persist_operations(tx, registry).await
}

async fn persist_operations(
    tx: &mut Transaction<'_, Postgres>,
    registry: &SchemaRegistry,
) -> Result<(), StoreError> {
    let (services, operations): (Vec<_>, Vec<_>) = registry
        .operations()
        .iter()
        .map(|(service, operation)| (service.as_str(), operation.as_str()))
        .unzip();
    sqlx::query("INSERT INTO inventory.catalog_operations(service,operation) SELECT * FROM UNNEST($1::text[],$2::text[])")
        .bind(services)
        .bind(operations)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn load_registry(
    pool: &PgPool,
    local_catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
) -> Result<SchemaRegistry, StoreError> {
    let (stored_digest, reviewed_matches) =
        catalog_open_state(pool, local_catalog.source_digest()).await?;
    if stored_digest.as_slice() == local_catalog.source_digest() {
        if !reviewed_matches {
            return Err(StoreError::CatalogMismatch);
        }
        return SchemaRegistry::from_runtime(local_catalog, load_schemas(pool).await?);
    }
    let schemas = load_schemas(pool).await?;
    let catalog = metadata(pool, "reviewed_catalog").await?;
    if catalog.len() > super::super::MAX_CATALOG_BYTES {
        return Err(StoreError::Invalid("stored catalog exceeds bounds"));
    }
    let registry = SchemaRegistry::new(&catalog, schemas)?;
    if registry.digest().as_slice() != stored_digest {
        return Err(StoreError::CatalogMismatch);
    }
    Ok(registry)
}

async fn catalog_open_state(
    pool: &PgPool,
    expected_digest: &[u8; 32],
) -> Result<(Vec<u8>, bool), StoreError> {
    let max_bytes = i64::try_from(super::super::MAX_CATALOG_BYTES)
        .map_err(|_| StoreError::Invalid("catalog size bound overflow"))?;
    let row = sqlx::query(
        "SELECT digest.value AS digest, \
         CASE WHEN digest.value=$2 THEN EXISTS(\
             SELECT 1 FROM inventory.metadata reviewed \
             WHERE reviewed.key='reviewed_catalog' \
               AND octet_length(reviewed.value)<=$1 \
               AND sha256(reviewed.value)=digest.value\
         ) ELSE false END AS reviewed_matches \
         FROM inventory.metadata digest \
         WHERE digest.key='catalog_digest' AND octet_length(digest.value)<=$1",
    )
    .bind(max_bytes)
    .bind(expected_digest.as_slice())
    .fetch_one(pool)
    .await?;
    Ok((row.try_get("digest")?, row.try_get("reviewed_matches")?))
}

async fn load_schemas(pool: &PgPool) -> Result<Vec<Arc<KindSchema>>, StoreError> {
    let rows = sqlx::query(
        "SELECT kind,table_name,definition FROM inventory.kind_schemas ORDER BY kind LIMIT 65537",
    )
    .fetch_all(pool)
    .await?;
    if rows.len() > 65_536 {
        return Err(StoreError::Invalid("stored schema count exceeds bounds"));
    }
    rows.into_iter().map(decode_row).collect()
}

fn decode_row(row: PgRow) -> Result<Arc<KindSchema>, StoreError> {
    let kind: String = row.try_get("kind")?;
    let table: String = row.try_get("table_name")?;
    let bytes: Vec<u8> = row.try_get("definition")?;
    decode_schema(&kind, &table, &bytes).map(Arc::new)
}

pub(super) async fn metadata(pool: &PgPool, key: &str) -> Result<Vec<u8>, StoreError> {
    Ok(
        sqlx::query(
            "SELECT value FROM inventory.metadata WHERE key=$1 AND octet_length(value)<=$2",
        )
        .bind(key)
        .bind(
            i64::try_from(super::super::MAX_CATALOG_BYTES)
                .map_err(|_| StoreError::Invalid("catalog size bound overflow"))?,
        )
        .fetch_one(pool)
        .await?
        .try_get("value")?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_harness::postgres::{TestDatabase, admin_url};
    use sqlx::postgres::PgPoolOptions;

    const DIGEST: [u8; 32] = [7; 32];
    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn startup_registry() -> TestResult<SchemaRegistry> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../catalog/aws-api.catalog");
        let bytes = std::fs::read(path)?;
        let catalog = crate::inventory::CompleteCatalog::from_bytes(&bytes)?;
        Ok(SchemaRegistry::from_complete(&catalog)?)
    }

    async fn index_definition(pool: &PgPool, name: &str) -> TestResult<String> {
        let (definition, valid): (String, bool) = sqlx::query_as(
            "SELECT pg_get_indexdef(i.indexrelid),i.indisvalid FROM pg_index i \
             WHERE i.indexrelid=to_regclass($1)",
        )
        .bind(name)
        .fetch_one(pool)
        .await?;
        if !valid {
            return Err(format!("index {name} is invalid").into());
        }
        Ok(definition)
    }

    async fn cursor_edge_drain_definitions(pool: &PgPool) -> TestResult<[String; 3]> {
        Ok([
            index_definition(pool, "inventory.resources_cursor_order").await?,
            index_definition(pool, "inventory.edges_to_ordered_endpoint").await?,
            index_definition(pool, "inventory.projection_drain_order").await?,
        ])
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
    async fn fresh_indexes_match_concurrent_repairs_and_missing_existing_index_is_repaired()
    -> TestResult {
        let database = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(database.url())
            .await?;
        let result = async {
            let registry = startup_registry()?;
            create_fresh(&pool, &registry).await?;
            let fresh_definitions = cursor_edge_drain_definitions(&pool).await?;

            sqlx::raw_sql(
                "DROP INDEX inventory.resources_cursor_order; \
                 DROP INDEX inventory.edges_to_ordered_endpoint; \
                 DROP INDEX inventory.projection_drain_order",
            )
            .execute(&pool)
            .await?;
            ensure_extensions(&pool).await?;
            let concurrent_definitions = cursor_edge_drain_definitions(&pool).await?;
            if fresh_definitions != concurrent_definitions {
                return Err("fresh and concurrent index definitions differ".into());
            }

            sqlx::query("DROP INDEX inventory.resources_cursor_order")
                .execute(&pool)
                .await?;
            let missing = sqlx::query_scalar::<_, bool>(
                "SELECT to_regclass('inventory.resources_cursor_order') IS NULL",
            )
            .fetch_one(&pool)
            .await?;
            if !missing {
                return Err("existing index was not removed for the repair check".into());
            }
            ensure_extensions(&pool).await?;
            let fresh_cursor = fresh_definitions
                .first()
                .cloned()
                .ok_or("missing fresh cursor index definition")?;
            if index_definition(&pool, "inventory.resources_cursor_order").await? != fresh_cursor {
                return Err("concurrent repair changed the existing index definition".into());
            }
            Ok::<_, Box<dyn std::error::Error>>(())
        }
        .await;
        pool.close().await;
        let cleanup = database.finish().await;
        result?;
        cleanup?;
        Ok(())
    }


    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config::with_cases(1024))]
        #[test]
        fn resume_requires_the_entire_original_digest(
            expected in proptest::arbitrary::any::<[u8; 32]>(),
            byte in 0usize..32,
            change in 1u8..=255,
        ) {
            let mut changed = expected;
            let Some(target) = changed.get_mut(byte) else {
                return Err(proptest::test_runner::TestCaseError::fail("digest offset out of bounds"));
            };
            *target ^= change;
            let prefix = expected.split_at_checked(byte).ok_or_else(||
                proptest::test_runner::TestCaseError::fail("invalid prefix length"))?.0;
            proptest::prop_assert_eq!(
                plan(SchemaState::Incomplete, Some(&expected), &expected).ok(),
                Some(Plan::Resume),
            );
            for stored in [changed.as_slice(), prefix] {
                proptest::prop_assert!(matches!(
                    plan(SchemaState::Incomplete, Some(stored), &expected),
                    Err(StoreError::CatalogMismatch)
                ));
            }
            proptest::prop_assert!(plan(SchemaState::Ready, Some(&expected), &expected).is_err());
        }
    }

    #[test]
    fn given_absent_schema_when_planned_then_fresh() {
        assert_eq!(
            plan(SchemaState::Absent, None, &DIGEST).ok(),
            Some(Plan::Fresh)
        );
    }

    #[test]
    fn given_incomplete_schema_with_same_digest_when_planned_then_resume() {
        assert_eq!(
            plan(SchemaState::Incomplete, Some(&DIGEST), &DIGEST).ok(),
            Some(Plan::Resume)
        );
    }

    #[test]
    fn given_incomplete_schema_with_other_digest_when_planned_then_catalog_mismatch() {
        assert!(matches!(
            plan(SchemaState::Incomplete, Some(&[9; 32]), &DIGEST),
            Err(StoreError::CatalogMismatch)
        ));
    }

    #[test]
    fn given_incomplete_schema_without_digest_when_planned_then_refused() {
        assert!(matches!(
            plan(SchemaState::Incomplete, None, &DIGEST),
            Err(StoreError::Invalid(_))
        ));
    }

    #[test]
    fn given_ready_schema_when_planned_then_create_is_refused() {
        assert!(matches!(
            plan(SchemaState::Ready, Some(&DIGEST), &DIGEST),
            Err(StoreError::Invalid("inventory schema already exists"))
        ));
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn matching_open_digest_checks_reviewed_bytes_in_one_query()
    -> Result<(), Box<dyn std::error::Error>> {
        let database = TestDatabase::create(&admin_url()?).await?;
        let result = async {
            let pool = PgPoolOptions::new()
                .max_connections(1)
                .connect(database.url())
                .await?;
            sqlx::raw_sql(
                "CREATE SCHEMA inventory; \
                 CREATE TABLE inventory.metadata(key text PRIMARY KEY,value bytea NOT NULL)",
            )
            .execute(&pool)
            .await?;
            use sha2::{Digest, Sha256};
            let reviewed = b"reviewed catalog bytes";
            let expected: [u8; 32] = Sha256::digest(reviewed).into();
            sqlx::query("INSERT INTO inventory.metadata(key,value) VALUES('catalog_digest',$1),('reviewed_catalog',$2)")
                .bind(expected.as_slice())
                .bind(reviewed.as_slice())
                .execute(&pool)
                .await?;
            let (digest, matches) = catalog_open_state(&pool, &expected).await?;
            assert_eq!(digest.as_slice(), expected.as_slice());
            assert!(matches);

            sqlx::query("DELETE FROM inventory.metadata WHERE key='reviewed_catalog'")
                .execute(&pool)
                .await?;
            let (_, matches) = catalog_open_state(&pool, &expected).await?;
            assert!(!matches);

            sqlx::query("INSERT INTO inventory.metadata(key,value) VALUES('reviewed_catalog',$1) ON CONFLICT(key) DO UPDATE SET value=EXCLUDED.value")
                .bind(reviewed.as_slice())
                .execute(&pool)
                .await?;

            sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='reviewed_catalog'")
                .bind(b"corrupted catalog".as_slice())
                .execute(&pool)
                .await?;
            let (_, matches) = catalog_open_state(&pool, &expected).await?;
            assert!(!matches);

            sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='catalog_digest'")
                .bind([8_u8; 32].as_slice())
                .execute(&pool)
                .await?;
            let (digest, matches) = catalog_open_state(&pool, &expected).await?;
            assert_eq!(digest.as_slice(), [8_u8; 32].as_slice());
            assert!(!matches);

            let oversized = vec![b'x'; crate::inventory::MAX_CATALOG_BYTES + 1];
            sqlx::query("UPDATE inventory.metadata SET value=$1 WHERE key='catalog_digest'")
                .bind(oversized)
                .execute(&pool)
                .await?;
            assert!(catalog_open_state(&pool, &expected).await.is_err());
            pool.close().await;
            Ok::<_, Box<dyn std::error::Error>>(())
        }
        .await;
        let cleanup = database.finish().await;
        result?;
        cleanup?;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
    async fn populate_persists_reviewed_catalog_and_resume_recreates_it() -> TestResult {
        let database = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(database.url())
            .await?;
        let result = async {
            let registry = startup_registry()?;
            create_fresh(&pool, &registry).await?;
            let stored: Vec<u8> = sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='reviewed_catalog'")
                .fetch_one(&pool)
                .await?;
            assert_eq!(stored.as_slice(), registry.permissions.catalog());
            let digest: Vec<u8> = sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='catalog_digest'")
                .fetch_one(&pool)
                .await?;
            assert_eq!(digest.as_slice(), registry.digest().as_slice());

            sqlx::query("DELETE FROM inventory.metadata WHERE key='reviewed_catalog'")
                .execute(&pool)
                .await?;
            let (open_digest, matches) = catalog_open_state(&pool, registry.digest()).await?;
            assert_eq!(open_digest.as_slice(), registry.digest().as_slice());
            assert!(!matches);

            populate(&pool, &registry).await?;
            let stored: Vec<u8> = sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='reviewed_catalog'")
                .fetch_one(&pool)
                .await?;
            assert_eq!(stored.as_slice(), registry.permissions.catalog());
            let (_, matches) = catalog_open_state(&pool, registry.digest()).await?;
            assert!(matches);

            pool.close().await;
            Ok::<_, Box<dyn std::error::Error>>(())
        }
        .await;
        let cleanup = database.finish().await;
        result?;
        cleanup?;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
    async fn published_reviewed_catalog_deletion_is_rejected_through_reopen() -> TestResult {
        let database = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(database.url())
            .await?;
        let result = async {
            let registry = startup_registry()?;
            create_fresh(&pool, &registry).await?;
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../catalog/aws-api.catalog");
            let bytes = std::fs::read(path)?;
            let local = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
            load_registry(&pool, &local).await?;
            sqlx::query("DELETE FROM inventory.metadata WHERE key='reviewed_catalog'")
                .execute(&pool)
                .await?;
            if !matches!(
                load_registry(&pool, &local).await,
                Err(StoreError::CatalogMismatch)
            ) {
                return Err("reopen did not reject the deleted reviewed catalog".into());
            }
            pool.close().await;
            Ok::<_, Box<dyn std::error::Error>>(())
        }
        .await;
        let cleanup = database.finish().await;
        result?;
        cleanup?;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL and the generated catalog"]
    async fn initialize_recovers_an_incomplete_schema_with_missing_reviewed_catalog() -> TestResult {
        let database = TestDatabase::create(&admin_url()?).await?;
        let pool = PgPoolOptions::new()
            .max_connections(4)
            .connect(database.url())
            .await?;
        let result = async {
            let registry = startup_registry()?;
            create_fresh(&pool, &registry).await?;
            sqlx::query("DELETE FROM inventory.metadata WHERE key IN ('reviewed_catalog','schema_version')")
                .execute(&pool)
                .await?;
            let state = state(&pool).await?;
            if state != SchemaState::Incomplete {
                return Err("simulated crash did not leave the schema incomplete".into());
            }
            initialize(&pool, &registry).await?;
            let stored: Vec<u8> = sqlx::query_scalar("SELECT value FROM inventory.metadata WHERE key='reviewed_catalog'")
                .fetch_one(&pool)
                .await?;
            if stored.as_slice() != registry.permissions.catalog() {
                return Err("initialize did not recreate the reviewed catalog".into());
            }
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../catalog/aws-api.catalog");
            let bytes = std::fs::read(path)?;
            let local = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
            load_registry(&pool, &local).await?;
            pool.close().await;
            Ok::<_, Box<dyn std::error::Error>>(())
        }
        .await;
        let cleanup = database.finish().await;
        result?;
        cleanup?;
        Ok(())
    }
}
