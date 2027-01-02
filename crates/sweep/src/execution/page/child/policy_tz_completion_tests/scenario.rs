use super::super::super::PageParts;
use super::*;
use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};
impl<'a, 'catalog> Scenario<'a, 'catalog> {
    pub(super) async fn new(catalog: &'a RuntimeCatalog<'catalog>, name: &str) -> TestResult<Self> {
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

    pub(super) async fn seed(
        &self,
        catalog: &RuntimeCatalog<'_>,
        service: &str,
        operations: &[&str],
    ) -> TestResult {
        self.store
            .seed_works(&self.root_works(catalog, service, operations)?)
            .await?;
        Ok(())
    }

    pub(super) async fn seed_planned(
        &self,
        catalog: &RuntimeCatalog<'_>,
        service: &str,
        operations: &[&str],
    ) -> TestResult {
        crate::test_store::seed_planned(
            &self.store,
            &self.root_works(catalog, service, operations)?,
        )
        .await
    }

    fn root_works(
        &self,
        catalog: &RuntimeCatalog<'_>,
        service: &str,
        operations: &[&str],
    ) -> TestResult<Vec<WorkSpec>> {
        let mut works = Vec::new();
        for operation in operations {
            let plan = catalog
                .lookup(service, operation)
                .ok_or_else(|| format!("seed plan absent: {service}.{operation}"))?;
            let region = if plan.scope() == PlanScope::Account {
                Region::Global
            } else {
                Region::Regional(self.home.clone())
            };
            let scope = ScopeKey::new(
                self.account.clone(),
                region.clone(),
                ServiceId::parse(service)?,
                OperationId::parse(operation)?,
                None,
            )?;
            let input = input::root_bindings(plan, Some(&self.account), Some(&region))?;
            works.push(WorkSpec::new(
                self.sweep.clone(),
                scope,
                None,
                input.into_bytes(),
            )?);
        }
        Ok(works)
    }

    pub(super) async fn seed_firehose(&self, catalog: &RuntimeCatalog<'_>) -> TestResult {
        self.seed(catalog, "firehose", &["ListDeliveryStreams"])
            .await
    }

    pub(super) async fn request(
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
        let cursor = cursor::Cursor::decode(lease.token())?;
        let mut fields = cursor.request_fields(plan.pagination())?;
        if let Some(size) = plan.pagination().page_size.as_ref() {
            fields.push(input::InputField {
                path: size.path.clone(),
                value: Value::Int(i64::from(size.max)),
            });
        }
        let request = input::merge_input(&base, &fields)?;
        let captured = self
            .capture_request(plan, region.as_str(), &request)
            .await?;
        let mut wire = http::Request::new(captured.body);
        *wire.method_mut() = captured.method;
        *wire.uri_mut() = captured.uri;
        *wire.headers_mut() = captured.headers;
        Ok((request, wire))
    }

    async fn capture_request(
        &self,
        plan: &CallablePlan<'_>,

        region: &str,
        request: &Record,
    ) -> TestResult<crate::sdk_test_support::CapturedRequest> {
        let content_type = replay_content_type(plan)?;
        let mut headers = http::HeaderMap::new();
        headers.insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static(content_type),
        );
        let replay = SdkReplay::new([ReplayResponse::new(
            http::StatusCode::OK,
            headers,
            Self::replay_body(plan)?,
        )])
        .await?;
        let context = replay
            .context(region)
            .await?
            .with_exclusions(plan.excluded_members());
        crate::sdk_test_support::invoke(
            self.catalog,
            &context,
            plan.service_name(),
            plan.operation_name(),
            value_from_record(request)?,
        )
        .await?;
        let mut requests = replay.captured_requests()?.into_iter();
        let captured = requests.next().ok_or("SDK issued no native page request")?;
        if requests.next().is_some() {
            return Err("SDK retried the native page request".into());
        }
        Ok(captured)
    }

    fn replay_body(plan: &CallablePlan<'_>) -> TestResult<bytes::Bytes> {
        use inventory_core::catalog::runtime::RuntimeProtocol;
        if plan.service_name() == "s3" && plan.operation_name() == "ListBuckets" {
            return Ok(bytes::Bytes::from_static(b"<ListAllMyBucketsResult/>"));
        }
        match plan.protocol() {
            RuntimeProtocol::AwsJson10
            | RuntimeProtocol::AwsJson11
            | RuntimeProtocol::RestJson1 => Ok(bytes::Bytes::from_static(b"{}")),
            RuntimeProtocol::RpcV2Cbor => Ok(bytes::Bytes::from_static(b"\xA0")),
            RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query | RuntimeProtocol::RestXml => Ok(
                bytes::Bytes::from(format!("<{}Response/>", plan.operation_name())),
            ),
        }
    }

    pub(super) async fn apply(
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

    pub(super) async fn apply_record(
        &self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        lease: WorkLease,
        request: &Record,
        response: Record,
    ) -> TestResult {
        let executor = inventory_engine::limiter::ApiExecutor::new(
            inventory_engine::limiter::ExecutorConfig::default(),
        )?;
        let context = assembly::Context {
            catalog,
            account: &self.account,
            home: &self.home,
            executor: &executor,
            consumers: &self.consumers,
            max_pages: 10,
        };
        let ancestry = preparation::ancestry(lease.context(), lease.scope().context())?;
        let parts = assembly::prepare(
            assembly::PageSource {
                context: &context,
                lease: &lease,
                plan,
                request: &PageRequest {
                    record: request.clone(),
                    region: routing::request_region(
                        plan,
                        lease.scope().region(),
                        &self.home,
                        lease.scope().branch(),
                    )?,
                },
                ancestry: &ancestry,
            },
            cursor::Cursor::decode(lease.token())?,
            crate::call::DecodedResponse {
                http_version: None,
                record: response,
                headers: http::HeaderMap::new(),
            },
        )
        .await?;
        self.commit_parts(lease, parts).await
    }
    async fn commit_parts(&self, lease: WorkLease, parts: PageParts) -> TestResult {
        let done = parts.next.is_none();
        let (next_token, continuation_digest) = parts.next.map_or((None, None), |advance| {
            (
                Some(advance.cursor.into_bytes()),
                advance.continuation_digest,
            )
        });
        self.store
            .commit_page(PageCommit {
                lease,
                observations: parts.observations,
                unresolved: parts.references,
                tags: parts.tags,
                children: parts.children,
                edges: Vec::new(),
                next_token,
                continuation_digest,
                done,
                observed_at_ms: 1001,
            })
            .await?;
        Ok(())
    }
}
fn replay_content_type(plan: &CallablePlan<'_>) -> TestResult<&'static str> {
    match plan.protocol() {
        inventory_core::catalog::runtime::RuntimeProtocol::AwsJson10 => {
            Ok("application/x-amz-json-1.0")
        }
        inventory_core::catalog::runtime::RuntimeProtocol::AwsJson11 => {
            Ok("application/x-amz-json-1.1")
        }
        inventory_core::catalog::runtime::RuntimeProtocol::RestJson1 => Ok("application/json"),
        inventory_core::catalog::runtime::RuntimeProtocol::RestXml => Ok("application/xml"),
        inventory_core::catalog::runtime::RuntimeProtocol::AwsQuery => Ok("text/xml"),
        inventory_core::catalog::runtime::RuntimeProtocol::RpcV2Cbor => Ok("application/cbor"),
        _ => Err("unsupported SDK replay protocol".into()),
    }
}
