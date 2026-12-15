use std::{
    error::Error,
    io,
    sync::{Arc, Mutex},
};

use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri};
use inventory_core::record::{Float, Key, Record, Value, ValueRef};
use inventory_sdk_runtime::{
    Context, ContextOptions, HttpClientOptions, Page, Region, shared_http_client,
};
use serde_json::Value as Json;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};
use tokio_rustls::{TlsAcceptor, rustls};
use tokio_util::sync::CancellationToken;

pub(crate) type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Clone, Debug)]
pub(crate) struct ReplayResponse {
    pub(crate) status: StatusCode,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Bytes,
}

impl ReplayResponse {
    pub(crate) fn new(status: StatusCode, headers: HeaderMap, body: impl Into<Bytes>) -> Self {
        Self {
            status,
            headers,
            body: body.into(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CapturedRequest {
    pub(crate) method: Method,
    pub(crate) uri: Uri,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Bytes,
}

pub(crate) struct SdkReplay {
    endpoint: String,
    ca_pem: String,
    captured: Arc<Mutex<Vec<CapturedRequest>>>,
    expected_requests: usize,
    server: JoinHandle<io::Result<()>>,
}

impl SdkReplay {
    pub(crate) async fn new(
        responses: impl IntoIterator<Item = ReplayResponse>,
    ) -> io::Result<Self> {
        Self::new_inner(responses, false).await
    }

    /// Loopback-only replay for tests whose client environment does not resolve
    /// the hostname used by the broader host-prefix fixtures.
    pub(crate) async fn new_loopback(
        responses: impl IntoIterator<Item = ReplayResponse>,
    ) -> io::Result<Self> {
        Self::new_inner(responses, true).await
    }

    async fn new_inner(
        responses: impl IntoIterator<Item = ReplayResponse>,
        loopback: bool,
    ) -> io::Result<Self> {
        let responses = responses.into_iter().collect::<Vec<_>>();
        let expected_requests = responses.len();
        let listener = TcpListener::bind(("::1", 0)).await?;
        let address = listener.local_addr()?;
        let (acceptor, ca_pem) = tls_acceptor()?;
        let captured = Arc::new(Mutex::new(Vec::new()));
        let server_captured = Arc::clone(&captured);
        let server = tokio::spawn(serve(listener, acceptor, responses, server_captured));
        Ok(Self {
            endpoint: if loopback {
                format!("https://[::1]:{}", address.port())
            } else {
                format!("https://{REPLAY_HOST}:{}", address.port())
            },
            ca_pem,
            expected_requests,
            captured,
            server,
        })
    }

    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub(crate) fn ca_pem(&self) -> &str {
        &self.ca_pem
    }

    pub(crate) async fn context(
        &self,
        region: &str,
        service: &str,
        operation: &str,
    ) -> TestResult<Context> {
        let credentials = SharedCredentialsProvider::new(Credentials::new(
            "FIXTUREKEY",
            "fixture-secret",
            None,
            None,
            "inventory-sdk-test",
        ));
        let sdk_config = aws_types::SdkConfig::builder()
            .region(Region::new(region.to_owned()))
            .credentials_provider(credentials.clone())
            .build();
        let client = shared_http_client(HttpClientOptions {
            native_roots: false,
            extra_ca_pem: Some(self.ca_pem.as_bytes().to_vec()),
            ..HttpClientOptions::default()
        })?;
        Ok(Context::new(
            ContextOptions {
                region: Region::new(region.to_owned()),
                endpoint_url: Some(self.endpoint.clone()),
                credentials_provider: credentials.clone(),
                credential_scope: format!("test-{service}-{operation}"),
                timeout: std::time::Duration::from_secs(30),
                max_body_bytes: 1_048_576,
                cancellation: CancellationToken::new(),
                statistics: None,
                http_client: Some(client),
            },
            sdk_config,
        )
        .await?)
    }

    pub(crate) fn captured_requests(&self) -> io::Result<Vec<CapturedRequest>> {
        self.captured
            .lock()
            .map(|requests| requests.clone())
            .map_err(|_| io::Error::other("SDK replay request capture was poisoned"))
    }

    pub(crate) async fn finish(&mut self) -> io::Result<Vec<CapturedRequest>> {
        match tokio::time::timeout(std::time::Duration::from_secs(2), &mut self.server).await {
            Ok(Ok(Ok(()))) => self.captured_requests(),
            Ok(Ok(Err(error))) => Err(error),
            Ok(Err(error)) => Err(io::Error::other(error)),
            Err(_) => {
                let captured = self.captured_requests()?;
                let unserved = self.expected_requests.saturating_sub(captured.len());
                self.server.abort();
                match (&mut self.server).await {
                    Err(error) if error.is_cancelled() => Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!(
                            "SDK replay timed out with {unserved} scripted response(s) unserved"
                        ),
                    )),
                    Err(error) => Err(io::Error::other(error)),
                    Ok(Err(error)) => Err(error),
                    Ok(Ok(())) => self.captured_requests(),
                }
            }
        }
    }
}

impl Drop for SdkReplay {
    fn drop(&mut self) {
        self.server.abort();
    }
}

pub(crate) fn value_from_record(record: &Record) -> TestResult<Value> {
    Ok(ValueRef::Map(record.root()).to_value()?)
}

pub(crate) async fn invoke(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    context: &Context,
    service: &str,
    operation: &str,
    input: Value,
) -> Result<Page, inventory_sdk_runtime::SdkServiceError> {
    invoke_with_signing_name(catalog, context, service, operation, input, None).await
}

async fn invoke_with_signing_name(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    context: &Context,
    service: &str,
    operation: &str,
    input: Value,
    endpoint_signing_name: Option<&str>,
) -> Result<Page, inventory_sdk_runtime::SdkServiceError> {
    #[cfg(feature = "sdk-clients")]
    {
        let _ = (catalog, endpoint_signing_name);
        inventory_sdk_services::invoke(context, service, operation, input).await
    }
    #[cfg(not(feature = "sdk-clients"))]
    {
        let services = inventory_wire::Services::from_runtime(catalog)
            .map_err(inventory_sdk_runtime::SdkServiceError::from)?;
        match endpoint_signing_name {
            Some(signing_name) => {
                inventory_wire::invoke_at(
                    &services,
                    context,
                    service,
                    operation,
                    input,
                    signing_name,
                )
                .await
            }
            None => inventory_wire::invoke(&services, context, service, operation, input).await,
        }
    }
}

pub(crate) async fn invoke_replay(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    region: &str,
    input: &Record,
    body: Vec<u8>,
) -> TestResult<(Page, CapturedRequest)> {
    let (page, request) = invoke_replay_result(catalog, plan, region, input, body).await?;
    Ok((page?, request))
}

pub(crate) async fn invoke_replay_result(
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    region: &str,
    input: &Record,
    body: Vec<u8>,
) -> TestResult<(
    Result<Page, inventory_sdk_runtime::SdkServiceError>,
    CapturedRequest,
)> {
    use inventory_core::catalog::runtime::RuntimeProtocol;

    let content_type = match plan.protocol() {
        RuntimeProtocol::AwsJson10 => "application/x-amz-json-1.0",
        RuntimeProtocol::AwsJson11 => "application/x-amz-json-1.1",
        RuntimeProtocol::RestJson1 => "application/json",
        RuntimeProtocol::RestXml => "application/xml",
        RuntimeProtocol::AwsQuery => "text/xml",
        RuntimeProtocol::RpcV2Cbor => "application/cbor",
        _ => return Err("unsupported SDK replay protocol".into()),
    };
    let mut headers = HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static(content_type),
    );
    let mut replay = SdkReplay::new([ReplayResponse::new(StatusCode::OK, headers, body)]).await?;
    let context = replay
        .context(region, plan.service_name(), plan.operation_name())
        .await?
        .with_exclusions(plan.excluded_members());
    let endpoint_signing_name = inventory_core::inventory::RegionId::parse(region)
        .ok()
        .and_then(|region| crate::execution::routing::resolve(plan, &region).ok())
        .map(|endpoint| endpoint.signing_name);
    let page = invoke_with_signing_name(
        catalog,
        &context,
        plan.service_name(),
        plan.operation_name(),
        value_from_record(input)?,
        endpoint_signing_name.as_deref(),
    )
    .await;
    let replay_result = replay.finish().await;
    let requests = match (&page, replay_result) {
        (_, Ok(requests)) => requests,
        (Err(sdk_error), Err(replay_error)) => {
            return Err(io::Error::other(format!(
                "SDK invocation failed before request capture: {sdk_error}; replay failed: {replay_error}"
            ))
            .into());
        }
        (_, Err(error)) => return Err(error.into()),
    };
    let request = requests.into_iter().next().ok_or_else(|| match &page {
        Ok(_) => io::Error::other("SDK replay did not capture a request"),
        Err(error) => io::Error::other(format!(
            "SDK invocation failed before request capture: {error}"
        )),
    })?;
    Ok((page, request))
}

pub(crate) fn production_fields() -> TestResult<catalog_tool::smithy::Registry> {
    Ok(catalog_tool::smithy::Registry::parse(include_str!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/field-ids.txt")
    ))?)
}

