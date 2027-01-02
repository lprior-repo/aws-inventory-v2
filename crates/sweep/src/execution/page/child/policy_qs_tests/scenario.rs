use super::*;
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
            catalog,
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
            catalog: scenario_catalog,
            database,
            store,
            sweep,
            account,
            home,
            consumers,
            executor,
        } = self;
        drop(store);
        let resolved_store =
            crate::test_store::open_with_catalog(&database, catalog.raw_bytes()).await?;
        Ok(Self {
            catalog: scenario_catalog,
            database,
            store: resolved_store,
            sweep,
            account,
            home,
            consumers,
            executor,
        })
    }

    pub(super) async fn seed(&self, plan: &CallablePlan<'_>) -> TestResult {
        self.store.seed_works(&self.root_works(plan)?).await?;
        Ok(())
    }

    pub(super) async fn seed_planned(&self, plan: &CallablePlan<'_>) -> TestResult {
        crate::test_store::seed_planned(&self.store, &self.root_works(plan)?).await
    }

    fn root_works(&self, plan: &CallablePlan<'_>) -> TestResult<Vec<WorkSpec>> {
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
                    .map(fixed_field)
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
        Ok(works)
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
        let endpoint = routing::resolve(plan, &region)?;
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
        let mut replay = SdkReplay::new([ReplayResponse::new(
            http::StatusCode::OK,
            sdk_response_headers(plan)?,
            sdk_response_body(plan)?,
        )])
        .await?;
        let context = replay.context(&endpoint.signing_region).await?;
        if let Err(error) = crate::sdk_test_support::invoke(
            self.catalog,
            &context,
            plan.service_name(),
            plan.operation_name(),
            value_from_record(&request)?,
        )
        .await
        {
            let replay_error = replay.finish().await.err();
            return Err(format!(
                "SDK invocation failed: {error:?}; replay error: {replay_error:?}"
            )
            .into());
        }
        let mut requests = replay.captured_requests()?.into_iter();
        let captured = requests.next().ok_or("SDK issued no native page request")?;
        if requests.next().is_some() {
            return Err("SDK retried the native page request".into());
        }
        assert_sdk_endpoint(&region, &endpoint, replay.endpoint(), &captured.headers)?;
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
        let resolved_body: Json = serde_json::from_slice(&body)?;
        let fields = crate::sdk_test_support::production_fields()?;
        let response = crate::call::DecodedResponse {
            http_version: None,
            record: crate::sdk_test_support::record_from_json(&fields, &resolved_body)?,
            headers: http::HeaderMap::new(),
        };
        let ancestry = crate::execution::page::preparation::ancestry(
            lease.context(),
            lease.scope().context(),
        )?;
        let inner_request = PageRequest {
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
            assembly::PageSource {
                context: &context,
                lease: &lease,
                plan,
                request: &inner_request,
                ancestry: &ancestry,
            },
            cursor::Cursor::decode(lease.token())?,
            response,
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

fn fixed_field(
    binding: &inventory_core::catalog::runtime::BindingPlan,
) -> TestResult<input::InputField> {
    let BindingSource::Fixed(value) = &binding.source else {
        return Err("unexpected nonfixed branch input".into());
    };
    Ok(input::InputField {
        path: Box::from(binding.path.as_ref()),
        value: crate::input::fixed_input::value(value)?,
    })
}

fn assert_sdk_endpoint(
    region: &RegionId,
    endpoint: &inventory_core::catalog::runtime::ResolvedEndpoint,
    replay_endpoint: &str,
    headers: &http::HeaderMap,
) -> TestResult {
    let endpoint_uri = http::Uri::try_from(endpoint.url.as_str())?;
    if endpoint_uri.scheme_str() != Some("https") || endpoint_uri.authority().is_none() {
        return Err("resolved endpoint is not a trusted HTTPS origin".into());
    }
    let replay_uri = http::Uri::try_from(replay_endpoint)?;
    let replay_authority = replay_uri
        .authority()
        .ok_or("replay endpoint authority absent")?;
    let request_host = headers
        .get(http::header::HOST)
        .ok_or("SDK request host absent")?
        .to_str()?;
    if request_host != replay_authority.as_str() {
        return Err("SDK request host differs from the replay endpoint".into());
    }
    if endpoint.class == inventory_core::catalog::runtime::EndpointClass::Regional
        && endpoint.signing_region != region.as_str()
    {
        return Err("resolved signing region differs from the routed region".into());
    }
    let authorization = headers
        .get(http::header::AUTHORIZATION)
        .ok_or("SDK authorization header absent")?
        .to_str()?;
    let scope = format!(
        "/{}/{}/aws4_request",
        endpoint.signing_region, endpoint.signing_name
    );
    if !authorization.contains(&scope) {
        return Err(format!(
            "SDK signature scope differs from the resolved endpoint: expected {scope}; authorization: {authorization}"
        )
        .into());
    }
    Ok(())
}

fn sdk_response_body(plan: &CallablePlan<'_>) -> TestResult<bytes::Bytes> {
    let body = match plan.operation_name() {
        "DescribeDBSnapshots" => {
            "<DescribeDBSnapshotsResponse xmlns='http://rds.amazonaws.com/doc/2014-10-31/'><DescribeDBSnapshotsResult><DBSnapshots/></DescribeDBSnapshotsResult><ResponseMetadata><RequestId>fixture</RequestId></ResponseMetadata></DescribeDBSnapshotsResponse>"
        }
        "GetDNSSEC" => {
            "<GetDNSSECResponse xmlns='https://route53.amazonaws.com/doc/2013-04-01/'><Status/><KeySigningKeys/></GetDNSSECResponse>"
        }
        "ListHostedZones" => {
            "<ListHostedZonesResponse xmlns='https://route53.amazonaws.com/doc/2013-04-01/'><HostedZones/><IsTruncated>false</IsTruncated><MaxItems>100</MaxItems></ListHostedZonesResponse>"
        }
        "ListPortfolios" => {
            return Ok(bytes::Bytes::from_static(b"\xa1\x70PortfolioDetails\x80"));
        }
        "ListPrincipalsForPortfolio" => {
            return Ok(bytes::Bytes::from_static(b"\xa1\x6aPrincipals\x80"));
        }
        "ListConstraintsForPortfolio" => {
            return Ok(bytes::Bytes::from_static(b"\xa1\x71ConstraintDetails\x80"));
        }
        "ListDirectoryBuckets" => {
            "<ListDirectoryBucketsOutput xmlns='http://s3.amazonaws.com/doc/2006-03-01/'><Buckets/></ListDirectoryBucketsOutput>"
        }
        "DescribeInstances" => {
            "<DescribeInstancesResponse xmlns='http://ec2.amazonaws.com/doc/2016-11-15/'><requestId>fixture</requestId><reservationSet/></DescribeInstancesResponse>"
        }
        "DescribeReplaceRootVolumeTasks" => {
            "<DescribeReplaceRootVolumeTasksResponse xmlns='http://ec2.amazonaws.com/doc/2016-11-15/'><requestId>fixture</requestId><replaceRootVolumeTaskSet/></DescribeReplaceRootVolumeTasksResponse>"
        }
        _ => "{}",
    };
    Ok(bytes::Bytes::from(body))
}
fn sdk_response_headers(plan: &CallablePlan<'_>) -> TestResult<http::HeaderMap> {
    use inventory_core::catalog::runtime::RuntimeProtocol;
    let content_type = match plan.protocol() {
        RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
        RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
        RuntimeProtocol::RestJson1 => "application/json",
        RuntimeProtocol::RestXml => "application/xml",
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => "text/xml",
        RuntimeProtocol::RpcV2Cbor => "application/cbor",
    };
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static(content_type),
    );
    Ok(headers)
}
