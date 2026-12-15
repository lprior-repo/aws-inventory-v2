use super::*;
use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};
impl<'a, 'catalog> Scenario<'a, 'catalog> {
    pub async fn new(catalog: &'a RuntimeCatalog<'catalog>, name: &str) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        Ok(Self {
            catalog,
            database,
            store,
            sweep: SweepId::new(name.to_owned())?,
            account: AccountId::parse("123456789012")?,
            home: RegionId::parse("us-east-1")?,
            consumers: ConsumerIndex::build(catalog)?,
        })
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
        let mut works = Vec::new();
        if plan.branches().is_empty() {
            let base = input::root_bindings(plan, Some(&self.account), Some(&region))?;
            works.push(WorkSpec::new(
                self.sweep.clone(),
                scope,
                None,
                base.into_bytes(),
            )?);
        } else {
            for branch in plan.branches() {
                let base = routing::branch_bindings(plan, branch, &self.account, &region)?;
                works.push(WorkSpec::new(
                    self.sweep.clone(),
                    scope.clone().with_branch(branch.discriminator.clone())?,
                    None,
                    base.into_bytes(),
                )?);
            }
        }
        self.store.seed_works(&works).await?;
        Ok(())
    }

    pub async fn claim(&self) -> TestResult<WorkLease> {
        self.store
            .claim(&self.sweep, 1001, 10_000)
            .await?
            .ok_or_else(|| "expected page work absent".into())
    }

    pub async fn request(
        &self,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
    ) -> TestResult<(Record, http::Request<bytes::Bytes>)> {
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
                value: inventory_core::record::Value::Int(i64::from(size.max)),
            });
        }
        let request = input::merge_input(&base, &fields)?;
        let replay = SdkReplay::new([replay_response(plan)?]).await?;
        let context = replay
            .context(region.as_str(), plan.service_name(), plan.operation_name())
            .await?;
        crate::sdk_test_support::invoke(
            self.catalog,
            &context,
            plan.service_name(),
            plan.operation_name(),
            value_from_record(&request)?,
        )
        .await?;
        let mut requests = replay.captured_requests()?.into_iter();
        let captured = requests.next().ok_or("SDK issued no LP fixture request")?;
        if requests.next().is_some() {
            return Err("SDK retried the LP fixture request".into());
        }
        let mut wire = http::Request::new(captured.body);
        *wire.method_mut() = captured.method;
        *wire.uri_mut() = captured.uri;
        *wire.headers_mut() = captured.headers;
        Ok((request, wire))
    }

    pub async fn apply(
        &self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        request: &Record,
        body: Json,
    ) -> TestResult {
        let fields = crate::sdk_test_support::production_fields()?;
        let response = crate::sdk_test_support::record_from_json(&fields, &body)?;
        self.apply_record(catalog, plan, lease, request, response)
            .await
    }

    async fn apply_record(
        &self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        request: &Record,
        response: Record,
    ) -> TestResult {
        let headers = http::HeaderMap::new();
        let next = cursor::Cursor::decode(lease.token())?.next(
            plan.pagination(),
            &response,
            &headers,
            10,
        )?;
        let ancestry = if lease.context().is_empty() {
            DiscoveryContext::empty()
        } else {
            DiscoveryContext::decode(lease.context())?
        };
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
                tags: vec![],
                edges: vec![],
                next_token,
                continuation_digest,
                done,
                observed_at_ms: 1001,
            })
            .await?;
        Ok(())
    }

    pub async fn stored(&self, kind: &str) -> TestResult<(BTreeSet<String>, BTreeSet<Edge>)> {
        assert!(
            self.store.claim(&self.sweep, 1001, 10_000).await?.is_none(),
            "unexpected unconsumed work"
        );
        let reader = crate::test_store::reader(&self.database).await?;
        let nodes: Vec<String> =
            sqlx::query_scalar("SELECT id FROM inventory.resources WHERE kind=$1 ORDER BY id")
                .bind(kind)
                .fetch_all(&reader)
                .await?;
        let edges: Vec<Edge> = sqlx::query_as("SELECT from_id,to_id,relation FROM inventory.edges WHERE from_kind=$1 ORDER BY from_id,to_id,relation").bind(kind).fetch_all(&reader).await?;
        reader.close().await;
        Ok((nodes.into_iter().collect(), edges.into_iter().collect()))
    }
}
impl<'a, 'catalog> Scenario<'a, 'catalog> {
    pub async fn reopen(self, catalog: &RuntimeCatalog<'_>) -> TestResult<Self> {
        let Self {
            catalog: scenario_catalog,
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
            catalog: scenario_catalog,
            database,
            store,
            sweep,
            account,
            home,
            consumers,
        })
    }
}

fn replay_response(plan: &CallablePlan<'_>) -> TestResult<ReplayResponse> {
    use inventory_core::catalog::runtime::RuntimeProtocol;
    let (content_type, body) = match plan.protocol() {
        RuntimeProtocol::AwsJson10 => (
            "application/x-amz-json-1.0",
            bytes::Bytes::from_static(b"{}"),
        ),
        RuntimeProtocol::AwsJson11 => (
            "application/x-amz-json-1.1",
            bytes::Bytes::from_static(b"{}"),
        ),
        RuntimeProtocol::RestJson1 => ("application/json", bytes::Bytes::from_static(b"{}")),
        RuntimeProtocol::RpcV2Cbor => ("application/cbor", bytes::Bytes::from_static(b"\xA0")),
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => (
            "text/xml",
            bytes::Bytes::from(format!("<{}Response/>", plan.operation_name())),
        ),
        RuntimeProtocol::RestXml => (
            "application/xml",
            bytes::Bytes::from(format!("<{}Response/>", plan.operation_name())),
        ),
    };
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static(content_type),
    );
    Ok(ReplayResponse::new(http::StatusCode::OK, headers, body))
}