pub(crate) fn record_from_json(
    fields: &catalog_tool::smithy::Registry,
    input: &Json,
) -> TestResult<Record> {
    let value = json_to_value(fields, input)?;
    match value {
        Value::Map(_) => Ok(Record::encode(&value)?),
        _ => Err("record fixture root must be a JSON object".into()),
    }
}

fn json_to_value(fields: &catalog_tool::smithy::Registry, input: &Json) -> TestResult<Value> {
    match input {
        Json::Null => Ok(Value::Null),
        Json::Bool(value) => Ok(Value::Bool(*value)),
        Json::Number(number) => {
            if let Some(value) = number.as_i64() {
                return Ok(Value::Int(value));
            }
            if let Some(value) = number.as_u64() {
                return Ok(Value::Int(i64::try_from(value)?));
            }
            number
                .as_f64()
                .map(|value| Value::Float(Float::new(value)))
                .ok_or_else(|| "unsupported JSON number".into())
        }
        Json::String(value) => Ok(Value::Text(value.clone())),
        Json::Array(values) => values
            .iter()
            .map(|value| json_to_value(fields, value))
            .collect::<TestResult<Vec<_>>>()
            .map(Value::List),
        Json::Object(values) => values
            .iter()
            .map(|(name, value)| {
                let field = fields.id(name).ok_or("record field absent from catalog")?;
                Ok((Key::Field(field), json_to_value(fields, value)?))
            })
            .collect::<TestResult<std::collections::BTreeMap<_, _>>>()
            .map(Value::Map),
    }
}

