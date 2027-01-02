#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use aws_smithy_runtime_api::client::http::http_client_fn;
use aws_smithy_runtime_api::client::http::{
    HttpConnector, HttpConnectorFuture, HttpConnectorSettings, SharedHttpConnector,
};
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::result::ConnectorError;
use aws_smithy_runtime_api::client::runtime_components::RuntimeComponents;
use aws_smithy_runtime_api::http::StatusCode as SmithyStatusCode;
use aws_smithy_types::body::SdkBody;
use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, Uri};
use inventory_core::catalog::Catalog;
use inventory_core::catalog::runtime::{RuntimeCatalog, RuntimeProtocol};
use inventory_core::record::{Float, Key, Time, Value};
use inventory_sdk_runtime::DEFAULT_MAX_BODY_BYTES as MAX_CAPTURE;
use inventory_sdk_runtime::{Context, ContextOptions, Region, SharedHttpClient};
use inventory_wire::{Binding, OperationIr, ServiceIr, Services, ShapeId, ShapeIr, ShapeKind};
use tokio_util::sync::CancellationToken;

#[path = "wire_parity/body.rs"]
mod body;
#[path = "wire_parity/goldens.rs"]
mod goldens;
#[path = "wire_parity/routes.rs"]
mod routes;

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
        let mut state = self
            .state
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "replay state poisoned"))?;
        state.response = response;
        state.capture = None;
        Ok(())
    }

    fn take_capture(
        &self,
        result: &Result<inventory_sdk_runtime::Page, inventory_sdk_runtime::SdkServiceError>,
    ) -> TestResult<Capture> {
        self.state
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "replay state poisoned"))?
            .capture
            .take()
            .ok_or_else(|| match result {
                Err(error) => format!("failed before dispatch: {error:?}").into(),
                Ok(_) => "Smithy connector did not receive a request".into(),
            })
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
            let method = request
                .method()
                .parse::<Method>()
                .map_err(|error| ConnectorError::user(Box::new(error)))?;
            let uri = request
                .uri()
                .parse::<Uri>()
                .map_err(|error| ConnectorError::user(Box::new(error)))?;
            let headers = request
                .headers()
                .iter()
                .try_fold(
                    HeaderMap::new(),
                    |mut headers, (name, value)| -> TestResult<HeaderMap> {
                        headers.append(
                            HeaderName::from_bytes(name.as_bytes())?,
                            HeaderValue::from_bytes(value.as_bytes())?,
                        );
                        Ok(headers)
                    },
                )
                .map_err(|error| ConnectorError::user(error))?;
            let mut guard = state.lock().map_err(|_| {
                ConnectorError::user(Box::new(io::Error::new(
                    io::ErrorKind::Other,
                    "replay state poisoned",
                )))
            })?;
            let body = request
                .body()
                .bytes()
                .map(Bytes::copy_from_slice)
                .ok_or_else(|| ConnectorError::user("non-buffered request body".into()))?;
            guard.capture = Some(Capture {
                method,
                uri,
                headers,
                body,
            });
            let fixture = guard.response.clone();
            drop(guard);
            let mut response = HttpResponse::new(
                SmithyStatusCode::try_from(200)
                    .map_err(|error| ConnectorError::user(Box::new(error)))?,
                SdkBody::from(fixture.body),
            );
            response
                .headers_mut()
                .try_insert("content-type", fixture.content_type)
                .map_err(|error| ConnectorError::user(Box::new(error)))?;
            if let Some(header) = fixture.protocol_header {
                response
                    .headers_mut()
                    .try_insert("smithy-protocol", header)
                    .map_err(|error| ConnectorError::user(Box::new(error)))?;
            }
            Ok(response)
        })
    }
}

fn shared_replay_client(transport: ReplayTransport) -> SharedHttpClient {
    http_client_fn(
        move |_settings: &HttpConnectorSettings, _components: &RuntimeComponents| {
            SharedHttpConnector::new(ReplayConnector {
                transport: transport.clone(),
            })
        },
    )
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
        ShapeKind::Byte
        | ShapeKind::Short
        | ShapeKind::Integer
        | ShapeKind::Long
        | ShapeKind::IntEnum => Value::Int(1),
        ShapeKind::Float | ShapeKind::Double => Value::Float(Float::new(1.25)),
        ShapeKind::Blob => Value::Bytes(b"parity".to_vec()),
        ShapeKind::Timestamp => Value::Time(Time::new(0, 0)?),
        ShapeKind::Unit | ShapeKind::Document => Value::Null,
        ShapeKind::List(list) => Value::List(vec![input_value(ir, list.element.target, active)?]),
        ShapeKind::Map(map) => Value::Map(BTreeMap::from([(
            Key::Name("sample".into()),
            input_value(ir, map.value.target, active)?,
        )])),
        ShapeKind::Structure => structure_input(ir, shape, active, false)?,
        ShapeKind::Union => union_input(ir, shape, active)?,
        ShapeKind::BigInteger | ShapeKind::BigDecimal | ShapeKind::Other => {
            return Err(format!(
                "unsupported required input {} ({})",
                shape.name,
                shape.kind.name()
            )
            .into());
        }
    };
    active.remove(&id.value());
    Ok(value)
}

