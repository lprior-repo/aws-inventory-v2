mod compilation;
use super::cursor::Cursor;
use crate::{
    execution::{
        page::{child, consumer_index::ConsumerIndex},
        routing,
    },
    input,
};
use catalog_tool::{endpoints, kind_map, overlay, runtime_catalog, smithy};
use compilation::compile;
use inventory_core::{
    catalog::runtime::{CallablePlan, RuntimeCatalog},
    inventory::{
        AccountId, DiscoveryContext, OperationId, Region, RegionId, ResourceKey, ScopeKey,
        ServiceId,
    },
    record::Record,
};
use inventory_engine::inventory::{
    PageCommit, PgStore, SchemaRegistry, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::TestDatabase;
use serde_json::Value as Json;
use std::sync::LazyLock;

pub(super) type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const SERVICES: &[(&str, &str, &[&str])] = &[
    (
        "iotsitewise",
        "2019-12-02",
        &[
            "ListPortals",
            "ListProjects",
            "ListDashboards",
            "ListAccessPolicies",
            "ListWorkspaces",
            "ListApplications",
            "ListDatasets",
            "ListPipelines",
            "ListTasks",
            "ListTimeSeries",
            "GetAssetPropertyValue",
            "ExecuteQuery",
            "DescribeDashboard",
            "ListPipelineExecutions",
        ],
    ),
    (
        "iottwinmaker",
        "2021-11-29",
        &[
            "ListWorkspaces",
            "ListScenes",
            "ListSyncJobs",
            "GetScene",
            "GetPropertyValue",
            "ExecuteQuery",
            "ListComponentTypes",
        ],
    ),
];
#[derive(Debug)]
struct CatalogCompileError(String);

impl std::fmt::Display for CatalogCompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CatalogCompileError {}

static CATALOG: LazyLock<Result<Vec<u8>, CatalogCompileError>> =
    LazyLock::new(|| compile().map_err(|error| CatalogCompileError(error.to_string())));

pub(super) fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    match &*CATALOG {
        Ok(bytes) => Ok(RuntimeCatalog::from_bytes(bytes)?),
        Err(error) => Err(format!("pinned SiteWise consumer fixture failed: {error}").into()),
    }
}

pub(super) fn plan<'a, 'c>(
    catalog: &'a RuntimeCatalog<'c>,
    service: &str,
    operation: &str,
) -> TestResult<&'a CallablePlan<'c>> {
    catalog
        .lookup(service, operation)
        .ok_or_else(|| format!("missing production plan {service}.{operation}").into())
}

pub(super) struct Scenario<'a, 'c> {
    database: TestDatabase,
    pub store: PgStore,
    pub sweep: SweepId,
    pub account: AccountId,
    pub home: RegionId,
    consumers: ConsumerIndex<'a, 'c>,
    last_request: std::sync::Mutex<Option<crate::sdk_test_support::CapturedRequest>>,
}

impl<'a, 'c> Scenario<'a, 'c> {
    pub async fn new(catalog: &'a RuntimeCatalog<'c>, name: &str) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        Ok(Self {
            database,
            store,
            sweep: SweepId::new(name.to_owned())?,
            account: AccountId::parse("123456789012")?,
            home: RegionId::parse("us-east-1")?,
            consumers: ConsumerIndex::build(catalog)?,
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
            consumers,
            last_request,
        } = self;
        store.close().await;
        let resolved_store = crate::test_store::open(&database).await?;
        Ok(Self {
            database,
            store: resolved_store,
            sweep,
            account,
            home,
            consumers,
            last_request,
        })
    }

    pub async fn seed(&self, plan: &CallablePlan<'_>) -> TestResult {
        let region = Region::Regional(self.home.clone());
        let scope = ScopeKey::new(
            self.account.clone(),
            region.clone(),
            ServiceId::parse(plan.service_name())?,
            OperationId::parse(plan.operation_name())?,
            None,
        )?;
        if plan.branches().is_empty() {
            let base = input::root_bindings(plan, Some(&self.account), Some(&region))?;
            self.store
                .seed_works(&[WorkSpec::new(
                    self.sweep.clone(),
                    scope,
                    None,
                    base.into_bytes(),
                )?])
                .await?;
        } else {
            self.seed_branch_works(plan, &scope, &region).await?;
        }
        Ok(())
    }

    async fn seed_branch_works(
        &self,
        plan: &CallablePlan<'_>,
        scope: &ScopeKey,
        region: &Region,
    ) -> TestResult {
        for branch in plan.branches() {
            if input::requires_parent_branch(plan, Some(branch)) {
                continue;
            }
            let base = routing::branch_bindings(plan, branch, &self.account, region)?;
            self.store
                .seed_works(&[WorkSpec::new(
                    self.sweep.clone(),
                    scope.clone().with_branch(branch.discriminator.clone())?,
                    None,
                    base.into_bytes(),
                )?])
                .await?;
        }
        Ok(())
    }

    pub fn request(&self, plan: &CallablePlan<'_>, lease: &WorkLease) -> TestResult<Record> {
        let base = Record::from_bytes(lease.bindings().to_vec())?;
        let cursor = Cursor::decode(lease.token())?;
        let fields = cursor.request_fields(plan.pagination())?;
        Ok(input::merge_input(&base, &fields)?)
    }

    pub fn last_request(&self) -> TestResult<crate::sdk_test_support::CapturedRequest> {
        self.last_request
            .lock()
            .map_err(|error| std::io::Error::other(error.to_string()))?
            .clone()
            .ok_or_else(|| "SDK request capture absent".into())
    }

    pub async fn apply(
        &mut self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        request: &Record,
        body: Json,
    ) -> TestResult<Vec<ResourceKey>> {
        let region = routing::request_region(
            plan,
            lease.scope().region(),
            &self.home,
            lease.scope().branch(),
        )?;
        let (sdk_page, wire) = crate::sdk_test_support::invoke_replay_result(
            catalog,
            plan,
            region.as_str(),
            request,
            serde_json::to_vec(&body)?,
        )
        .await?;
        *self
            .last_request
            .lock()
            .map_err(|error| std::io::Error::other(error.to_string()))? = Some(wire);
        let response = sdk_page?.record;
        let ancestry = DiscoveryContext::decode(lease.context())?;
        let context = child::Context::new(
            plan,
            &self.sweep,
            &self.account,
            &self.home,
            &self.consumers,
        );
        let (observations, children) = child::policy_dfgk_tests::project_children(
            catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &ancestry,
        )?;
        let unresolved = child::policy_dfgk_tests::projected_references(
            catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &observations,
        )?;
        let keys = observations
            .iter()
            .map(|observation| observation.key().clone())
            .collect();
        let next = Cursor::decode(lease.token())?.next(
            plan.pagination(),
            &response,
            &http::HeaderMap::new(),
            10,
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
                children,
                unresolved,
                edges: Vec::new(),
                tags: Vec::new(),
                next_token,
                continuation_digest,
                done,
                observed_at_ms: 1001,
            })
            .await?;
        let store = crate::test_store::open(&self.database).await?;
        let previous = std::mem::replace(&mut self.store, store);
        previous.close().await;
        Ok(keys)
    }

    pub async fn reader(&self) -> TestResult<sqlx::PgPool> {
        crate::test_store::reader(&self.database).await
    }

    pub async fn finish(self) -> TestResult {
        self.store.close().await;
        self.database.finish().await?;
        Ok(())
    }
}