/// Replay authority. A subdomain of `localhost` resolves to loopback, and so do
/// names built by prepending a Smithy `hostPrefix` (`api.replay.localhost`,
/// `control-storage-replay.localhost`), which bare `localhost` cannot offer for
/// hyphen prefixes.
const REPLAY_HOST: &str = "replay.localhost";

/// Modeled Smithy `hostPrefix` values, as literal labels. webpki rejects a
/// wildcard over `localhost` and cannot match hyphen prefixes or nested labels
/// with one, so every concrete name gets its own SAN.
const REPLAY_HOST_PREFIXES: [&str; 37] = [
    "analytics-",
    "api-fulfill.",
    "api.",
    "control-storage-",
    "cp.",
    "cp.geofencing.",
    "cp.maps.",
    "cp.metadata.",
    "cp.places.",
    "cp.routes.",
    "cp.tracking.",
    "data-",
    "data.",
    "dataplane.",
    "datatransformation.",
    "dp.",
    "env.",
    "geofencing.",
    "management.",
    "maps.",
    "metadata.",
    "monitor.",
    "ops.",
    "places.",
    "query-",
    "routes.",
    "runtime-",
    "runtime.",
    "scheduling.",
    "storage-",
    "s3express-control.",
    "stream-",
    "streaming.",
    "sync-",
    "tags-",
    "workflows-",
    "123456789012.",
];

fn tls_acceptor() -> io::Result<(TlsAcceptor, String)> {
    let names = [
        "127.0.0.1".to_owned(),
        "::1".to_owned(),
        "localhost".to_owned(),
        REPLAY_HOST.to_owned(),
    ]
    .into_iter()
    .chain(
        REPLAY_HOST_PREFIXES
            .iter()
            .map(|prefix| format!("{prefix}{REPLAY_HOST}")),
    )
    .collect::<Vec<_>>();
    let certificate = rcgen::generate_simple_self_signed(names).map_err(io::Error::other)?;
    let ca_pem = certificate.cert.pem();
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(rustls::pki_types::PrivatePkcs8KeyDer::from(
        certificate.signing_key.serialize_der(),
    ));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(vec![certificate.cert.der().clone()], key)
        .map_err(io::Error::other)?;
    Ok((TlsAcceptor::from(Arc::new(config)), ca_pem))
}

