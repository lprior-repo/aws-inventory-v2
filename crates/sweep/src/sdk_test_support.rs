use std::{
    error::Error,
    io,
    sync::{Arc, Mutex},
};

use aws_credential_types::{provider::SharedCredentialsProvider, Credentials};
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
    pub(crate) fn new(
        status: StatusCode,
        headers: HeaderMap,
        body: impl Into<Bytes>,
    ) -> Self {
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
    server: JoinHandle<io::Result<()>>,
}

impl SdkReplay {
    pub(crate) async fn new(
        responses: impl IntoIterator<Item = ReplayResponse>,
    ) -> io::Result<Self> {
        let responses = responses.into_iter().collect::<Vec<_>>();
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let address = listener.local_addr()?;
        let (acceptor, ca_pem) = tls_acceptor()?;
        let captured = Arc::new(Mutex::new(Vec::new()));
        let server_captured = Arc::clone(&captured);
        let server = tokio::spawn(serve(listener, acceptor, responses, server_captured));
        Ok(Self {
            endpoint: format!("https://{address}"),
            ca_pem,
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
        let client = shared_http_client(HttpClientOptions {
            extra_ca_pem: Some(self.ca_pem.as_bytes().to_vec()),
            ..HttpClientOptions::default()
        })?;
        Ok(Context::new(ContextOptions {
            region: Region::new(region.to_owned()),
            endpoint_url: Some(self.endpoint.clone()),
            credentials_provider: credentials,
            credential_scope: format!("test-{service}-{operation}"),
            timeout: std::time::Duration::from_secs(30),
            max_body_bytes: 1_048_576,
            cancellation: CancellationToken::new(),
            statistics: None,
            http_client: Some(client),
        })
        .await?)
    }

    pub(crate) fn captured_requests(&self) -> io::Result<Vec<CapturedRequest>> {
        self.captured
            .lock()
            .map(|requests| requests.clone())
            .map_err(|_| io::Error::other("SDK replay request capture was poisoned"))
    }

    pub(crate) async fn finish(&mut self) -> io::Result<Vec<CapturedRequest>> {
        self.server.abort();
        match (&mut self.server).await {
            Ok(Ok(())) => self.captured_requests(),
            Err(error) if error.is_cancelled() => self.captured_requests(),
            Err(error) => Err(io::Error::other(error)),
            Ok(Err(error)) => Err(error),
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
    context: &Context,
    service: &str,
    operation: &str,
    input: Value,
) -> Result<Page, inventory_sdk_runtime::SdkServiceError> {
    inventory_sdk_services::invoke(context, service, operation, input).await
}

pub(crate) async fn invoke_replay(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    region: &str,
    input: &Record,
    body: Vec<u8>,
) -> TestResult<(Page, CapturedRequest)> {
    let (page, request) = invoke_replay_result(plan, region, input, body).await?;
    Ok((page?, request))
}

pub(crate) async fn invoke_replay_result(
    plan: &inventory_core::catalog::runtime::CallablePlan<'_>,
    region: &str,
    input: &Record,
    body: Vec<u8>,
) -> TestResult<(Result<Page, inventory_sdk_runtime::SdkServiceError>, CapturedRequest)> {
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
    let page = invoke(
        &context,
        plan.service_name(),
        plan.operation_name(),
        value_from_record(input)?,
    )
    .await;
    let request = replay
        .finish()
        .await?
        .into_iter()
        .next()
        .ok_or("SDK replay did not capture a request")?;
    Ok((page, request))
}

pub(crate) fn production_fields() -> TestResult<catalog_tool::smithy::Registry> {
    Ok(catalog_tool::smithy::Registry::parse(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catalog/field-ids.txt"
    )))?)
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

fn json_to_value(
    fields: &catalog_tool::smithy::Registry,
    input: &Json,
) -> TestResult<Value> {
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

fn tls_acceptor() -> io::Result<(TlsAcceptor, String)> {
    let certificate = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()])
        .map_err(io::Error::other)?;
    let ca_pem = certificate.cert.pem();
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(
        rustls::pki_types::PrivatePkcs8KeyDer::from(certificate.signing_key.serialize_der()),
    );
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
    for response in responses {
        let (socket, _) = listener.accept().await?;
        let mut socket = acceptor.accept(socket).await?;
        let request = read_request(&mut socket).await?;
        captured
            .lock()
            .map_err(|_| io::Error::other("SDK replay request capture was poisoned"))?
            .push(request);
        write_response(&mut socket, response).await?;
    }
    Ok(())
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
    let body_length = headers
        .get(http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .map(str::parse::<usize>)
        .transpose()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
        .map_or(0, |length| length);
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
