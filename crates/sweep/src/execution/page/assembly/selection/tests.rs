use crate::sdk_test_support::production_fields;

use super::*;
use crate::record::policy_dfgk_tests::fixture;
use inventory_core::{
    inventory::{OperationId, Region, ScopeKey, ServiceId},
    record::{Key, Record, Value},
};
use inventory_engine::{
    inventory::{DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry, SweepId, WorkSpec},
    limiter::{ApiExecutor, ExecutorConfig},
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use std::collections::BTreeMap;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

async fn lease(catalog: &RuntimeCatalog<'_>) -> TestResult<(WorkLease, PgStore, TestDatabase)> {
    let admin = admin_url()?;
    let database = TestDatabase::create(&admin).await?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?,
        PgWriteConfig::default(),
    )
    .await?;
    let sweep = SweepId::new("selection-ownership".into())?;
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("iottwinmaker")?,
        OperationId::parse("ListWorkspaces")?,
        None,
    )?;
    store
        .seed_works(&[WorkSpec::new(sweep.clone(), scope, None, Vec::new())?])
        .await?;
    let lease = store
        .claim(&sweep, 1000, 10_000)
        .await?
        .ok_or("selection lease absent")?;
    Ok((lease, store, database))
}

fn select_row(catalog: &RuntimeCatalog<'_>, lease: &WorkLease) -> TestResult<(Record, Record)> {
    let plan = fixture::plan(catalog, "iottwinmaker", "ListWorkspaces")?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let consumers = ConsumerIndex::build(catalog)?;
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let context = Context {
        catalog,
        account: &account,
        home: &home,
        executor: &executor,
        consumers: &consumers,
        max_pages: 10,
    };
    let record = workspace_response()?;
    let response = call::DecodedResponse {
        record,
        headers: http::HeaderMap::new(),
        http_version: None,
    };
    let raw = record::item_records(&response.record, plan.items())?
        .into_iter()
        .next()
        .ok_or("selected row absent")?;
    let pointer = raw.as_bytes().as_ptr();
    let baseline = raw.clone();
    let request = PageRequest {
        record: Record::encode(&Value::Map(BTreeMap::new()))?,
        region: home.clone(),
    };
    let ancestry = DiscoveryContext::empty();
    let page = page::Page::new(
        PageSource {
            context: &context,
            lease,
            plan,
            request: &request,
            ancestry: &ancestry,
        },
        response,
    )?;
    let chunk = select(&page, &mut std::iter::once(Ok(raw.into())), 0)?;
    assert_eq!(chunk.raw_count, 1);
    assert_eq!(chunk.items.len(), 1);
    assert!(chunk.items.capacity() >= ROWS_PER_CHECKPOINT);
    let selected = chunk
        .items
        .into_iter()
        .next()
        .ok_or("projected row absent")?;
    if plan.projection().is_none() {
        assert_eq!(selected.as_bytes().as_ptr(), pointer);
    }
    let (_, mut borrowed) = record::item_views(&page.response.record, plan.items())?;
    let resolved_chunk = select(&page, &mut borrowed, 17)?;
    assert_eq!(resolved_chunk.raw_count, 1);
    assert_eq!(resolved_chunk.ordinals.first(), Some(&17));
    let view = resolved_chunk
        .items
        .first()
        .ok_or("borrowed selection absent")?;
    assert_eq!(view.as_bytes(), selected.as_bytes());
    assert_eq!(
        page.response
            .record
            .as_bytes()
            .as_ptr_range()
            .contains(&view.as_bytes().as_ptr()),
        plan.projection().is_none(),
    );
    Ok((baseline, selected.into_record()))
}
fn workspace_response() -> TestResult<Record> {
    let fields = production_fields()?;
    let row = Value::Map(BTreeMap::from([
        (
            production_key(&fields, "workspaceId")?,
            Value::Text("abc".to_owned()),
        ),
        (
            production_key(&fields, "arn")?,
            Value::Text("arn:aws:iottwinmaker:us-east-1:123456789012:workspace/abc".to_owned()),
        ),
        (
            production_key(&fields, "creationDateTime")?,
            Value::Time(inventory_core::record::Time::new(0, 0)?),
        ),
        (
            production_key(&fields, "updateDateTime")?,
            Value::Time(inventory_core::record::Time::new(1, 0)?),
        ),
    ]));
    Record::encode(&Value::Map(BTreeMap::from([(
        production_key(&fields, "workspaceSummaries")?,
        Value::List(vec![row]),
    )])))
    .map_err(Into::into)
}

fn production_key(fields: &catalog_tool::smithy::Registry, name: &str) -> TestResult<Key> {
    fields
        .id(name)
        .map(Key::Field)
        .ok_or_else(|| format!("catalog field {name} absent").into())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_optional_projection_when_selecting_then_exact_bytes_or_original_buffer_survive()
-> TestResult {
    use catalog_tool::overlay::{MemberPath, ResourceProjection};
    for projected in [false, true] {
        let bytes = crate::execution::test_catalog::compile(
            "iottwinmaker",
            "2021-11-29",
            &["ListWorkspaces"],
            None,
            |_, policy| {
                policy.projection = if projected {
                    Some(ResourceProjection::SensitiveDigest(MemberPath::new(
                        "workspaceId",
                    )?))
                } else {
                    None
                };
                Ok(())
            },
        )?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let (lease, store, database) = lease(&catalog).await?;
        let (baseline, selected) = select_row(&catalog, &lease)?;
        let mut expected = inventory_core::record::ValueRef::Map(baseline.root()).to_value()?;
        if projected {
            let field = fixture::plan(&catalog, "iottwinmaker", "ListWorkspaces")?
                .projection()
                .ok_or("projection absent")?
                .protected_path()
                .first()
                .copied()
                .ok_or("projection path empty")?;
            let Value::Map(fields) = &mut expected else {
                return Err("row is not a map".into());
            };
            fields.insert(
                Key::Field(field),
                Value::Text(
                    "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                        .into(),
                ),
            );
        }
        assert_eq!(selected.as_bytes(), Record::encode(&expected)?.as_bytes());
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}