async fn serve(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    responses: Vec<ReplayResponse>,
    captured: Arc<Mutex<Vec<CapturedRequest>>>,
) -> io::Result<()> {
    for (index, response) in responses.into_iter().enumerate() {
        let (socket, _) =
            tokio::time::timeout(std::time::Duration::from_secs(5), listener.accept())
                .await
                .map_err(|_| replay_timeout(index, "accept"))??;
        let mut socket =
            tokio::time::timeout(std::time::Duration::from_secs(5), acceptor.accept(socket))
                .await
                .map_err(|_| replay_timeout(index, "TLS handshake"))??;
        let request =
            tokio::time::timeout(std::time::Duration::from_secs(5), read_request(&mut socket))
                .await
                .map_err(|_| replay_timeout(index, "request read"))??;
        captured
            .lock()
            .map_err(|_| io::Error::other("SDK replay request capture was poisoned"))?
            .push(request);
        write_response(&mut socket, response).await?;
    }
    Ok(())
}

fn replay_timeout(index: usize, stage: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::TimedOut,
        format!("SDK replay response {index} timed out during {stage}"),
    )
}

async fn read_request(
    socket: &mut tokio_rustls::server::TlsStream<TcpStream>,
) -> io::Result<CapturedRequest> {
    let mut head = Vec::with_capacity(1024);
    let mut byte = [0_u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        socket.read_exact(&mut byte).await?;
        head.push(byte[0]);
        if head.len() > 65_536 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request headers exceed 64 KiB",
            ));
        }
    }
    let head = std::str::from_utf8(&head)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let mut lines = head.split("\r\n");
    let line = lines
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "request line absent"))?;
    let mut parts = line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "request method absent"))?
        .parse()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let uri = parts
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "request URI absent"))?
        .parse()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let headers = lines.take_while(|line| !line.is_empty()).try_fold(
        HeaderMap::new(),
        |mut headers, line| {
            let (name, value) = line.split_once(':').ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "malformed request header")
            })?;
            let name = HeaderName::from_bytes(name.trim().as_bytes())
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            let value = value
                .trim()
                .parse()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            headers.append(name, value);
            Ok::<_, io::Error>(headers)
        },
    )?;
    if headers.contains_key(http::header::TRANSFER_ENCODING) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "chunked SDK replay requests are unsupported",
        ));
    }
    let body_length = match headers.get(http::header::CONTENT_LENGTH) {
        Some(value) => value
            .to_str()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
            .parse::<usize>()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?,
        None => 0,
    };
    if body_length > 16 * 1024 * 1024 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "request body exceeds 16 MiB",
        ));
    }
    let mut body = vec![0; body_length];
    socket.read_exact(&mut body).await?;
    Ok(CapturedRequest {
        method,
        uri,
        headers,
        body: Bytes::from(body),
    })
}

async fn write_response(
    socket: &mut tokio_rustls::server::TlsStream<TcpStream>,
    response: ReplayResponse,
) -> io::Result<()> {
    let reason = response
        .status
        .canonical_reason()
        .map_or("Response", |reason| reason);
    let mut head = format!("HTTP/1.1 {} {}\r\n", response.status.as_u16(), reason);
    let mut has_length = false;
    for (name, value) in &response.headers {
        has_length |= name == http::header::CONTENT_LENGTH;
        head.push_str(name.as_str());
        head.push_str(": ");
        head.push_str(value.to_str().map_err(io::Error::other)?);
        head.push_str("\r\n");
    }
    if !has_length {
        head.push_str(&format!("content-length: {}\r\n", response.body.len()));
    }
    head.push_str("connection: close\r\n\r\n");
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(&response.body).await?;
    socket.shutdown().await
}
#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sdk_test_support_finish_reports_unserved_responses() -> TestResult {
        let mut replay = SdkReplay::new([ReplayResponse::new(
            StatusCode::OK,
            HeaderMap::new(),
            Bytes::new(),
        )])
        .await?;
        let error = match replay.finish().await {
            Ok(_) => return Err("unfinished SDK replay unexpectedly succeeded".into()),
            Err(error) => error,
        };
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(
            error
                .to_string()
                .contains("1 scripted response(s) unserved")
        );
        Ok(())
    }
}
