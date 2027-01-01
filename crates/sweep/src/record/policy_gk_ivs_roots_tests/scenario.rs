use super::*;
use crate::execution::page::child::policy_dfgk_tests::{project_children, projected_references};
use crate::record;
use crate::test_store;
use inventory_engine::inventory::{
    PageCommit, PgStore, SchemaRegistry, SweepId, WorkLease, WorkSpec,
};
use inventory_harness::postgres::TestDatabase;
use sqlx::PgPool;
mod assertions;

pub(super) struct Scenario {
    pub database: TestDatabase,
    pub store: PgStore,
    pub sweep: SweepId,
    pub account: AccountId,
    pub home: RegionId,
}

fn verify_wire(
    wire: &crate::sdk_test_support::CapturedRequest,
    page: usize,
    plan: &CallablePlan<'_>,
    region: &RegionId,
) -> TestResult {
    let expected = match page {
        0 => json!({}),
        1 => json!({"nextToken":"second"}),
        2 => json!({"nextToken":"third"}),
        _ => return Err("unexpected IVS request page".into()),
    };
    assert_eq!(wire.method, http::Method::POST);
    assert_eq!(wire.uri.path(), format!("/{}", plan.operation_name()));
    assert_eq!(wire.uri.query(), None);
    assert_eq!(serde_json::from_slice::<Json>(&wire.body)?, expected);
    let authorization = wire
        .headers
        .get(http::header::AUTHORIZATION)
        .ok_or("IVS SDK authorization header absent")?
        .to_str()?;
    assert!(
        authorization.contains(&format!("/{}/", region.as_str())),
        "IVS SDK signing scope must use the routed region"
    );
    Ok(())
}

impl Scenario {
    pub async fn new(catalog: &RuntimeCatalog<'_>, case: &cases::Case) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = test_store::create(registry).await?;
        Ok(Self {
            database,
            store,
            sweep: SweepId::new(case.operation.to_owned())?,
            account: AccountId::parse("123456789012")?,
            home: RegionId::parse("us-east-1")?,
        })
    }

    pub async fn seed(&self, catalog: &RuntimeCatalog<'_>, case: &cases::Case) -> TestResult {
        let plan = catalog
            .lookup("ivs", case.operation)
            .ok_or("IVS root plan absent")?;
        assert_eq!(plan.kind().as_str(), case.kind);
        assert_eq!(plan.scope(), PlanScope::Region);
        assert_eq!(
            plan.bindings().len(),
            0,
            "unfiltered list must not depend on a parent"
        );
        let region = Region::Regional(self.home.clone());
        let scope = ScopeKey::new(
            self.account.clone(),
            region.clone(),
            ServiceId::parse("ivs")?,
            OperationId::parse(case.operation)?,
            None,
        )?;
        let base = input::root_bindings(plan, Some(&self.account), Some(&region))?;
        self.store
            .seed_works(&[WorkSpec::new(
                self.sweep.clone(),
                scope,
                None,
                base.into_bytes(),
            )?])
            .await?;
        Ok(())
    }

    pub async fn claim(&self, case: &cases::Case, at: i64) -> TestResult<WorkLease> {
        let lease = self
            .store
            .claim(&self.sweep, at, 300_000)
            .await?
            .ok_or("IVS root work absent")?;
        assert_eq!(lease.scope().operation().as_str(), case.operation);
        assert_eq!(lease.scope().service().as_str(), "ivs");
        assert_eq!(lease.scope().parent(), None);
        Ok(lease)
    }

    pub async fn reopen(self) -> TestResult<Self> {
        let Self {
            database,
            store,
            sweep,
            account,
            home,
        } = self;
        store.close().await;
        let resolved_store = test_store::open(&database).await?;
        Ok(Self {
            database,
            store: resolved_store,
            sweep,
            account,
            home,
        })
    }

    fn request(&self, plan: &CallablePlan<'_>, lease: &WorkLease) -> TestResult<Record> {
        let cursor = cursor::Cursor::decode(lease.token())?;
        let fields = cursor.request_fields(plan.pagination())?;
        let base = Record::from_bytes(lease.bindings().to_vec())?;
        Ok(input::merge_input(&base, &fields)?)
    }

