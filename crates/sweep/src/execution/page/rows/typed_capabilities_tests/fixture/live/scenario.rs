use super::*;
use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};

struct ApplyFixture<'a> {
    store: &'a PgStore,
    lease: WorkLease,
    plan: &'a CallablePlan<'a>,
    cursor: cursor::Cursor,
    response: Record,
    request: PageRequest,
}

impl Scenario {
    pub async fn new(service: &str, operation: &str) -> TestResult<Self> {
        Self::new_region(service, operation, "us-east-1").await
    }

    pub async fn new_region(service: &str, operation: &str, region: &str) -> TestResult<Self> {
        let catalog = RuntimeCatalog::from_bytes(bytes()?)?;
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        let sweep = SweepId::new("typed-native-pages".into())?;
        let account = AccountId::parse("123456789012")?;
        let home = RegionId::parse(region)?;
        let mut work = Vec::new();
        for plan in catalog.plans() {
            if plan.service_name() == service {
                draining::append_plan_work(
                    &draining::RootScopeInput {
                        account: &account,
                        home: &home,
                        sweep: &sweep,
                        regions: &[Region::Regional(home.clone())],
                    },
                    plan,
                    &mut work,
                )?;
            }
        }
        assert_eq!(
            work.len(),
            1,
            "only the native producer root may be admitted"
        );
        assert_eq!(
            work.first()
                .ok_or("root admission empty")?
                .scope()
                .operation()
                .as_str(),
            operation
        );
        store.seed_works(&work).await?;
        store.close().await;
        Ok(Self {
            database,
            catalog,
            sweep,
            service: service.into(),
            account,
            home,
        })
    }

    pub async fn run(
        &self,
        mut response: impl FnMut(NativePage<'_, '_>) -> TestResult<serde_json::Value>,
    ) -> TestResult {
        for _ in 0..32 {
            let store =
                crate::test_store::open_with_catalog(&self.database, self.catalog.raw_bytes())
                    .await?;
            let Some(lease) = store.claim(&self.sweep, now_ms()?, 60_000).await? else {
                store.close().await;
                return Ok(());
            };
            let plan = self
                .catalog
                .lookup(&self.service, lease.scope().operation().as_str())
                .ok_or("leased native plan absent")?;
            let base = Record::from_bytes(lease.bindings().to_vec())?;
            let cursor = cursor::Cursor::decode(lease.token())?;
            let mut fields = cursor.request_fields(plan.pagination())?;
            if let Some(size) = plan.pagination().page_size.as_ref() {
                fields.push(input::InputField {
                    path: size.path.clone(),
                    value: size.value(),
                });
            }
            let request = input::merge_input(&base, &fields)?;
            let routed = routing::request_region(
                plan,
                lease.scope().region(),
                &self.home,
                lease.scope().branch(),
            )?;
            let replay = SdkReplay::new([ReplayResponse::new(
                http::StatusCode::OK,
                http::HeaderMap::new(),
                bytes::Bytes::new(),
            )])
            .await?;
            let context = replay.context(routed.as_str()).await?;
            crate::sdk_test_support::invoke(
                &self.catalog,
                &context,
                plan.service_name(),
                plan.operation_name(),
                value_from_record(&request)?,
            )
            .await?;
            let mut requests = replay.captured_requests()?.into_iter();
            let captured = requests.next().ok_or("SDK issued no native page request")?;
            if requests.next().is_some() {
                return Err("SDK retried the native page request".into());
            }
            let mut wire = http::Request::new(captured.body);
            *wire.method_mut() = captured.method;
            *wire.uri_mut() = captured.uri;
            *wire.headers_mut() = captured.headers;
            let body = response(NativePage {
                plan,
                lease: &lease,
                request: &request,
                wire: &wire,
            })?;
            let resolved_fields = crate::sdk_test_support::production_fields()?;
            let record = crate::sdk_test_support::record_from_json(&resolved_fields, &body)?;
            self.apply(
                ApplyFixture { store: &store, lease, plan, cursor, response: record, request: PageRequest { record: request, region: routed } },
            )
            .await?;
            store.close().await;
        }
        Err("native page queue exceeded its finite scenario bound".into())
    }

    async fn apply(&self, fixture: ApplyFixture<'_>) -> TestResult {
        let store = fixture.store;
        let lease = fixture.lease;
        let plan = fixture.plan;
        let cursor = fixture.cursor;
        let response = fixture.response;
        let request = fixture.request;
        let consumers = ConsumerIndex::build(&self.catalog)?;
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        let context = assembly::Context {
            catalog: &self.catalog,
            account: &self.account,
            home: &self.home,
            executor: &executor,
            consumers: &consumers,
            max_pages: 10,
        };
        let ancestry = preparation::ancestry(lease.context(), lease.scope().context())?;
        let inner_response = call::DecodedResponse {
            http_version: None,
            record: response,
            headers: http::HeaderMap::new(),
        };
        let parts = assembly::prepare(
            assembly::PageSource {
                context: &context,
                lease: &lease,
                plan,
                request: &request,
                ancestry: &ancestry,
            },
            cursor,
            inner_response,
        )
        .await?;
        let done = parts.next.is_none();
        let continuation_digest = parts
            .next
            .as_ref()
            .and_then(|next| next.continuation_digest);
        store
            .commit_page(PageCommit {
                lease,
                observations: parts.observations,
                unresolved: parts.references,
                edges: Vec::new(),
                tags: parts.tags,
                children: parts.children,
                done,
                continuation_digest,
                next_token: parts.next.map(|next| next.cursor.into_bytes()),
                observed_at_ms: now_ms()?,
            })
            .await?;
        Ok(())
    }

    pub async fn keys(&self, kind: &str) -> TestResult<Vec<(String, String, String, String)>> {
        let reader = crate::test_store::reader(&self.database).await?;
        let keys = sqlx::query_as(
            r#"SELECT account,region,kind,id FROM inventory.resources WHERE kind=$1 ORDER BY id COLLATE "C""#,
        )
        .bind(kind)
        .fetch_all(&reader)
        .await?;
        reader.close().await;
        Ok(keys)
    }

    pub async fn edges(
        &self,
        kind: &str,
    ) -> TestResult<
        Vec<(
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            String,
        )>,
    > {
        let reader = crate::test_store::reader(&self.database).await?;
        let edges = sqlx::query_as(
            r#"SELECT from_account,from_region,from_kind,from_id,to_account,to_region,to_kind,to_id,relation FROM inventory.edges WHERE from_kind=$1 ORDER BY from_id COLLATE "C",to_id COLLATE "C",relation COLLATE "C""#,
        )
        .bind(kind)
        .fetch_all(&reader)
        .await?;
        reader.close().await;
        Ok(edges)
    }
}
