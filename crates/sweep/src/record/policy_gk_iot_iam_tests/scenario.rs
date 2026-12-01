use super::*;
use crate::execution::page::{
    child::{
        Context,
        policy_dfgk_tests::{project_children, projected_references},
    },
    consumer_index::ConsumerIndex,
};
use crate::test_store;
use inventory_core::inventory::{DiscoveryContext, OperationId, ScopeKey, ServiceId};
use inventory_engine::inventory::{
    PageCommit, PgStore, SchemaRegistry, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::TestDatabase;
use sqlx::PgPool;

pub(super) struct Scenario {
    pub database: TestDatabase,
    pub store: PgStore,
    pub sweep: SweepId,
    pub account: AccountId,
    pub home: RegionId,
    last_request: std::sync::Mutex<Option<crate::sdk_test_support::CapturedRequest>>,
}

impl Scenario {
    pub async fn new(catalog: &RuntimeCatalog<'_>, name: &str) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = test_store::create(registry).await?;
        Ok(Self {
            database,
            store,
            sweep: SweepId::new(name.to_owned())?,
            account: AccountId::parse("123456789012")?,
            home: RegionId::parse("us-east-1")?,
            last_request: std::sync::Mutex::new(None),
        })
    }

    pub async fn reopen(self) -> TestResult<Self> {
        let Self {
            database,
            store,
            sweep,
            account,
            home,
            last_request,
        } = self;
        store.close().await;
        let store = test_store::open(&database).await?;
        Ok(Self {
            database,
            store,
            sweep,
            account,
            home,
            last_request,
        })
    }

    pub async fn finish(self) -> TestResult {
        self.store.close().await;
        self.database.finish().await?;
        Ok(())
    }

    pub async fn seed(&self, plan: &CallablePlan<'_>) -> TestResult {
        let region = if plan.scope() == PlanScope::Account {
            Region::Global
        } else {
            Region::Regional(self.home.clone())
        };
        let scope = ScopeKey::new(
            self.account.clone(),
            region.clone(),
            ServiceId::parse(plan.service_name())?,
            OperationId::parse(plan.operation_name())?,
            None,
        )?;
        let input = input::root_bindings(plan, Some(&self.account), Some(&region))?;
        self.store
            .seed_works(&[WorkSpec::new(
                self.sweep.clone(),
                scope,
                None,
                input.into_bytes(),
            )?])
            .await?;
        Ok(())
    }

    pub async fn claim(&self, operation: &str) -> TestResult<WorkLease> {
        let lease = self
            .store
            .claim(&self.sweep, 1000, 10000)
            .await?
            .ok_or("expected durable work absent")?;
        assert_eq!(
            lease.scope().operation().as_str(),
            operation,
            "unexpected operation scheduled"
        );
        Ok(lease)
    }

    pub fn request(
        &self,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
    ) -> TestResult<Record> {
        let base = Record::from_bytes(lease.bindings().to_vec())?;
        let cursor = cursor::Cursor::decode(lease.token())?;
        let mut fields = cursor.request_fields(plan.pagination())?;
        if let Some(size) = plan.pagination().page_size.as_ref() {
            fields.push(input::InputField {
                path: size.path.clone(),
                value: Value::Int(i64::from(size.max)),
            });
        }
        Ok(input::merge_input(&base, &fields)?)
    }

    pub fn last_request(&self) -> TestResult<crate::sdk_test_support::CapturedRequest> {
        self.last_request
            .lock()
            .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })?
            .clone()
            .ok_or_else(|| "SDK request capture absent".into())
    }

    pub async fn apply(
        &self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        request: &Record,
        body: &[u8],
    ) -> TestResult<crate::sdk_test_support::CapturedRequest> {
        let region =
            routing::request_region(plan, lease.scope().region(), &self.home, lease.scope().branch())?;
        let (sdk_page, wire) = crate::sdk_test_support::invoke_replay_result(
            plan,
            region.as_str(),
            request,
            body.to_vec(),
        )
        .await?;
        *self
            .last_request
            .lock()
            .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })? =
            Some(wire.clone());
        let response = sdk_page?.record;
        let branch = routing::execution_branch(plan, lease.scope().branch())?;
        for row in item_records(&response, plan.items())? {
            if !crate::row_policy::selected(plan, branch, &row, request, &response)? {
                return Err("row policy filtered a row from a filter-free IoT/IAM plan".into());
            }
        }
        let next = cursor::Cursor::decode(lease.token())?.next(
            plan.pagination(),
            &response,
            &http::HeaderMap::new(),
            10,
        )?;
        let ancestry = DiscoveryContext::decode(lease.context())?;
        let consumers = ConsumerIndex::build(catalog)?;
        let context = Context::new(plan, &self.sweep, &self.account, &self.home, &consumers);
        let (observations, children) = project_children(
            catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &ancestry,
        )?;
        let unresolved = projected_references(
            catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &observations,
        )?;
        let done = next.is_none();
        let (next_token, continuation_digest) = next.map_or((None, None), |advance| {
            (
                Some(advance.cursor.into_bytes()),
                advance.continuation_digest,
            )
        });
        self.store
            .commit_page(PageCommit {
                lease,
                observations,
                unresolved,
                children,
                tags: Vec::new(),
                edges: Vec::new(),
                next_token,
                continuation_digest,
                done,
                observed_at_ms: 1001,
            })
            .await?;
        Ok(wire)
    }

    pub async fn reader(&self) -> TestResult<PgPool> {
        test_store::reader(&self.database).await
    }

    pub async fn assert_nodes(
        &self,
        kind: &str,
        expected: usize,
    ) -> TestResult<Vec<(String, String, String)>> {
        let reader = self.reader().await?;
        let nodes: Vec<(String, String, String)> =
            sqlx::query_as("SELECT account,region,id FROM resources WHERE kind=$1 ORDER BY id")
                .bind(kind)
                .fetch_all(&reader)
                .await?;
        assert_eq!(nodes.len(), expected, "wrong durable node count for {kind}");
        for (account, region, id) in &nodes {
            assert_eq!(account, "123456789012");
            let key = inventory_core::inventory::ResourceKey {
                account: AccountId::parse(account)?,
                region: Region::parse(region)?,
                kind: inventory_core::inventory::Kind::parse(kind)?,
                id: inventory_core::inventory::ResourceId::parse(id)?,
            };
            assert!(
                crate::test_store::projection_resource(&self.store, &key)
                    .await?
                    .is_some(),
                "graph projection resource missing"
            );
        }
        reader.close().await;
        Ok(nodes)
    }
}

pub(super) fn xml(operation: &str, result: &str) -> Vec<u8> {
    format!("<{operation}Response xmlns=\"https://iam.amazonaws.com/doc/2010-05-08/\"><{operation}Result>{result}</{operation}Result></{operation}Response>").into_bytes()
}

pub(super) fn request_contains(
    wire: &crate::sdk_test_support::CapturedRequest,
    expected: &str,
) -> TestResult {
    let body = std::str::from_utf8(&wire.body)?;
    assert!(
        wire.uri.to_string().contains(expected) || body.contains(expected),
        "request did not contain {expected}: {body}"
    );
    Ok(())
}