fn structure_input(
    ir: &ServiceIr,
    shape: &ShapeIr,
    active: &mut BTreeSet<u32>,
    include_optional: bool,
) -> TestResult<Value> {
    shape
        .members
        .iter()
        .filter(|member| include_optional || member.required)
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
            } else if matches!(&target.kind, ShapeKind::String | ShapeKind::Enum) {
                value = Value::Text(format!("parity-{}", member.name));
            }
            fields.insert(Key::Field(member.field), value);
            Ok(fields)
        })
        .map(Value::Map)
}

fn union_input(ir: &ServiceIr, shape: &ShapeIr, active: &mut BTreeSet<u32>) -> TestResult<Value> {
    let member = shape
        .members
        .first()
        .ok_or("required union has no variant")?;
    let value = input_value(ir, member.target, active)?;
    Ok(Value::Map(BTreeMap::from([(
        Key::Field(member.field),
        value,
    )])))
}

fn operation_input(ir: &ServiceIr, operation: &OperationIr) -> TestResult<Value> {
    let shape = ir.shape(operation.input)?;
    if matches!(&shape.kind, ShapeKind::Unit) {
        return Ok(Value::Map(BTreeMap::new()));
    }
    let mut active = BTreeSet::new();
    structure_input(ir, shape, &mut active, false)
}

fn response_fields(ir: &ServiceIr, shape: &ShapeIr, depth: usize) -> TestResult<serde_json::Value> {
    if depth >= inventory_wire::MAX_DEPTH {
        return Err("required response exceeds record limit".into());
    }
    let union = matches!(shape.kind, ShapeKind::Union);
    let mut fields = serde_json::Map::new();
    for member in shape
        .members
        .iter()
        .filter(|member| union || member.required)
    {
        let target = ir.shape(member.target)?;
        let value = match &target.kind {
            ShapeKind::Structure | ShapeKind::Union => {
                let nested = response_fields(ir, target, depth.saturating_add(1))?;
                if !union && nested.as_object().is_some_and(serde_json::Map::is_empty) {
                    continue;
                }
                nested
            }
            ShapeKind::Enum if depth > 0 => serde_json::json!("parity"),
            _ if !union => continue,
            ShapeKind::String | ShapeKind::Enum => serde_json::json!("parity"),
            ShapeKind::Unit | ShapeKind::Map(_) => serde_json::json!({}),
            ShapeKind::List(_) => serde_json::json!([]),
            ShapeKind::Boolean => serde_json::json!(true),
            ShapeKind::Integer | ShapeKind::Long => serde_json::json!(1),
            _ => continue,
        };
        let name = if ir.protocol == RuntimeProtocol::RestJson1 {
            member.json_name()
        } else {
            member.name.as_ref()
        };
        fields.insert(name.to_owned(), value);
        if union {
            break;
        }
    }
    if union && fields.is_empty() {
        return Err(format!("no usable fixture variant in {}", shape.name).into());
    }
    Ok(serde_json::Value::Object(fields))
}

fn cbor_fixture(encoder: &mut minicbor::Encoder<Vec<u8>>, value: &serde_json::Value) -> TestResult {
    match value {
        serde_json::Value::Object(fields) => {
            encoder.map(u64::try_from(fields.len())?)?;
            for (key, current_value) in fields {
                encoder.str(key)?;
                cbor_fixture(encoder, current_value)?;
            }
        }
        serde_json::Value::Array(items) if items.is_empty() => {
            encoder.array(0)?;
        }
        serde_json::Value::String(text) => {
            encoder.str(text)?;
        }
        serde_json::Value::Number(number) => {
            encoder.i64(number.as_i64().ok_or("non-integer CBOR fixture")?)?;
        }
        serde_json::Value::Bool(bool_value) => {
            encoder.bool(*bool_value)?;
        }
        serde_json::Value::Null | serde_json::Value::Array(_) => {
            return Err("unsupported CBOR fixture value".into());
        }
    }
    Ok(())
}

