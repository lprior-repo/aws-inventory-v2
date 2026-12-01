use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};
impl<'a, 'c> Scenario<'a, 'c> {
    pub(super) async fn new(
        catalog: &'a RuntimeCatalog<'c>,
        name: &str,
        home: &str,
    ) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        Ok(Self {
            database,
            store,
            sweep: SweepId::new(name.to_owned())?,
            account: AccountId::parse("123456789012")?,
            home: RegionId::parse(home)?,
            consumers: ConsumerIndex::build(catalog)?,
            executor: ApiExecutor::new(ExecutorConfig::default())?,
        })
    }

    pub(super) async fn reopen(self, catalog: &RuntimeCatalog<'_>) -> TestResult<Self> {
        let Self {
            database,
            store,
            sweep,
            account,
            home,
            consumers,
            executor,
        } = self;
        drop(store);
        let store = crate::test_store::open_with_catalog(&database, catalog.raw_bytes()).await?;
        Ok(Self {
            database,
            store,
            sweep,
            account,
            home,
            consumers,
            executor,
        })
    }

    pub(super) async fn seed(&self, plan: &CallablePlan<'_>) -> TestResult {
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
        let base = input::root_bindings(plan, Some(&self.account), Some(&region))?;
        let mut works = Vec::new();
        if plan.branches().is_empty() {
            works.push(WorkSpec::new(
                self.sweep.clone(),
                scope,
                None,
                base.into_bytes(),
            )?);
        } else {
            for branch in plan.branches() {
                let fields = branch
                    .bindings
                    .iter()
                    .map(|binding| match &binding.source {
                        BindingSource::Fixed(value) => Ok(input::InputField {
                            path: binding.path.clone(),
                            value: crate::input::fixed_input::value(value)?,
                        }),
                        _ => Err("unexpected nonfixed branch input".into()),
                    })
                    .collect::<TestResult<Vec<_>>>()?;
                let branch_scope = scope.clone().with_branch(branch.discriminator.clone())?;
                works.push(WorkSpec::new(
                    self.sweep.clone(),
                    branch_scope,
                    None,
                    input::merge_input(&base, &fields)?.into_bytes(),
                )?);
            }
        }
        self.store.seed_works(&works).await?;
        Ok(())
    }

    pub(super) async fn request(
        &self,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
    ) -> TestResult<(Record, Wire)> {
        let region = routing::request_region(
            plan,
            lease.scope().region(),
            &self.home,
            lease.scope().branch(),
        )?;
        let base = Record::from_bytes(lease.bindings().to_vec())?;
        let mut fields =
            cursor::Cursor::decode(lease.token())?.request_fields(plan.pagination())?;
        if let Some(size) = plan.pagination().page_size.as_ref() {
            fields.push(input::InputField {
                path: size.path.clone(),
                value: Value::Int(i64::from(size.max)),
            });
        }
        let request = input::merge_input(&base, &fields)?;
        let replay = SdkReplay::new([ReplayResponse::new(
            http::StatusCode::OK,
            http::HeaderMap::new(),
            bytes::Bytes::new(),
        )])
        .await?;
        let context = replay
            .context(
                region.as_str(),
                plan.service_name(),
                plan.operation_name(),
            )
            .await?;
        let _ = crate::sdk_test_support::invoke(
            &context,
            plan.service_name(),
            plan.operation_name(),
            value_from_record(&request)?,
        )
        .await;
        let mut requests = replay.captured_requests()?.into_iter();
        let captured = requests.next().ok_or("SDK issued no native page request")?;
        if requests.next().is_some() {
            return Err("SDK retried the native page request".into());
        }
        let mut wire = Wire::new(captured.body);
        *wire.method_mut() = captured.method;
        *wire.uri_mut() = captured.uri;
        *wire.headers_mut() = captured.headers;
        Ok((request, wire))
    }

    pub(super) async fn step(
        &self,
        catalog: &RuntimeCatalog<'_>,
        respond: &mut impl FnMut(&CallablePlan<'_>, &WorkLease, &Wire) -> TestResult<Vec<u8>>,
    ) -> TestResult {
        let lease = self
            .store
            .claim(&self.sweep, 1001, 10_000)
            .await?
            .ok_or("expected native page work lost")?;
        self.step_lease(catalog, lease, respond).await
    }

    pub(super) async fn step_lease(
        &self,
        catalog: &RuntimeCatalog<'_>,
        lease: WorkLease,
        respond: &mut impl FnMut(&CallablePlan<'_>, &WorkLease, &Wire) -> TestResult<Vec<u8>>,
    ) -> TestResult {
        let plan = fixture::plan(
            catalog,
            lease.scope().service().as_str(),
            lease.scope().operation().as_str(),
        )?;
        let (request, wire) = self.request(plan, &lease).await?;
        let body = respond(plan, &lease, &wire)?;
        let body: Json = serde_json::from_slice(&body)?;
        let fields = crate::sdk_test_support::production_fields()?;
        let response = crate::call::DecodedResponse {
            http_version: None,
            record: crate::sdk_test_support::record_from_json(&fields, &body)?,
            headers: http::HeaderMap::new(),
        };
        let ancestry = crate::execution::page::preparation::ancestry(
            lease.context(),
            lease.scope().context(),
        )?;
        let request = PageRequest {
            record: request,
            region: routing::request_region(
                plan,
                lease.scope().region(),
                &self.home,
                lease.scope().branch(),
            )?,
        };
        let context = assembly::Context {
            catalog,
            account: &self.account,
            home: &self.home,
            executor: &self.executor,
            consumers: &self.consumers,
            max_pages: 10,
        };
        let parts = assembly::prepare(
            &context,
            &lease,
            plan,
            cursor::Cursor::decode(lease.token())?,
            response,
            &request,
            &ancestry,
        )
        .await?;
        let done = parts.next.is_none();
        let (next_token, continuation_digest) = parts.next.map_or((None, None), |next| {
            (Some(next.cursor.into_bytes()), next.continuation_digest)
        });
        self.store
            .commit_page(PageCommit {
                lease,
                observations: parts.observations,
                children: parts.children,
                unresolved: parts.references,
                tags: parts.tags,
                edges: Vec::new(),
                next_token,
                continuation_digest,
                done,
                observed_at_ms: 1001,
            })
            .await?;
        Ok(())
    }

    pub(super) async fn run(
        &self,
        catalog: &RuntimeCatalog<'_>,
        pages: usize,
        mut respond: impl FnMut(&CallablePlan<'_>, &WorkLease, &Wire) -> TestResult<Vec<u8>>,
    ) -> TestResult {
        for _ in 0..pages {
            self.step(catalog, &mut respond).await?;
        }
        assert!(
            self.store.claim(&self.sweep, 1001, 10_000).await?.is_none(),
            "unexpected extra or unfinished producer"
        );
        Ok(())
    }

    pub(super) async fn saved(&self) -> TestResult<Vec<(String, String, String)>> {
        let reader = crate::test_store::reader(&self.database).await?;
        let rows =
            sqlx::query_as("SELECT kind,id,region FROM inventory.resources ORDER BY kind,id")
                .fetch_all(&reader)
                .await?;
        Ok(rows)
    }

    pub(super) async fn edges(&self) -> TestResult<Vec<(String, String, String, String, String)>> {
        let reader = crate::test_store::reader(&self.database).await?;
        let edges = sqlx::query_as("SELECT from_kind,from_id,to_kind,to_id,relation FROM inventory.edges ORDER BY from_kind,from_id,to_kind,to_id,relation").fetch_all(&reader).await?;
        Ok(edges)
    }
}