    pub async fn apply(
        &self,
        catalog: &RuntimeCatalog<'_>,
        case: &cases::Case,
        lease: WorkLease,
        page: usize,
        body: Json,
        at: i64,
    ) -> TestResult<crate::sdk_test_support::CapturedRequest> {
        let plan = catalog
            .lookup("ivs", case.operation)
            .ok_or("IVS leased plan absent")?;
        let region = routing::request_region(
            plan,
            lease.scope().region(),
            &self.home,
            lease.scope().branch(),
        )?;
        let request = self.request(plan, &lease)?;
        let endpoint = routing::resolve(plan, &region)?;
        let endpoint_uri = http::Uri::try_from(endpoint.url.as_str())?;
        assert_eq!(
            endpoint_uri.host(),
            Some("ivs.us-east-1.amazonaws.com"),
            "IVS root must resolve to the expected regional endpoint"
        );
        let (sdk_page, wire) = crate::sdk_test_support::invoke_replay(
            &catalog,
            plan,
            region.as_str(),
            &request,
            serde_json::to_vec(&body)?,
        )
        .await?;
        verify_wire(&wire, page, plan, &region)?;
        let response = sdk_page.record;
        for row in record::item_records(&response, plan.items())? {
            assert!(
                crate::row_policy::selected(plan, None, &row, &request, &response)?,
                "unfiltered IVS root unexpectedly suppresses owned rows"
            );
        }
        let consumers = ConsumerIndex::build(catalog)?;
        let context = child::Context::new(plan, &self.sweep, &self.account, &self.home, &consumers);
        let ancestry = DiscoveryContext::decode(lease.context())?;
        let (observations, children) = project_children(
            catalog,
            &context,
            lease.scope(),
            &request,
            &response,
            &ancestry,
        )?;
        assert_eq!(
            children.len(),
            0,
            "metadata root must not feed secret, content, or detail calls"
        );
        assert_eq!(observations.len(), if page == 0 { 0 } else { 1 });
        let unresolved = projected_references(
            catalog,
            &context,
            lease.scope(),
            &request,
            &response,
            &observations,
        )?;
        assert_eq!(unresolved.len(), 0);
        let tag_plan = plan.tags().ok_or("IVS root tags are not compiled")?;
        let tags = observations
            .iter()
            .map(|observation| {
                record::tag_observation(observation.record(), observation.key(), tag_plan)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let next = cursor::Cursor::decode(lease.token())?.next(
            plan.pagination(),
            &response,
            &http::HeaderMap::new(),
            10,
        )?;
        let done = next.is_none();
        assert_eq!(
            done,
            page == 2,
            "empty pages must preserve the native token"
        );
        let (next_token, continuation_digest) = next.map_or((None, None), |inner_next| {
            (
                Some(inner_next.cursor.into_bytes()),
                inner_next.continuation_digest,
            )
        });
        self.store
            .commit_page(PageCommit {
                lease,
                observations,
                children,
                unresolved,
                tags,
                edges: Vec::new(),
                next_token,
                continuation_digest,
                done,
                observed_at_ms: at,
            })
            .await?;
        Ok(wire)
    }

    pub async fn finish(self) -> TestResult {
        self.store.close().await;
        self.database.finish().await?;
        Ok(())
    }

    pub async fn reader(&self) -> TestResult<PgPool> {
        test_store::reader(&self.database).await
    }

    pub async fn assert_empty(&self) -> TestResult {
        assert_eq!(
            crate::test_store::projection_resources(&self.store, None, 10).await?,
            Vec::new()
        );
        assert_eq!(
            crate::test_store::projection_edges(&self.store, None, 10)
                .await?
                .edges,
            Vec::new()
        );
        let reader = self.reader().await?;
        for table in [
            "resources",
            "resource_facets",
            "tags",
            "edges",
            "unresolved_refs",
            "scope_outcomes",
        ] {
            let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new("SELECT COUNT(*) FROM \"");
            query.push(table).push("\"");
            let count: i64 = query.build_query_scalar().fetch_one(&reader).await?;
            assert_eq!(count, 0, "rejected/empty page mutated {table}");
        }
        reader.close().await;
        Ok(())
    }
}