fn response(ir: &ServiceIr, op: &OperationIr) -> TestResult<ResponseFixture> {
    let output = ir.shape(op.output)?;
    let operation = &op.name;
    let (content_type, body, protocol_header) = match ir.protocol {
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 | RuntimeProtocol::RestJson1 => {
            let mime = match ir.protocol {
                RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
                RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
                _ => "application/json",
            };
            let document = match output
                .members
                .iter()
                .find(|m| m.binding == inventory_wire::Binding::Payload)
            {
                Some(payload) => ir.shape(payload.target)?,
                None => output,
            };
            let mut fields = response_fields(ir, document, 0)?;
            fields["__wire_parity_unknown"] = serde_json::json!(1);
            (mime, Bytes::from(serde_json::to_vec(&fields)?), None)
        }
        RuntimeProtocol::RestXml => {
            let member = output
                .members
                .iter()
                .find(|m| m.binding == inventory_wire::Binding::Payload);
            let root = if op.s3_unwrapped_xml_output {
                output
                    .members
                    .first()
                    .ok_or("missing unwrapped member")?
                    .xml_name()
            } else if let Some(payload) = member {
                payload.xml_name()
            } else {
                output.xml_name()
            };
            ("application/xml", Bytes::from(format!("<{root}/>")), None)
        }
        RuntimeProtocol::AwsQuery => (
            "text/xml",
            Bytes::from(format!(
                "<{operation}Response><{operation}Result><wireParityUnknown>1</wireParityUnknown></{operation}Result></{operation}Response>"
            )),
            None,
        ),
        RuntimeProtocol::Ec2Query => (
            "text/xml",
            Bytes::from(format!(
                "<{operation}Response><wireParityUnknown>1</wireParityUnknown></{operation}Response>"
            )),
            None,
        ),
        RuntimeProtocol::RpcV2Cbor => {
            let mut fields = response_fields(ir, output, 0)?;
            fields["wireParityUnknown"] = serde_json::json!(1);
            let mut encoder = minicbor::Encoder::new(Vec::new());
            cbor_fixture(&mut encoder, &fields)?;
            (
                "application/cbor",
                Bytes::from(encoder.into_writer()),
                Some("rpc-v2-cbor"),
            )
        }
    };
    Ok(ResponseFixture {
        content_type,
        protocol_header,
        body,
    })
}

async fn request_context(transport: ReplayTransport) -> TestResult<Context> {
    let credentials = SharedCredentialsProvider::new(Credentials::new(
        "PARITYACCESSKEY",
        "parity-secret",
        None,
        None,
        "wire-parity",
    ));
    let region = Region::new("us-east-1");
    let client = shared_replay_client(transport);
    let config = aws_types::SdkConfig::builder()
        .region(region.clone())
        .credentials_provider(credentials.clone())
        .build();
    Ok(Context::new(
        ContextOptions {
            region,
            endpoint_url: None,
            credentials_provider: credentials,
            regional_call_scopes: Vec::new(),
            timeout: Duration::from_secs(10),
            max_body_bytes: MAX_CAPTURE,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(client),
        },
        config,
    )
    .await?)
}

type WireCases<'a> = BTreeSet<(&'a str, &'a str)>;

fn load_wire_catalog(bytes: &[u8]) -> TestResult<(Services<'_>, WireCases<'_>)> {
    let catalog = RuntimeCatalog::from_bytes(bytes)?;
    let services = Services::from_runtime(&catalog)?;
    let mut cases = BTreeSet::new();
    for service in Catalog::borrow(bytes)?.services()? {
        let resolved_service = service?;
        let name = resolved_service.name()?;
        for operation in resolved_service.operations()? {
            let resolved_operation = operation?.name()?;
            if catalog.lookup(name, resolved_operation).is_some() {
                cases.insert((name, resolved_operation));
            }
        }
    }
    assert!(!cases.is_empty());
    assert_eq!(cases.len(), catalog.plans().len());
    Ok((services, cases))
}

#[tokio::test]
async fn every_callable_catalog_operation_builds_sends_and_decodes() -> TestResult {
    let bytes = catalog_bytes()?;
    let (services, cases) = load_wire_catalog(&bytes)?;
    let transport = ReplayTransport::new();
    let context = request_context(transport.clone()).await?;
    let mut exercised = 0usize;
    let mut details = Vec::new();
    for (service, operation) in &cases {
        match run_case(service, operation, &services, &context, &transport).await {
            Ok(()) => exercised += 1,
            Err(error) => details.push(format!("{service}.{operation}: {error}")),
        }
    }
    if exercised == cases.len() {
        eprintln!(
            "wire coverage: {exercised} / {} callable operations passed",
            cases.len()
        );
        return Ok(());
    }
    Err(format!(
        "wire coverage: {exercised} / {} callable operations passed; first differences:\n{}",
        cases.len(),
        details.join("\n")
    )
    .into())
}

