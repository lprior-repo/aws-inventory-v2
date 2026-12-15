#![cfg(feature = "sdk-clients")]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aws_credential_types::{provider::SharedCredentialsProvider, Credentials};
use aws_smithy_runtime_api::client::http::{
    HttpConnector, HttpConnectorFuture, HttpConnectorSettings, SharedHttpConnector,
};
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::runtime_components::RuntimeComponents;
use aws_smithy_runtime_api::client::result::ConnectorError;
use aws_smithy_runtime_api::http::StatusCode as SmithyStatusCode;
use aws_smithy_runtime_api::http::http_client_fn;
use aws_smithy_types::body::SdkBody;
use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Uri};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::record::{Float, Key, Time, Value};
use inventory_sdk_runtime::{Context, ContextOptions, Region, SharedHttpClient};
use inventory_wire::{OperationIr, ServiceIr, Services, ShapeId, ShapeIr, ShapeKind};
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;

#[derive(Clone)]
struct ResponseFixture {
    content_type: &'static str,
    protocol_header: Option<&'static str>,
    body: Bytes,
}

struct ReplayState {
    response: ResponseFixture,
    capture: Option<Capture>,
}

struct Capture {
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
}

#[derive(Clone)]
struct ReplayTransport {
    state: Arc<Mutex<ReplayState>>,
}

#[derive(Clone)]
struct ReplayConnector {
    transport: ReplayTransport,
}
impl ReplayTransport {
    fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(ReplayState {
                response: ResponseFixture {
                    content_type: "application/json",
                    protocol_header: None,
                    body: Bytes::new(),
                },
                capture: None,
            })),
        }
    }

    fn set_response(&self, response: ResponseFixture) -> TestResult {
        let mut state = self.state.lock().map_err(|_| io::Error::new(io::ErrorKind::Other, "replay state poisoned"))?;
        state.response = response;
        state.capture = None;
        Ok(())
    }

    fn take_capture(&self) -> TestResult<Capture> {
        self.state
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "replay state poisoned"))?
            .capture
            .take()
            .ok_or_else(|| "Smithy connector did not receive a request".into())
    }
}

impl std::fmt::Debug for ReplayConnector {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ReplayConnector")
    }
}

impl HttpConnector for ReplayConnector {
    fn call(&self, request: HttpRequest) -> HttpConnectorFuture {
        let state = Arc::clone(&self.transport.state);
        HttpConnectorFuture::new(async move {
            let method = request.method().parse::<Method>().map_err(|error| {
                ConnectorError::user(Box::new(error))
            })?;
            let uri = request.uri().parse::<Uri>().map_err(|error| {
                ConnectorError::user(Box::new(error))
            })?;
            let headers = request.headers().iter().try_fold(
                HeaderMap::new(),
                |mut headers, (name, value)| -> TestResult<HeaderMap> {
                    headers.append(
                        HeaderName::from_bytes(name.as_bytes())?,
                        HeaderValue::from_bytes(value.as_bytes())?,
                    );
                    Ok(headers)
                },
            ).map_err(|error| ConnectorError::user(error))?;
            let body = request
                .body()
                .bytes()
                .map(Bytes::copy_from_slice)
                .ok_or_else(|| ConnectorError::user(Box::new(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "parity transport received an unbuffered request body",
                ))))?;
            let mut guard = state.lock().map_err(|_| ConnectorError::user(Box::new(
                io::Error::new(io::ErrorKind::Other, "replay state poisoned"),
            )))?;
            guard.capture = Some(Capture { method, uri, headers, body });
            let fixture = guard.response.clone();
            drop(guard);
            let mut response = HttpResponse::new(
                SmithyStatusCode::try_from(200).map_err(|error| ConnectorError::user(Box::new(error)))?,
                SdkBody::from(fixture.body),
            );
            response.headers_mut().try_insert("content-type", fixture.content_type)
                .map_err(|error| ConnectorError::user(Box::new(error)))?;
            if let Some(header) = fixture.protocol_header {
                response.headers_mut().try_insert("smithy-protocol", header)
                    .map_err(|error| ConnectorError::user(Box::new(error)))?;
            }
            Ok(response)
        })
    }
}

