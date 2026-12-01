use super::*;
use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};
impl<'a, 'catalog> Scenario<'a, 'catalog> {
    pub(super) async fn new(catalog: &'a RuntimeCatalog<'catalog>) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        Ok(Self {
            database,
            store,
            sweep: SweepId::new("gk-children".into())?,
            account: AccountId::parse("123456789012")?,
            home: RegionId::parse("us-east-1")?,
            consumers: ConsumerIndex::build(catalog)?,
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
        })
    }

    pub(super) async fn seed(&self, plan: &CallablePlan<'_>) -> TestResult {
        let region = Region::Regional(self.home.clone());
        let scope = ScopeKey::new(
            self.account.clone(),
            region.clone(),
            ServiceId::parse(plan.service_name())?,
            OperationId::parse(plan.operation_name())?,
            None,
        )?;
        let bindings = input::root_bindings(plan, Some(&self.account), Some(&region))?;
        let work = WorkSpec::new(self.sweep.clone(), scope, None, bindings.into_bytes())?;
        self.store.seed_works(&[work]).await?;
        Ok(())
    }

    pub(super) async fn request(
        &self,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
    ) -> TestResult<(Record, String)> {
        let region = routing::request_region(
            plan,
            lease.scope().region(),
            &self.home,
            lease.scope().branch(),
        )?;
        let base = Record::from_bytes(lease.bindings().to_vec())?;
        let restored = cursor::Cursor::decode(lease.token())?;
        let mut fields = restored.request_fields(plan.pagination())?;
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
            .context(region.as_str(), plan.service_name(), plan.operation_name())
            .await?;
        crate::sdk_test_support::invoke(
            &context,
            plan.service_name(),
            plan.operation_name(),
            value_from_record(&request)?,
        )
        .await?;
        let mut requests = replay.captured_requests()?.into_iter();
        let captured = requests.next().ok_or("SDK issued no child page request")?;
        if requests.next().is_some() {
            return Err("SDK retried the child page request".into());
        }
        Ok((
            request,
            format!(
                "{} {}",
                captured.uri,
                String::from_utf8_lossy(&captured.body)
            ),
        ))
    }

    pub(super) async fn apply(
        &self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        request: &Record,
        body: Json,
        expected_children: usize,
    ) -> TestResult {
        let fields = crate::sdk_test_support::production_fields()?;
        let response = crate::sdk_test_support::record_from_json(&fields, &body)?;
        let restored = cursor::Cursor::decode(lease.token())?;
        let next = restored.next(plan.pagination(), &response, &http::HeaderMap::new(), 10)?;
        let branch = routing::execution_branch(plan, lease.scope().branch())?;
        for row in record::item_records(&response, plan.items())? {
            assert!(
                crate::row_policy::selected(plan, branch, &row, request, &response)?,
                "reviewed child rows are never filtered out"
            );
        }
        let ancestry = DiscoveryContext::decode(lease.context())?;
        let expected_context = (!lease.context().is_empty())
            .then(|| ancestry.discriminator())
            .transpose()?;
        assert_eq!(lease.scope().context(), expected_context);
        let context = Context::new(
            plan,
            &self.sweep,
            &self.account,
            &self.home,
            &self.consumers,
        );
        let (observations, children) = project_children(
            catalog,
            &context,
            lease.scope(),
            request,
            &response,
            &ancestry,
        )?;
        assert_eq!(
            children.len(),
            expected_children,
            "unexpected detail or missing child fanout: {}",
            plan.operation_name()
        );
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
                children,
                unresolved,
                tags: Vec::new(),
                edges: Vec::new(),
                next_token,
                continuation_digest,
                done,
                observed_at_ms: 1001,
            })
            .await?;
        Ok(())
    }

    pub(super) async fn reader(&self) -> TestResult<sqlx::PgPool> {
        crate::test_store::reader(&self.database).await
    }
}