async fn run_case(
    service: &str,
    name: &str,
    services: &Services<'_>,
    context: &Context,
    transport: &ReplayTransport,
) -> TestResult {
    let ir = services.get(service)?;
    let operation = ir
        .operation(name)
        .ok_or("callable operation is absent from wire IR")?;
    let input = operation_input(ir, operation)?;
    let shape = ir.shape(operation.input)?;
    verify_case(ir, operation, services, context, transport, input).await?;
    if shape.members.iter().any(|member| !member.required) {
        let full = structure_input(ir, shape, &mut BTreeSet::new(), true)?;
        verify_case(ir, operation, services, context, transport, full)
            .await
            .map_err(|error| format!("optional bindings: {error}"))?;
    }
    Ok(())
}

async fn verify_case(
    ir: &ServiceIr,
    operation: &OperationIr,
    services: &Services<'_>,
    context: &Context,
    transport: &ReplayTransport,
    input: Value,
) -> TestResult {
    transport.set_response(response(ir, operation)?)?;
    let scoped = context.with_call_scope(
        "us-east-1",
        "http://wire-coverage.invalid",
        Default::default(),
        MAX_CAPTURE,
    )?;
    let result =
        inventory_wire::invoke(
            services,
            &scoped,
            inventory_wire::OperationTarget {
                service: &ir.name,
                operation: &operation.name,
                signing_name: None,
            },
            input.clone(),
        )
        .await;
    let capture = transport.take_capture(&result)?;
    let page = result.map_err(|error| format!("wire invocation failed: {error:?}"))?;
    let scheme = capture
        .uri
        .scheme_str()
        .ok_or("wire request has no URI scheme")?;
    if !matches!(scheme, "http" | "https") || capture.method.as_str().is_empty() {
        return Err("wire request has no valid HTTP method or scheme".into());
    }
    if capture.headers.get(http::header::AUTHORIZATION).is_none() {
        return Err("wire request was not signed".into());
    }
    if page.record.as_bytes().is_empty() {
        return Err("wire response did not produce a record".into());
    }
    body::verify_request(ir, operation, &input, &capture)?;

    Ok(())
}

fn catalog_bytes() -> TestResult<Vec<u8>> {
    Ok(std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
    )?)
}

const PINNED_REGISTRY: &str = "Body\nEcho\nTraceId\n";
const PINNED_SERVICE: &str = "wire";
const PINNED_OPERATION: &str = "PutBody";
const PINNED_MODEL: &str = r#"{"shapes":{
"wire#BodyParity":{"type":"service","version":"2020-01-01","traits":{"aws.protocols#restJson1":{},"aws.auth#sigv4":{"name":"wire"}}},
"wire#PutBody":{"type":"operation","input":{"target":"wire#PutBodyInput"},"output":{"target":"wire#PutBodyOutput"},"traits":{"smithy.api#http":{"method":"PUT","uri":"/body"}}},
"wire#PutBodyInput":{"type":"structure","members":{
"Body":{"target":"smithy.api#String","traits":{"smithy.api#required":{},"smithy.api#httpPayload":{}}},
"TraceId":{"target":"smithy.api#String","traits":{"smithy.api#required":{},"smithy.api#httpHeader":"X-Wire-Trace"}}
}},
"wire#PutBodyOutput":{"type":"structure","members":{"Echo":{"target":"smithy.api#String"}}}
}}"#;

fn pinned_wire_bytes() -> TestResult<Vec<u8>> {
    let directory = tempfile::tempdir()?;
    let service_dir = directory.path().join("models/wire/service/2020-01-01");
    std::fs::create_dir_all(&service_dir)?;
    std::fs::write(service_dir.join("wire.json"), PINNED_MODEL)?;
    let registry = catalog_tool::smithy::Registry::parse(PINNED_REGISTRY)?;
    Ok(catalog_tool::smithy::build_catalog(
        directory.path(),
        &registry,
        "wire-body-parity-pinned",
    )?)
}

