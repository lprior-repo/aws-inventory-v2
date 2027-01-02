use super::*;
use inventory_core::record::{Exclusions, Key, MapKeyExclusion};

struct CommitMaskedFixture<'a> {
    catalog: &'a RuntimeCatalog<'a>,
    operation: &'a str,
    record: Record,
    exclusions: &'a Exclusions,
    at: i64,
}

async fn commit_masked(store: &PgStore, fixture: CommitMaskedFixture<'_>) -> TestResult<Vec<u8>> {
    let catalog = fixture.catalog;
    let operation = fixture.operation;
    let record = fixture.record;
    let exclusions = fixture.exclusions;
    let at = fixture.at;
    let plan = catalog
        .lookup("workspaces-web", operation)
        .ok_or("mask plan absent")?;
    let observation = Observation::new(key()?, record, exclusions, None)?
        .with_facet_precedence(plan.facet_precedence());
    let hash = observation.content_hash().as_bytes().to_vec();
    let sweep = SweepId::new(format!("mask-{at}"))?;
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse(operation)?,
        None,
    )?;
    store
        .seed_works(&[WorkSpec::new(sweep.clone(), scope, None, vec![1])?])
        .await?;
    let lease = store
        .claim(&sweep, at, 10_000)
        .await?
        .ok_or("mask lease absent")?;
    store
        .commit_page(PageCommit {
            lease,
            observations: vec![observation],
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            children: Vec::new(),
            next_token: None,
            continuation_digest: None,
            done: true,
            observed_at_ms: at,
        })
        .await?;
    Ok(hash)
}

fn masked_record(endpoint: &str, purpose: &str) -> TestResult<Record> {
    Ok(Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(5)?), Value::Text(PORTAL.to_owned())),
        (
            Key::Field(FieldId::new(1000)?),
            Value::Map(BTreeMap::from([
                (
                    Key::Name("Endpoint".to_owned()),
                    Value::Text(endpoint.to_owned()),
                ),
                (
                    Key::Name("Purpose".to_owned()),
                    Value::Text(purpose.to_owned()),
                ),
            ])),
        ),
    ])))?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_named_map_hash_mask_when_facets_reload_then_only_that_exact_entry_remains_excluded()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    let mask = Exclusions::none().with_map_keys(vec![MapKeyExclusion::new(
        vec![FieldId::new(1000)?],
        "Endpoint",
    )?])?;
    let expected = commit_masked(
        &store,
        CommitMaskedFixture { catalog: &catalog, operation: "ListPortals", record: masked_record("secret-a", "inventory")?, exclusions: &mask, at: 1 },
    )
    .await?;
    assert_eq!(state(&pool, &catalog).await?.2, expected);
    commit_masked(
        &store,
        CommitMaskedFixture { catalog: &catalog, operation: "ListPortals", record: masked_record("secret-b", "inventory")?, exclusions: &mask, at: 2 },
    )
    .await?;
    store.close().await;
    pool.close().await;
    let reopened = crate::test_store::open(&database).await?;
    let resolved_pool = crate::test_store::reader(&database).await?;
    persist(
        &reopened,
        &catalog,
        "GetPortal",
        json!({"portal":{"portalArn":PORTAL}}),
        3,
    )
    .await?;
    let current = state(&resolved_pool, &catalog).await?;
    assert_eq!(current.2, expected);
    assert_eq!(current.1, 1);
    assert_eq!(
        current.0.as_bytes(),
        masked_record("secret-b", "inventory")?.as_bytes()
    );
    commit_masked(
        &reopened,
        CommitMaskedFixture { catalog: &catalog, operation: "ListPortals", record: masked_record("secret-c", "changed")?, exclusions: &mask, at: 4 },
    )
    .await?;
    let changed = state(&resolved_pool, &catalog).await?;
    assert_ne!(changed.2, expected);
    assert_eq!(changed.1, 4);
    assert_eq!(
        changed.0.as_bytes(),
        masked_record("secret-c", "changed")?.as_bytes()
    );
    reopened.close().await;
    resolved_pool.close().await;
    database.finish().await?;
    Ok(())
}

