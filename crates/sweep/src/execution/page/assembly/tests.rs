use super::*;
mod budget;
use crate::{execution::now_ms, record::policy_dfgk_tests::fixture};
use inventory_core::{
    inventory::{OperationId, Region, ScopeKey, ServiceId},
    record::{Key, Record, Time, Value},
};
use inventory_engine::{
    inventory::{DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry, SweepId, WorkSpec},
    limiter::{ApiError, ApiExecutor, ExecutorConfig},
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct Scenario {
    database: TestDatabase,
    store: PgStore,
    catalog: RuntimeCatalog<'static>,
    sweep: SweepId,
    account: AccountId,
    home: RegionId,
}

impl Scenario {
    async fn new(name: &str) -> TestResult<Self> {
        let catalog = fixture::catalog()?;
        let admin = admin_url()?;
        let database = TestDatabase::create(&admin).await?;
        let store = PgStore::create(
            &DatabaseUrl::parse(database.url())?,
            SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?,
            PgWriteConfig::default(),
        )
        .await?;
        let sweep = SweepId::new(name.to_owned())?;
        let account = AccountId::parse("123456789012")?;
        let home = RegionId::parse("us-east-1")?;
        let scope = ScopeKey::new(
            account.clone(),
            Region::Regional(home.clone()),
            ServiceId::parse("iottwinmaker")?,
            OperationId::parse("ListWorkspaces")?,
            None,
        )?;
        store
            .seed_works(&[WorkSpec::new(sweep.clone(), scope, None, Vec::new())?])
            .await?;
        Ok(Self {
            database,
            store,
            catalog,
            sweep,
            account,
            home,
        })
    }

    async fn lease(&self) -> TestResult<WorkLease> {
        Ok(self
            .store
            .claim(&self.sweep, now_ms()?, 3_600_000)
            .await?
            .ok_or("assembly lease absent")?)
    }

    fn response(&self, count: usize) -> TestResult<call::DecodedResponse> {
        let fields = crate::sdk_test_support::production_fields()?;
        let mut rows = Vec::with_capacity(count);
        for ordinal in 0..count {
            rows.push(Value::Map(BTreeMap::from([
                (
                    production_key(&fields, "workspaceId")?,
                    Value::Text(format!("workspace-{ordinal}")),
                ),
                (
                    production_key(&fields, "arn")?,
                    Value::Text(format!(
                        "arn:aws:iottwinmaker:us-east-1:123456789012:workspace/workspace-{ordinal}"
                    )),
                ),
                (
                    production_key(&fields, "creationDateTime")?,
                    Value::Time(Time::new(0, 0)?),
                ),
                (
                    production_key(&fields, "updateDateTime")?,
                    Value::Time(Time::new(0, 0)?),
                ),
            ])));
        }
        let record = Record::encode(&Value::Map(BTreeMap::from([(
            production_key(&fields, "workspaceSummaries")?,
            Value::List(rows),
        )])))?;
        Ok(call::DecodedResponse {
            http_version: None,
            record,
            headers: http::HeaderMap::new(),
        })
    }

    fn request(&self) -> TestResult<PageRequest> {
        Ok(PageRequest {
            record: Record::encode(&Value::Map(BTreeMap::new()))?,
            region: self.home.clone(),
        })
    }

    async fn assert_atomic(&self) -> TestResult {
        let before = self.store.sweep_summary(&self.sweep).await?;
        assert_eq!(before.resources_observed, 0);
        assert_eq!(before.work_pending, 1);
        assert_eq!(before.complete_scopes, 0);
        tokio::task::yield_now().await;
        assert_eq!(self.store.sweep_summary(&self.sweep).await?, before);
        Ok(())
    }
}

fn production_key(fields: &catalog_tool::smithy::Registry, name: &str) -> TestResult<Key> {
    fields
        .id(name)
        .map(Key::Field)
        .ok_or_else(|| format!("production field {name} absent").into())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_large_real_workspace_page_when_projected_then_heartbeat_runs_between_bounded_chunks_and_ordinals_remain_absolute()
-> TestResult {
    let scenario = Scenario::new("large-page-heartbeat").await?;
    let lease = scenario.lease().await?;
    let plan = fixture::plan(&scenario.catalog, "iottwinmaker", "ListWorkspaces")?;
    let consumers = ConsumerIndex::build(&scenario.catalog)?;
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let context = Context {
        catalog: &scenario.catalog,
        account: &scenario.account,
        home: &scenario.home,
        executor: &executor,
        consumers: &consumers,
        max_pages: 10,
    };
    let response = scenario.response(4096)?;
    let request = scenario.request()?;
    let ancestry = DiscoveryContext::empty();
    let selected = record::item_records(&response.record, plan.items())?;
    let boundary_row = resource_projection::project(
        plan,
        selected
            .get(ROWS_PER_CHECKPOINT)
            .ok_or("chunk-boundary row absent")?,
    )?;
    let expected_boundary = ancestry
        .push(inventory_core::inventory::DiscoveryFrame::project(
            &inventory_core::inventory::DiscoveryFrameIdentity {
                service: lease.scope().service().clone(),
                operation: lease.scope().operation().clone(),
                ordinal: u32::try_from(ROWS_PER_CHECKPOINT)?,
                branch: None,
            },
            plan.context_projection(),
            &boundary_row,
            &response.record,
            &request.record,
        )?)?
        .discriminator()?;
    drop(selected);
    let done = AtomicBool::new(false);
    let beats = AtomicUsize::new(0);
    let assembly = async {
        let result = prepare(
            PageSource {
                context: &context,
                lease: &lease,
                plan,
                request: &request,
                ancestry: &ancestry,
            },
            cursor::Cursor::decode(None)?,
            response,
        )
        .await;
        done.store(true, Ordering::SeqCst);
        result
    };
    let heartbeat = async {
        while !done.load(Ordering::SeqCst) {
            beats.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
        }
    };
    let (parts, ()) = tokio::join!(assembly, heartbeat);
    let resolved_parts = parts?;
    assert!(
        beats.load(Ordering::SeqCst) >= 4096 / 32,
        "large page exceeded the declared 32-row cooperative chunk budget"
    );
    assert_eq!(resolved_parts.observations.len(), 4096);
    assert_eq!(resolved_parts.children.len(), 4096);
    let unique = resolved_parts
        .children
        .iter()
        .map(|work| work.scope().context().map(|hash| *hash.as_bytes()))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        unique.len(),
        4096,
        "chunk-local ordinals collided across one page"
    );
    assert_eq!(
        resolved_parts
            .children
            .get(ROWS_PER_CHECKPOINT)
            .ok_or("chunk-boundary child absent")?
            .scope()
            .context(),
        Some(expected_boundary),
        "ordinal restarted at the next chunk"
    );
    assert!(resolved_parts.next.is_none());
    scenario.assert_atomic().await?;
    scenario.store.close().await;
    scenario.database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_large_page_when_heartbeat_requests_cancellation_then_projection_stops_without_partial_resource_or_cursor_commit()
-> TestResult {
    let scenario = Scenario::new("large-page-cancel").await?;
    let lease = scenario.lease().await?;
    let plan = fixture::plan(&scenario.catalog, "iottwinmaker", "ListWorkspaces")?;
    let consumers = ConsumerIndex::build(&scenario.catalog)?;
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let context = Context {
        catalog: &scenario.catalog,
        account: &scenario.account,
        home: &scenario.home,
        executor: &executor,
        consumers: &consumers,
        max_pages: 10,
    };
    let response = scenario.response(4096)?;
    let request = scenario.request()?;
    let ancestry = DiscoveryContext::empty();
    let cancel = async {
        for _ in 0..8 {
            tokio::task::yield_now().await;
        }
        executor.cancel();
    };
    let (result, ()) = tokio::join!(
        prepare(
            PageSource {
                context: &context,
                lease: &lease,
                plan,
                request: &request,
                ancestry: &ancestry,
            },
            cursor::Cursor::decode(None)?,
            response,
        ),
        cancel
    );
    assert!(matches!(result, Err(SweepError::Api(ApiError::Cancelled))));
    scenario.assert_atomic().await?;
    scenario.store.close().await;
    scenario.database.finish().await?;
    Ok(())
}