fn shared_replay_client(transport: ReplayTransport) -> SharedHttpClient {
    http_client_fn(move |_settings: &HttpConnectorSettings, _components: &RuntimeComponents| {
        SharedHttpConnector::new(ReplayConnector { transport: transport.clone() })
    })
}

fn runtime(bytes: &[u8]) -> TestResult<RuntimeCatalog<'_>> {
    RuntimeCatalog::from_bytes(bytes).map_err(Into::into)
}

fn cases() -> TestResult<Vec<Case>> {
    MANIFEST
        .lines()
        .skip(1)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut fields = line.split('\t');
            let service = fields.next().ok_or("manifest service missing")?;
            let operation = fields.next().ok_or("manifest operation missing")?;
            if fields.next().is_none() {
                return Err("manifest sdk crate missing".into());
            }
            Ok(Case {
                service: service.to_owned(),
                operation: operation.to_owned(),
            })
        })
        .collect()
}

fn service_ir<'a>(services: &'a Services<'_>, service: &str) -> TestResult<&'a ServiceIr> {
    services.get(service).map_err(Into::into)
}

fn input_value(ir: &ServiceIr, id: ShapeId, active: &mut BTreeSet<u32>) -> TestResult<Value> {
    if active.len() >= 32 {
        return Err("required input depth exceeds record limit".into());
    }
    let shape = ir.shape(id)?;
    if !active.insert(id.value()) {
        return Err(format!("required input cycle at {}", shape.name).into());
    }
    let value = match &shape.kind {
        ShapeKind::Boolean => Value::Bool(true),
        ShapeKind::String | ShapeKind::Enum => Value::Text("parity".to_owned()),
        ShapeKind::Byte | ShapeKind::Short | ShapeKind::Integer | ShapeKind::Long
        | ShapeKind::IntEnum => Value::Int(1),
        ShapeKind::Float | ShapeKind::Double => Value::Float(Float::new(1.25)),
        ShapeKind::Blob => Value::Bytes(b"parity".to_vec()),
        ShapeKind::Timestamp => Value::Time(Time::new(0, 0)?),
        ShapeKind::Unit | ShapeKind::Document => Value::Null,
        ShapeKind::List(_) => Value::List(Vec::new()),
        ShapeKind::Map(_) => Value::Map(BTreeMap::new()),
        ShapeKind::Structure => structure_input(ir, shape, active)?,
        ShapeKind::Union => union_input(ir, shape, active)?,
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => {
            return Err(format!("unsupported required input {} ({})", shape.name, shape.kind.name()).into());
        }
    };
    active.remove(&id.value());
    Ok(value)
}

fn structure_input(
    ir: &ServiceIr,
    shape: &ShapeIr,
    active: &mut BTreeSet<u32>,
) -> TestResult<Value> {
    shape
        .members
        .iter()
        .filter(|member| member.required)
        .try_fold(BTreeMap::new(), |mut fields, member| {
            let mut value = input_value(ir, member.target, active)?;
            let target = ir.shape(member.target)?;
            let normalized = member.name.to_ascii_lowercase();
            if matches!(&target.kind, ShapeKind::String | ShapeKind::Enum)
                && normalized.contains("account")
            {
                value = Value::Text("123456789012".to_owned());
            } else if matches!(&target.kind, ShapeKind::String | ShapeKind::Enum)
                && normalized.contains("bucket")
            {
                value = Value::Text("parity-bucket".to_owned());
            }
            fields.insert(Key::Field(member.field), value);
            Ok(fields)
        })
        .map(Value::Map)
}

fn union_input(
    ir: &ServiceIr,
    shape: &ShapeIr,
    active: &mut BTreeSet<u32>,
) -> TestResult<Value> {
    let member = shape.members.first().ok_or("required union has no variant")?;
    let value = input_value(ir, member.target, active)?;
    Ok(Value::Map(BTreeMap::from([(Key::Field(member.field), value)])))
}