fn numeric_record(volatile: i64, purpose: &str) -> TestResult<Record> {
    Ok(Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(5)?), Value::Text(PORTAL.to_owned())),
        (
            Key::Field(FieldId::new(1000)?),
            Value::Map(BTreeMap::from([
                (Key::Field(FieldId::new(1001)?), Value::Int(volatile)),
                (
                    Key::Field(FieldId::new(1002)?),
                    Value::Text(purpose.to_owned()),
                ),
            ])),
        ),
    ])))?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_numeric_hash_mask_when_store_reopens_then_only_exact_numeric_leaf_is_excluded()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    let mask = Exclusions::new([vec![FieldId::new(1000)?, FieldId::new(1001)?]])?;
    let expected = commit_masked(
        &store,
        CommitMaskedFixture { catalog: &catalog, operation: "ListPortals", record: numeric_record(1, "inventory")?, exclusions: &mask, at: 1 },
    )
    .await?;
    commit_masked(
        &store,
        CommitMaskedFixture { catalog: &catalog, operation: "ListPortals", record: numeric_record(2, "inventory")?, exclusions: &mask, at: 2 },
    )
    .await?;
    store.close().await;
    pool.close().await;
    let reopened = crate::test_store::open(&database).await?;
    let resolved_pool = crate::test_store::reader(&database).await?;
    persist(
        &reopened,
        &catalog,
        "GetPortal",
        json!({"portal":{"portalArn":PORTAL}}),
        3,
    )
    .await?;
    let current = state(&resolved_pool, &catalog).await?;
    assert_eq!(current.2, expected);
    assert_eq!(current.1, 1);
    assert_eq!(
        current.0.as_bytes(),
        numeric_record(2, "inventory")?.as_bytes()
    );
    commit_masked(
        &reopened,
        CommitMaskedFixture { catalog: &catalog, operation: "ListPortals", record: numeric_record(3, "changed")?, exclusions: &mask, at: 4 },
    )
    .await?;
    let changed = state(&resolved_pool, &catalog).await?;
    assert_ne!(changed.2, expected);
    assert_eq!(changed.1, 4);
    assert_eq!(
        changed.0.as_bytes(),
        numeric_record(3, "changed")?.as_bytes()
    );
    reopened.close().await;
    resolved_pool.close().await;
    database.finish().await?;
    Ok(())
}

fn named_leaf(name: &str, value: &str) -> TestResult<Record> {
    Ok(Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(5)?), Value::Text(PORTAL.to_owned())),
        (
            Key::Field(FieldId::new(1000)?),
            Value::Map(BTreeMap::from([(
                Key::Name(name.to_owned()),
                Value::Text(value.to_owned()),
            )])),
        ),
    ])))?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_nested_sibling_owners_when_detail_omits_its_leaf_then_live_list_leaf_survives_reopen()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    commit_masked(
        &store,
        CommitMaskedFixture { catalog: &catalog, operation: "ListPortals", record: named_leaf("ListLeaf", "live")?, exclusions: &Exclusions::none(), at: 1 },
    )
    .await?;
    commit_masked(
        &store,
        CommitMaskedFixture { catalog: &catalog, operation: "GetPortal", record: named_leaf("DetailLeaf", "old")?, exclusions: &Exclusions::none(), at: 2 },
    )
    .await?;
    let before = state(&pool, &catalog).await?.0;
    let ValueRef::Map(nested) = before
        .root()
        .get_field(FieldId::new(1000)?)?
        .ok_or("nested map missing")?
    else {
        return Err("nested value is not a map".into());
    };
    assert_eq!(
        nested
            .get_name("ListLeaf")?
            .map(|value| value.to_value())
            .transpose()?,
        Some(Value::Text("live".to_owned()))
    );
    assert_eq!(
        nested
            .get_name("DetailLeaf")?
            .map(|value| value.to_value())
            .transpose()?,
        Some(Value::Text("old".to_owned()))
    );
    store.close().await;
    pool.close().await;
    let reopened = crate::test_store::open(&database).await?;
    let resolved_pool = crate::test_store::reader(&database).await?;
    persist(
        &reopened,
        &catalog,
        "GetPortal",
        json!({"portal":{"portalArn":PORTAL}}),
        3,
    )
    .await?;
    let current = state(&resolved_pool, &catalog).await?;
    assert_eq!(
        current.0.as_bytes(),
        named_leaf("ListLeaf", "live")?.as_bytes()
    );
    assert_eq!(current.1, 3);
    reopened.close().await;
    resolved_pool.close().await;
    database.finish().await?;
    Ok(())
}
