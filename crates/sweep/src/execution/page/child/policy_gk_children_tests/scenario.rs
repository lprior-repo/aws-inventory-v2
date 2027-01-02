use super::*;
use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};
impl<'a, 'catalog> Scenario<'a, 'catalog> {
    pub(super) async fn new(catalog: &'a RuntimeCatalog<'catalog>) -> TestResult<Self> {
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        Ok(Self {
            catalog,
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
            catalog: scenario_catalog,
            database,
            store,
            sweep,
            account,
            home,
            consumers,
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
        let endpoint = routing::resolve(plan, &region)?;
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
        use inventory_core::catalog::runtime::RuntimeProtocol;
        let body = match (plan.protocol(), plan.operation_name()) {
            (RuntimeProtocol::RpcV2Cbor, "ListKeyspaces") => {
                bytes::Bytes::from_static(b"\xa1\x69keyspaces\x80")
            }
            (RuntimeProtocol::RpcV2Cbor, "ListTypes") => {
                bytes::Bytes::from_static(b"\xa1\x65types\x80")
            }
            (RuntimeProtocol::RpcV2Cbor, _) => bytes::Bytes::from_static(b"\xa0"),
            _ => bytes::Bytes::from_static(b"{}"),
        };
        let content_type = match plan.protocol() {
            RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
            RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
            RuntimeProtocol::RestJson1 => "application/json",
            RuntimeProtocol::RestXml => "application/xml",
            RuntimeProtocol::AwsQuery => "text/xml",
            RuntimeProtocol::RpcV2Cbor => "application/cbor",
            _ => return Err("unsupported SDK replay protocol".into()),
        };
        let mut headers = http::HeaderMap::new();
        headers.insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static(content_type),
        );
        let replay =
            SdkReplay::new([ReplayResponse::new(http::StatusCode::OK, headers, body)]).await?;
        let context = replay.context(region.as_str()).await?;
        crate::sdk_test_support::invoke(
            self.catalog,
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
        assert_sdk_endpoint(&region, &endpoint, replay.endpoint(), &captured.headers)?;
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
        validate_response_fields(&fields, &body)?;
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
fn validate_response_fields(
    fields: &fixture_catalog::smithy::Registry,
    response: &Json,
) -> TestResult {
    let mut pending = vec![response];
    while let Some(value) = pending.pop() {
        validate_object_fields(fields, value, &mut pending)?;
    }
    Ok(())
}

fn validate_object_fields<'a>(
    fields: &fixture_catalog::smithy::Registry,
    value: &'a Json,
    pending: &mut Vec<&'a Json>,
) -> TestResult {
    match value {
        Json::Object(object) => collect_object_members(fields, object, pending)?,
        Json::Array(values) => pending.extend(values),
        Json::Null | Json::Bool(_) | Json::Number(_) | Json::String(_) => {}
    }
    Ok(())
}

fn collect_object_members<'a>(
    fields: &fixture_catalog::smithy::Registry,
    object: &'a serde_json::Map<String, Json>,
    pending: &mut Vec<&'a Json>,
) -> TestResult {
    for (name, nested) in object {
        if fields.id(name).is_none() {
            return Err(
                format!("response member {name} is absent from the production catalog").into(),
            );
        }
        pending.push(nested);
    }
    Ok(())
}

fn assert_sdk_endpoint(
    region: &RegionId,
    endpoint: &inventory_core::catalog::runtime::ResolvedEndpoint,
    replay_endpoint: &str,
    headers: &http::HeaderMap,
) -> TestResult {
    let endpoint_uri = http::Uri::try_from(endpoint.url.as_str())?;
    let modeled_host = endpoint_uri.host().ok_or("resolved endpoint host absent")?;
    if endpoint_uri.scheme_str() != Some("https") || modeled_host != "fixture.example.test" {
        return Err("resolved endpoint differs from the consumer fixture endpoint".into());
    }
    let replay_uri = http::Uri::try_from(replay_endpoint)?;
    let replay_authority = replay_uri
        .authority()
        .ok_or("replay endpoint authority absent")?;
    let replay_host = replay_uri.host().ok_or("replay endpoint host absent")?;
    if !replay_host.ends_with(".localhost") {
        return Err("replay endpoint host is not in the local replay domain".into());
    }
    let request_host = headers
        .get(http::header::HOST)
        .ok_or("SDK request host absent")?
        .to_str()?;
    if request_host != replay_authority.as_str() {
        return Err("SDK request host differs from the replay endpoint".into());
    }
    if endpoint.signing_region != region.as_str() {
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
        return Err("SDK signature scope differs from the resolved endpoint".into());
    }
    Ok(())
}