fn operation_input(ir: &ServiceIr, operation: &OperationIr) -> TestResult<Value> {
    let shape = ir.shape(operation.input)?;
    if matches!(&shape.kind, ShapeKind::Unit) {
        return Ok(Value::Map(BTreeMap::new()));
    }
    let mut active = BTreeSet::new();
    structure_input(ir, shape, &mut active)
}

fn response(protocol: inventory_core::catalog::runtime::RuntimeProtocol, operation: &str) -> TestResult<ResponseFixture> {
    let (content_type, body, protocol_header) = match protocol {
        inventory_core::catalog::runtime::RuntimeProtocol::AwsJson10 => ("application/x-amz-json-1.0", Bytes::from_static(br#"{"__wire_parity_unknown":1}"#), None),
        inventory_core::catalog::runtime::RuntimeProtocol::AwsJson11 => ("application/x-amz-json-1.1", Bytes::from_static(br#"{"__wire_parity_unknown":1}"#), None),
        inventory_core::catalog::runtime::RuntimeProtocol::RestJson1 => ("application/json", Bytes::from_static(br#"{"__wire_parity_unknown":1}"#), None),
        inventory_core::catalog::runtime::RuntimeProtocol::RestXml => ("application/xml", Bytes::from_static(b"<Parity><wireParityUnknown>1</wireParityUnknown></Parity>"), None),
        inventory_core::catalog::runtime::RuntimeProtocol::AwsQuery => ("text/xml", Bytes::from(format!("<{operation}Response><{operation}Result><wireParityUnknown>1</wireParityUnknown></{operation}Result></{operation}Response>")), None),
        inventory_core::catalog::runtime::RuntimeProtocol::Ec2Query => ("text/xml", Bytes::from(format!("<{operation}Response><wireParityUnknown>1</wireParityUnknown></{operation}Response>")), None),
        inventory_core::catalog::runtime::RuntimeProtocol::RpcV2Cbor => ("application/cbor", Bytes::from_static(&[0xa1, 0x71, b'w', b'i', b'r', b'e', b'P', b'a', b'r', b'i', b't', b'y', b'U', b'n', b'k', b'n', b'o', b'w', b'n', 0x01]), Some("rpc-v2-cbor")),
        protocol => return Err(format!("unsupported differential protocol {protocol:?}").into()),
    };
    Ok(ResponseFixture { content_type, protocol_header, body })
}

async fn request_context(transport: ReplayTransport) -> TestResult<Context> {
    let credentials = SharedCredentialsProvider::new(Credentials::new(
        "PARITYACCESSKEY", "parity-secret", None, None, "wire-parity",
    ));
    let region = Region::new("us-east-1");
    let client = shared_replay_client(transport);
    let config = aws_types::SdkConfig::builder()
        .region(region.clone())
        .credentials_provider(credentials.clone())
        .build();
    Ok(Context::new(ContextOptions {
        region,
        endpoint_url: None,
        credentials_provider: credentials,
        credential_scope: "wire-parity".to_owned(),
        timeout: Duration::from_secs(10),
        max_body_bytes: MAX_CAPTURE,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(client),
    }, config).await?)
}


fn semantic_headers(headers: &HeaderMap) -> TestResult<BTreeMap<String, Vec<String>>> {
    headers
        .iter()
        .filter(|(name, _)| !matches!(name.as_str(), "authorization" | "host" | "date" | "x-amz-date" | "content-length" | "user-agent" | "x-amz-user-agent" | "amz-sdk-invocation-id" | "amz-sdk-request"))
        .try_fold(BTreeMap::new(), |mut result, (name, value)| {
            result.entry(name.as_str().to_owned()).or_default().push(value.to_str()?.to_owned());
            Ok(result)
        })
}

fn semantic_body(headers: &HeaderMap, body: &[u8]) -> TestResult<String> {
    let content_type = headers.get(http::header::CONTENT_TYPE)
        .map(HeaderValue::to_str)
        .transpose()?
        .map_or("", |value| value);
    if content_type.contains("cbor") {
        let encoded = body.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        return Ok(encoded);
    }
    if content_type.contains("json") {
        return Ok(serde_json::from_slice::<serde_json::Value>(body)?.to_string());
    }
    if content_type.contains("x-www-form-urlencoded") {
        let mut pairs = form_urlencoded::parse(body).map(|(key, value)| (key.into_owned(), value.into_owned())).collect::<Vec<_>>();
        pairs.sort();
        return Ok(format!("{pairs:?}"));
    }
    Ok(std::str::from_utf8(body)?.to_owned())
}

fn same_request(service: &str, operation: &str, sdk: &Capture, wire: &Capture) -> TestResult {
    let label = format!("{service}.{operation}");
    if sdk.method != wire.method { return Err(format!("{label}: method {:?} != {:?}", sdk.method, wire.method).into()); }
    let sdk_host = sdk.headers.get(http::header::HOST).ok_or("SDK request Host header missing")?;
    let wire_host = wire.headers.get(http::header::HOST).ok_or("wire request Host header missing")?;
    if sdk.uri.scheme_str() != wire.uri.scheme_str()
        || sdk.uri.authority() != wire.uri.authority()
        || sdk_host != wire_host
    {
        return Err(format!("{label}: URI origin or Host differs: {:?} / {:?} versus {:?} / {:?}", sdk.uri, sdk_host, wire.uri, wire_host).into());
    }
    if sdk.uri.path_and_query() != wire.uri.path_and_query() {
        return Err(format!(
            "{label}: URI path/query {:?} != {:?}",
            sdk.uri.path_and_query(),
            wire.uri.path_and_query()
        )
        .into());
    }
    let sdk_headers = semantic_headers(&sdk.headers)?;
    let wire_headers = semantic_headers(&wire.headers)?;
    if sdk_headers != wire_headers {
        return Err(format!("{label}: semantic headers differ: {sdk_headers:?} != {wire_headers:?}").into());
    }
    let sdk_body = semantic_body(&sdk.headers, &sdk.body)?;
    let wire_body = semantic_body(&wire.headers, &wire.body)?;
    if sdk_body != wire_body { return Err(format!("{label}: semantic bodies differ: {sdk_body} != {wire_body}").into()); }
    Ok(())
}

fn same_result(service: &str, operation: &str, sdk: Result<inventory_sdk_runtime::Page, inventory_sdk_runtime::SdkServiceError>, wire: Result<inventory_sdk_runtime::Page, inventory_sdk_runtime::SdkServiceError>) -> TestResult {
    let label = format!("{service}.{operation}");
    match (sdk, wire) {
        (Ok(sdk), Ok(wire)) => {
            let sdk_record = sdk.record.as_bytes();
            let wire_record = wire.record.as_bytes();
            if sdk_record != wire_record {
                return Err(format!(
                    "{label}: result Record bytes differ (SDK {} bytes, wire {} bytes)",
                    sdk_record.len(),
                    wire_record.len()
                )
                .into());
            }
            Ok(())
        }
        (Err(sdk), Err(wire)) => {
            let sdk_text = format!("{sdk:?}");
            let wire_text = format!("{wire:?}");
            if sdk_text != wire_text { return Err(format!("{label}: typed errors differ: {sdk_text} != {wire_text}").into()); }
            Err(format!("{label}: both SDK and wire failed for the generated valid fixture: {sdk_text}").into())
        }
        (sdk, wire) => Err(format!("{label}: success/error mismatch: SDK {}, wire {}", sdk.is_ok(), wire.is_ok()).into()),
    }
}

#[tokio::test]
async fn all_dispatch_operations_have_sdk_wire_parity() -> TestResult {
    let cases = cases()?;
    if cases.len() != 2417 { return Err(format!("dispatch manifest operation count is {}, expected 2417", cases.len()).into()); }
    let bytes = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"))?;
    let runtime = runtime(&bytes)?;
    let runtime_services = Services::from_runtime(&runtime)?;
    let mut attempted = BTreeSet::new();
    let mut exercised = BTreeSet::new();
    let mut failures = Vec::new();
    let transport = ReplayTransport::new();
    let context = match request_context(transport.clone()).await {
        Ok(context) => context,
        Err(error) => return Err(format!("replay context setup failed: {error}").into()),
    };
    for case in &cases {
        let pair = format!("{}.{}", case.service, case.operation);
        let ir = match service_ir(&runtime_services, &case.service) {
            Ok(ir) => ir,
            Err(error) => { record_failure(&mut failures, format!("{pair}: wire service unavailable: {error}")); continue; }
        };
        let Some(operation) = ir.operation(&case.operation) else {
            record_failure(&mut failures, format!("{pair}: wire operation unsupported"));
            continue;
        };
        if !inventory_sdk_services::supports(&case.service, &case.operation) || !inventory_wire::supports(runtime.catalog(), &case.service, &case.operation) {
            record_failure(&mut failures, format!("{pair}: operation is not supported by both paths"));
            continue;
        }
        let input = match operation_input(ir, operation) {
            Ok(input) => input,
            Err(error) => { record_failure(&mut failures, format!("{pair}: valid required input generation failed: {error}")); continue; }
        };
        let (sdk_result, sdk_request) = match run_path(&case.service, &case.operation, input.clone(), &context, &transport, ir.protocol).await {
            Ok(result) => result,
            Err(error) => { record_failure(&mut failures, format!("{pair}: SDK invocation failed: {error}")); continue; }
        };
        let (wire_result, wire_request) = match run_path_wire(&case.service, &case.operation, input, &context, &transport, ir.protocol, &runtime_services).await {
            Ok(result) => result,
            Err(error) => { record_failure(&mut failures, format!("{pair}: wire invocation failed: {error}")); continue; }
        };
        attempted.insert(pair.clone());
        if let Err(error) = same_request(&case.service, &case.operation, &sdk_request, &wire_request) { record_failure(&mut failures, error); continue; }
        if let Err(error) = same_result(&case.service, &case.operation, sdk_result, wire_result) { record_failure(&mut failures, error); continue; }
        exercised.insert(pair);
    }
    let unexercised = cases.len().saturating_sub(attempted.len());
    let failed = attempted.len().saturating_sub(exercised.len());
    if failures.is_empty() && exercised.len() == 2417 && unexercised == 0 { return Ok(()); }
    let detail = failures.into_iter().take(40).collect::<Vec<_>>().join("\n");
    Err(format!("wire parity: {} / {} passed, {failed} failed, {unexercised} unexercised; first differences:\n{detail}", exercised.len(), cases.len()).into())
}

fn record_failure(failures: &mut Vec<String>, failure: String) {
    if failures.len() < 40 {
        failures.push(failure);
    }
}

async fn run_path(
    service: &str,
    operation_name: &str,
    input: Value,
    context: &Context,
    transport: &ReplayTransport,
    protocol: inventory_core::catalog::runtime::RuntimeProtocol,
) -> TestResult<(Result<inventory_sdk_runtime::Page, inventory_sdk_runtime::SdkServiceError>, Capture)> {
    transport.set_response(response(protocol, operation_name)?)?;
    let scoped = context.with_call_scope("us-east-1", "http://parity.invalid", Default::default(), MAX_CAPTURE)?;
    let result = inventory_sdk_services::invoke(&scoped, service, operation_name, input).await;
    Ok((result, transport.take_capture()?))
}

async fn run_path_wire(
    service: &str,
    operation_name: &str,
    input: Value,
    context: &Context,
    transport: &ReplayTransport,
    protocol: inventory_core::catalog::runtime::RuntimeProtocol,
    runtime_services: &Services<'_>,
) -> TestResult<(Result<inventory_sdk_runtime::Page, inventory_sdk_runtime::SdkServiceError>, Capture)> {
    transport.set_response(response(protocol, operation_name)?)?;
    let scoped = context.with_call_scope("us-east-1", "http://parity.invalid", Default::default(), MAX_CAPTURE)?;
    let result = inventory_wire::invoke(runtime_services, &scoped, service, operation_name, input).await;
    Ok((result, transport.take_capture()?))
}
