use super::*;
use crate::sdk_test_support::{ReplayResponse, SdkReplay, value_from_record};
type PageProjection = (Vec<Observation>, Vec<WorkSpec>, Vec<UnresolvedReference>);

fn fms_replay_body(operation: &str) -> TestResult<bytes::Bytes> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    match operation {
        "GetNotificationChannel" => {
            encoder
                .map(2)?
                .str("SnsTopicArn")?
                .str("arn:aws:sns:us-east-1:123456789012:inventory-notifications")?
                .str("SnsRoleName")?
                .str("arn:aws:iam::123456789012:role/fms-notification")?;
        }
        "ListResourceSets" => {
            encoder.map(1)?.str("ResourceSets")?.array(0)?;
        }
        "ListResourceSetResources" => {
            encoder.map(1)?.str("Items")?.array(0)?;
        }
        _ => return Err(format!("unexpected FMS operation {operation}").into()),
    }
    Ok(bytes::Bytes::from(encoder.into_writer()))
}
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
        let bindings = input::root_bindings(plan, Some(&self.account), Some(&region))?;
        let work = WorkSpec::new(self.sweep.clone(), scope, None, bindings.into_bytes())?;
        self.store.seed_works(&[work]).await?;
        Ok(())
    }

    pub(super) async fn request(
        &self,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
    ) -> TestResult<(Record, Json)> {
        let (request, wire) = self.prepared_request(plan, lease).await?;
        Ok((request, serde_json::from_slice(wire.body())?))
    }

    pub(super) async fn prepared_request(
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
        if plan.service_name() == "global-accelerator" {
            let endpoint = routing::resolve(plan, &region)?;
            assert_eq!(region.as_str(), "us-west-2");
            assert_eq!(endpoint.signing_region, "us-west-2");
            assert_eq!(lease.scope().region(), &Region::Global);
        }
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
        let (headers, body) = if plan.service_name() == "fms" {
            let mut headers = http::HeaderMap::new();
            headers.insert(
                http::header::CONTENT_TYPE,
                http::HeaderValue::from_static("application/cbor"),
            );
            (headers, fms_replay_body(plan.operation_name())?)
        } else {
            (http::HeaderMap::new(), bytes::Bytes::new())
        };
        let replay =
            SdkReplay::new([ReplayResponse::new(http::StatusCode::OK, headers, body)]).await?;
        let replay_endpoint = http::Uri::try_from(replay.endpoint())?;
        let replay_host = replay_endpoint
            .host()
            .ok_or("SDK replay endpoint host absent")?;
        if !replay_host.ends_with(".localhost") {
            return Err("SDK replay endpoint is not local".into());
        }
        let context = replay.context(region.as_str()).await?;
        crate::sdk_test_support::invoke(
            self.catalog,
            &context,
            plan.service_name(),
            plan.operation_name(),
            value_from_record(&request)?,
        )
        .await
        .map_err(|error| {
            format!(
                "SDK request {}.{} failed: {error}",
                plan.service_name(),
                plan.operation_name()
            )
        })?;
        let mut requests = replay.captured_requests()?.into_iter();
        let captured = requests.next().ok_or("SDK issued no page request")?;
        if requests.next().is_some() {
            return Err("SDK retried the page request".into());
        }
        let mut wire = http::Request::new(captured.body);
        *wire.method_mut() = captured.method;
        *wire.uri_mut() = captured.uri;
        *wire.headers_mut() = captured.headers;
        Ok((request, wire))
    }
    pub(super) async fn sdk_response_error(
        &self,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
        request: &Record,
        body: Json,
    ) -> TestResult<inventory_sdk_runtime::SdkServiceError> {
        let region = routing::request_region(
            plan,
            lease.scope().region(),
            &self.home,
            lease.scope().branch(),
        )?;
        let mut headers = http::HeaderMap::new();
        headers.insert(
            http::header::CONTENT_TYPE,
            http::HeaderValue::from_static("application/x-amz-json-1.1"),
        );
        let replay = SdkReplay::new([ReplayResponse::new(
            http::StatusCode::OK,
            headers,
            serde_json::to_vec(&body)?,
        )])
        .await?;
        let context = replay.context(region.as_str()).await?;
        match crate::sdk_test_support::invoke(
            self.catalog,
            &context,
            plan.service_name(),
            plan.operation_name(),
            value_from_record(request)?,
        )
        .await
        {
            Ok(_) => Err("SDK accepted malformed modeled response".into()),
            Err(error) => Ok(error),
        }
    }

    fn project_page(
        &self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        lease: &WorkLease,
        request: &Record,
        response: &Record,
    ) -> TestResult<PageProjection> {
        let ancestry = crate::execution::page::preparation::ancestry(
            lease.context(),
            lease.scope().context(),
        )?;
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
            response,
            &ancestry,
        )?;
        let references = projected_references(
            catalog,
            &context,
            lease.scope(),
            request,
            response,
            &observations,
        )?;
        Ok((observations, children, references))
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
        let cursor = cursor::Cursor::decode(lease.token())?;
        let next = cursor.next(plan.pagination(), &response, &http::HeaderMap::new(), 10)?;
        let (observations, children, unresolved, tags) = match plan.purpose() {
            PlanPurpose::TagEndpoint(endpoint) => {
                let owner = lease
                    .scope()
                    .parent()
                    .ok_or("tag work lost its canonical owner")?;
                (
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    vec![record::tag_observation(&response, owner, &endpoint.tags)?],
                )
            }
            PlanPurpose::Enumeration
            | PlanPurpose::AccountIdentity { .. }
            | PlanPurpose::RegionDiscovery { .. }
            | PlanPurpose::EndpointDiscovery => {
                let (observations, children, references) =
                    self.project_page(catalog, plan, &lease, request, &response)?;
                (observations, children, references, Vec::new())
            }
        };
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
                tags,
                children,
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