#[tokio::test]
async fn missing_required_payload_member_fails_invocation() -> TestResult {
    let bytes = pinned_wire_bytes()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get(PINNED_SERVICE)?;
    let operation = ir
        .operation(PINNED_OPERATION)
        .ok_or("pinned contract lost its operation")?;
    let input_shape = ir.shape(operation.input)?;
    let payload = input_shape
        .members
        .iter()
        .find(|member| member.binding == Binding::Payload && member.required)
        .ok_or("pinned contract has no required payload member")?;
    let mut input = operation_input(ir, operation)?;
    let Value::Map(fields) = &mut input else {
        return Err("pinned input is not a record map".into());
    };
    fields
        .remove(&Key::Field(payload.field))
        .ok_or("fixture missing payload before mutation")?;
    let transport = ReplayTransport::new();
    let context = request_context(transport.clone()).await?;
    let fixture = response(ir, operation)?;
    transport.set_response(fixture)?;
    let scoped = context.with_call_scope(
        "us-east-1",
        "http://wire-coverage.invalid",
        Default::default(),
        MAX_CAPTURE,
    )?;
    let result =
        inventory_wire::invoke(
            &services,
            &scoped,
            inventory_wire::OperationTarget {
                service: PINNED_SERVICE,
                operation: PINNED_OPERATION,
                signing_name: None,
            },
            input,
        )
        .await;
    let error = result
        .err()
        .ok_or("missing required payload was accepted")?;
    assert_eq!(error.kind, inventory_sdk_runtime::SdkErrorKind::Permanent);
    assert_eq!(error.message, "missing required field Body");
    assert!(
        transport
            .state
            .lock()
            .map_err(|_| "replay state poisoned")?
            .capture
            .is_none()
    );
    Ok(())
}

#[tokio::test]
async fn misbound_payload_is_detected_by_body_parity() -> TestResult {
    let bytes = pinned_wire_bytes()?;
    let services = Services::new(Catalog::borrow(&bytes)?)?;
    let ir = services.get(PINNED_SERVICE)?;
    let operation = ir
        .operation(PINNED_OPERATION)
        .ok_or("pinned contract lost its operation")?;
    let input_shape = ir.shape(operation.input)?;
    let payload = input_shape
        .members
        .iter()
        .find(|member| member.binding == Binding::Payload && member.required)
        .ok_or("pinned contract has no required payload member")?;
    assert!(
        matches!(
            ir.shape(payload.target)?.kind,
            ShapeKind::String | ShapeKind::Enum
        ),
        "pinned payload member {} is not text",
        payload.name
    );
    let other = input_shape
        .members
        .iter()
        .find(|member| {
            member.field != payload.field
                && member.required
                && matches!(
                    ir.shape(member.target).map(|target| &target.kind),
                    Ok(ShapeKind::String | ShapeKind::Enum)
                )
        })
        .ok_or("pinned contract has no required text member distinct from the payload")?;
    let original = Value::Map(BTreeMap::from([
        (
            Key::Field(payload.field),
            Value::Text("pinned-body-payload".to_owned()),
        ),
        (
            Key::Field(other.field),
            Value::Text("pinned-header-other".to_owned()),
        ),
    ]));
    let swapped = Value::Map(BTreeMap::from([
        (
            Key::Field(payload.field),
            Value::Text("pinned-header-other".to_owned()),
        ),
        (
            Key::Field(other.field),
            Value::Text("pinned-body-payload".to_owned()),
        ),
    ]));
    let transport = ReplayTransport::new();
    let context = request_context(transport.clone()).await?;
    let fixture = response(ir, operation)?;
    transport.set_response(fixture)?;
    let scoped = context.with_call_scope(
        "us-east-1",
        "http://wire-coverage.invalid",
        Default::default(),
        MAX_CAPTURE,
    )?;
    let result = inventory_wire::invoke(
        &services,
        &scoped,
        inventory_wire::OperationTarget {
            service: PINNED_SERVICE,
            operation: PINNED_OPERATION,
            signing_name: None,
        },
        swapped.clone(),
    )
    .await;
    let capture = transport.take_capture(&result)?;
    let _page = result.map_err(|error| {
        format!(
            "swapped pinned invocation failed on {PINNED_SERVICE}.{PINNED_OPERATION}: {error:?}"
        )
    })?;
    body::verify_request(ir, operation, &swapped, &capture).map_err(|error| {
        format!(
            "swapped pinned input failed body parity on {PINNED_SERVICE}.{PINNED_OPERATION}: {error}"
        )
    })?;
    assert_eq!(capture.body.as_ref(), b"pinned-header-other");
    let mut wrong_body = original;
    let Value::Map(fields) = &mut wrong_body else {
        return Err("input is not a field map".into());
    };
    fields.insert(
        Key::Field(other.field),
        Value::Text("pinned-body-payload".into()),
    );
    let mismatch = body::verify_request(ir, operation, &wrong_body, &capture)
        .err()
        .ok_or("replaced payload passed body parity")?;
    assert!(
        mismatch.to_string().contains("payload text body mismatch"),
        "{mismatch}"
    );
    Ok(())
}
