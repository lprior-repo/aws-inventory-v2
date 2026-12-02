use std::fmt;
use std::future::{Future, poll_fn};
use std::io;
use std::io::Read as StdRead;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::task::{Context as TaskContext, Poll};
use std::time::{Duration, Instant};

use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::http::telemetry::ConnectionUsage;
use aws_smithy_runtime_api::client::orchestrator::{HttpRequest, HttpResponse};
use aws_smithy_runtime_api::client::result::ConnectorError;
use aws_smithy_runtime_api::client::{
    http::{
        HttpClient, HttpConnector, HttpConnectorFuture, HttpConnectorSettings, SharedHttpClient,
        SharedHttpConnector,
    },
    runtime_components::RuntimeComponents,
};
use aws_smithy_types::body::SdkBody;
use bytes::Bytes;
use futures_util::stream;
use http::header::{ACCEPT_ENCODING, CONTENT_ENCODING, CONTENT_LENGTH};
use http::{HeaderValue, Uri};
use http_body::Frame;
use http_body_util::{BodyExt, StreamBody};
use hyper::rt::{Read, ReadBufCursor, Write};
use hyper_rustls::HttpsConnectorBuilder;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::{
    Connected, Connection, HttpConnector as HyperTcpConnector,
};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use inventory_engine::limiter::ApiError;
use rustls::RootCertStore;
use rustls_pki_types::{CertificateDer, pem::PemObject};
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tower_service::Service;

use crate::response_metadata::ResponseBodyEof;
use crate::stats::{SharedStatistics, SocketTelemetry};

pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const DEFAULT_MAX_CONNECTIONS: usize = 4096;
pub const IDLE_TIMEOUT_RANGE: std::ops::RangeInclusive<Duration> =
    Duration::from_millis(1)..=Duration::from_secs(90);
static NEXT_CONNECTION_ID: AtomicU64 = AtomicU64::new(1);

type HyperClient =
    Client<MetadataConnector<hyper_rustls::HttpsConnector<LimitedTcpConnector>>, SdkBody>;
type ConnectFuture<T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send>>;

#[derive(Clone, Debug)]
pub struct HttpClientOptions {
    pub pool_idle_timeout: Option<Duration>,
    pub max_idle_per_host: usize,
    pub max_connections: usize,
    pub connect_timeout: Duration,
    pub native_roots: bool,
    pub extra_ca_pem: Option<Vec<u8>>,
}

impl Default for HttpClientOptions {
    fn default() -> Self {
        Self {
            pool_idle_timeout: Some(Duration::from_secs(90)),
            max_idle_per_host: 50,
            max_connections: DEFAULT_MAX_CONNECTIONS,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            native_roots: true,
            extra_ca_pem: None,
        }
    }
}

pub fn shared_http_client(options: HttpClientOptions) -> Result<SharedHttpClient, ApiError> {
    validate_client_options(&options)?;
    let tls_config = tls_config(&options)?;
    let mut inner = HyperTcpConnector::new();
    inner.set_nodelay(true);
    inner.enforce_http(false);
    let telemetry = Arc::new(SocketTelemetry::default());
    let tcp = LimitedTcpConnector {
        inner,
        permits: Arc::new(Semaphore::new(options.max_connections)),
        telemetry: Arc::clone(&telemetry),
    };
    let connector = HttpsConnectorBuilder::new()
        .with_tls_config(tls_config)
        .https_or_http()
        .enable_http1()
        .enable_http2()
        .wrap_connector(tcp);
    let connector = MetadataConnector {
        inner: connector,
        connect_timeout: options.connect_timeout,
        telemetry,
    };
    let client = Client::builder(TokioExecutor::new())
        .pool_timer(TokioTimer::new())
        .pool_idle_timeout(options.pool_idle_timeout)
        .pool_max_idle_per_host(options.max_idle_per_host)
        .build(connector);
    Ok(SharedHttpClient::new(SdkHttpClient { client }))
}

fn validate_client_options(options: &HttpClientOptions) -> Result<(), ApiError> {
    if options.max_connections == 0 || options.max_connections > Semaphore::MAX_PERMITS {
        return Err(ApiError::InvalidConfig(
            "max connections must be within semaphore capacity".to_owned(),
        ));
    }
    if options.connect_timeout.is_zero() {
        return Err(ApiError::InvalidConfig(
            "connect timeout must be positive".to_owned(),
        ));
    }
    Ok(())
}

fn tls_config(options: &HttpClientOptions) -> Result<rustls::ClientConfig, ApiError> {
    let mut roots = RootCertStore::empty();
    if options.native_roots {
        let native = rustls_native_certs::load_native_certs();
        if let Some(error) = native.errors.first() {
            return Err(ApiError::InvalidConfig(error.to_string()));
        }
        native.certs.into_iter().try_for_each(|certificate| {
            roots
                .add(certificate)
                .map_err(|error| ApiError::InvalidConfig(error.to_string()))
        })?;
    }
    if let Some(pem) = options.extra_ca_pem.as_deref() {
        let mut certificate_count = 0_usize;
        CertificateDer::pem_slice_iter(pem).try_for_each(|certificate| {
            let certificate =
                certificate.map_err(|error| ApiError::InvalidConfig(error.to_string()))?;
            roots
                .add(certificate)
                .map_err(|error| ApiError::InvalidConfig(error.to_string()))?;
            certificate_count = certificate_count.saturating_add(1);
            Ok::<(), ApiError>(())
        })?;
        if certificate_count == 0 {
            return Err(ApiError::InvalidConfig(
                "CA bundle contains no certificates".to_owned(),
            ));
        }
    }
    Ok(rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth())
}

#[derive(Clone)]
struct SdkHttpClient {
    client: HyperClient,
}

impl fmt::Debug for SdkHttpClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SdkHttpClient")
            .finish_non_exhaustive()
    }
}

impl HttpClient for SdkHttpClient {
    fn http_connector(
        &self,
        _settings: &HttpConnectorSettings,
        _components: &RuntimeComponents,
    ) -> SharedHttpConnector {
        SharedHttpConnector::new(SdkConnector {
            client: self.client.clone(),
        })
    }
}

#[derive(Clone)]
struct SdkConnector {
    client: HyperClient,
}

impl fmt::Debug for SdkConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SdkConnector")
            .finish_non_exhaustive()
    }
}

impl HttpConnector for SdkConnector {
    fn call(&self, request: HttpRequest) -> HttpConnectorFuture {
        let client = self.client.clone();
        HttpConnectorFuture::new(async move {
            let mut request = request
                .try_into_http1x()
                .map_err(|error| ConnectorError::other(Box::new(error), None))?;
            request
                .headers_mut()
                .entry(ACCEPT_ENCODING)
                .or_insert(HeaderValue::from_static("gzip"));
            let response = client.request(request).await.map_err(|error| {
                let has_timeout = std::iter::successors(
                    Some(&error as &(dyn std::error::Error + 'static)),
                    |source| source.source(),
                )
                .any(|source| {
                    source
                        .downcast_ref::<io::Error>()
                        .is_some_and(|source| source.kind() == io::ErrorKind::TimedOut)
                });
                if has_timeout {
                    ConnectorError::timeout(Box::new(error))
                } else {
                    ConnectorError::other(Box::new(error), None)
                }
            })?;
            let connection_id = response.extensions().get::<ConnInfo>().map(|info| info.id);
            let version = response.version();
            let mut response = response.map(SdkBody::from_body_1_x);
            response
                .extensions_mut()
                .insert(ResponseBodyEof::new());
            if let Some(connection_id) = connection_id {
                response.extensions_mut().insert(connection_id);
            }
            response.extensions_mut().insert(version);
            HttpResponse::try_from(response)
                .map_err(|error| ConnectorError::other(Box::new(error), None))
        })
    }
}

#[derive(Clone, Debug)]
struct ConnInfo {
    id: u64,
    version: http::Version,
    served: Arc<AtomicBool>,
    recorded: Arc<AtomicBool>,
    host: Box<str>,
    handshake_ns: u64,
    telemetry: Arc<SocketTelemetry>,
}

#[derive(Clone)]
struct LimitedTcpConnector {
    inner: HyperTcpConnector,
    permits: Arc<Semaphore>,
    telemetry: Arc<SocketTelemetry>,
}

impl fmt::Debug for LimitedTcpConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LimitedTcpConnector")
            .finish_non_exhaustive()
    }
}

impl Service<Uri> for LimitedTcpConnector {
    type Response = PermittedIo<TokioIo<CountingStream>>;
    type Error = io::Error;
    type Future = ConnectFuture<Self::Response>;

    fn poll_ready(&mut self, context: &mut TaskContext<'_>) -> Poll<Result<(), Self::Error>> {
        match self.inner.poll_ready(context) {
            Poll::Ready(Ok(())) => Poll::Ready(Ok(())),
            Poll::Ready(Err(error)) => Poll::Ready(Err(io::Error::other(error))),
            Poll::Pending => Poll::Pending,
        }
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        let mut inner = self.inner.clone();
        let permits = Arc::clone(&self.permits);
        let telemetry = Arc::clone(&self.telemetry);
        Box::pin(async move {
            let permit = permits.acquire_owned().await.map_err(io::Error::other)?;
            poll_fn(|context| inner.poll_ready(context))
                .await
                .map_err(io::Error::other)?;
            let stream = inner
                .call(uri)
                .await
                .map_err(io::Error::other)?
                .into_inner();
            telemetry.opened();
            Ok(PermittedIo {
                inner: TokioIo::new(CountingStream {
                    inner: stream,
                    telemetry: Arc::clone(&telemetry),
                }),
                _permit: permit,
                telemetry,
            })
        })
    }
}

struct CountingStream {
    inner: TcpStream,
    telemetry: Arc<SocketTelemetry>,
}

impl Connection for CountingStream {
    fn connected(&self) -> Connected {
        Connected::new()
    }
}
impl AsyncRead for CountingStream {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let before = buffer.filled().len();
        let result = Pin::new(&mut this.inner).poll_read(context, buffer);
        let received = buffer.filled().len().saturating_sub(before);
        this.telemetry.bytes_read(u64_or_max(received));
        result
    }
}

impl AsyncWrite for CountingStream {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write(context, buffer)
    }

    fn poll_flush(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(context)
    }

    fn poll_shutdown(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(context)
    }
}

struct PermittedIo<T> {
    inner: T,
    _permit: tokio::sync::OwnedSemaphorePermit,
    telemetry: Arc<SocketTelemetry>,
}

impl<T> Drop for PermittedIo<T> {
    fn drop(&mut self) {
        self.telemetry.closed();
    }
}

impl<T: Connection> Connection for PermittedIo<T> {
    fn connected(&self) -> Connected {
        self.inner.connected()
    }
}

impl<T: Read + Unpin> Read for PermittedIo<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: ReadBufCursor<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(context, buffer)
    }
}

impl<T: Write + Unpin> Write for PermittedIo<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(context, buffer)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffers: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write_vectored(context, buffers)
    }
}
#[derive(Clone)]
struct MetadataConnector<C> {
    inner: C,
    connect_timeout: Duration,
    telemetry: Arc<SocketTelemetry>,
}

impl<C: fmt::Debug> fmt::Debug for MetadataConnector<C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MetadataConnector")
            .field("connect_timeout", &self.connect_timeout)
            .finish_non_exhaustive()
    }
}

impl<C> Service<Uri> for MetadataConnector<C>
where
    C: Service<Uri> + Clone + Send + 'static,
    C::Response: Connection + Read + Write + Unpin + Send + 'static,
    C::Error: Into<BoxError>,
    C::Future: Unpin + Send + 'static,
{
    type Response = ConnectionWithInfo<C::Response>;
    type Error = io::Error;
    type Future = ConnectFuture<Self::Response>;

    fn poll_ready(&mut self, context: &mut TaskContext<'_>) -> Poll<Result<(), Self::Error>> {
        match self.inner.poll_ready(context) {
            Poll::Ready(Ok(())) => Poll::Ready(Ok(())),
            Poll::Ready(Err(error)) => Poll::Ready(Err(into_io_error(error))),
            Poll::Pending => Poll::Pending,
        }
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        let mut inner = self.inner.clone();
        let connect_timeout = self.connect_timeout;
        let telemetry = Arc::clone(&self.telemetry);
        Box::pin(async move {
            let host = uri
                .host()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "URI host missing"))?
                .to_owned();
            let tls = uri.scheme_str() == Some("https");
            let started = Instant::now();
            let connection = timeout(connect_timeout, async {
                poll_fn(|context| inner.poll_ready(context))
                    .await
                    .map_err(into_io_error)?;
                inner.call(uri).await.map_err(into_io_error)
            })
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "connection timed out"))??;
            let connected = connection.connected();
            let version = if connected.is_negotiated_h2() {
                http::Version::HTTP_2
            } else {
                http::Version::HTTP_11
            };
            let handshake_ns = if tls {
                u64::try_from(started.elapsed().as_nanos()).map_or(u64::MAX, preserve)
            } else {
                0
            };
            let info = ConnInfo {
                id: next_connection_id()?,
                version,
                served: Arc::new(AtomicBool::new(false)),
                recorded: Arc::new(AtomicBool::new(false)),
                host: host.into_boxed_str(),
                handshake_ns,
                telemetry,
            };
            Ok(ConnectionWithInfo {
                inner: connection,
                info,
            })
        })
    }
}

fn next_connection_id() -> io::Result<u64> {
    NEXT_CONNECTION_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .map_err(|_| io::Error::other("connection identifier space exhausted"))
}

fn into_io_error<E: Into<BoxError>>(error: E) -> io::Error {
    io::Error::other(error.into())
}

struct ConnectionWithInfo<T> {
    inner: T,
    info: ConnInfo,
}

impl<T: Connection> Connection for ConnectionWithInfo<T> {
    fn connected(&self) -> Connected {
        self.inner.connected().extra(self.info.clone())
    }
}

impl<T: Read + Unpin> Read for ConnectionWithInfo<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: ReadBufCursor<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(context, buffer)
    }
}

impl<T: Write + Unpin> Write for ConnectionWithInfo<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(context, buffer)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffers: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write_vectored(context, buffers)
    }
}

#[derive(Debug, Error)]
pub enum BodyLimitError {
    #[error("SDK response body exceeds configured maximum of {limit} bytes")]
    TooLarge { limit: usize },
}

#[derive(Clone)]
pub(crate) struct CappedHttpClient {
    inner: SharedHttpClient,
    max_body_bytes: usize,
    stats: SharedStatistics,
}

impl CappedHttpClient {
    pub(crate) fn new(
        inner: SharedHttpClient,
        max_body_bytes: usize,
        stats: SharedStatistics,
    ) -> Self {
        Self {
            inner,
            max_body_bytes,
            stats,
        }
    }
}

impl fmt::Debug for CappedHttpClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CappedHttpClient")
            .field("max_body_bytes", &self.max_body_bytes)
            .finish_non_exhaustive()
    }
}

impl HttpClient for CappedHttpClient {
    fn http_connector(
        &self,
        settings: &HttpConnectorSettings,
        components: &RuntimeComponents,
    ) -> SharedHttpConnector {
        SharedHttpConnector::new(CappedConnector {
            inner: self.inner.http_connector(settings, components),
            max_body_bytes: self.max_body_bytes,
            stats: self.stats.clone(),
        })
    }
}

struct CappedConnector {
    inner: SharedHttpConnector,
    max_body_bytes: usize,
    stats: SharedStatistics,
}

impl fmt::Debug for CappedConnector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CappedConnector")
            .field("max_body_bytes", &self.max_body_bytes)
            .finish_non_exhaustive()
    }
}

impl HttpConnector for CappedConnector {
    fn call(&self, request: HttpRequest) -> HttpConnectorFuture {
        self.stats.request_sent();
        let stats = self.stats.clone();
        let max_body_bytes = self.max_body_bytes;
        let host = match Uri::try_from(request.uri()) {
            Ok(uri) => uri.host().map(str::to_owned),
            Err(_) => None,
        };
        if let Some(host) = host.as_deref() {
            stats.record_host(host);
        }
        let inner = self.inner.call(request);
        HttpConnectorFuture::new(async move {
            let response = match inner.await {
                Ok(response) => response,
                Err(error) => {
                    stats.request_error();
                    return Err(error);
                }
            };
            if let Some(info) = response.extension::<ConnInfo>() {
                if !info.recorded.swap(true, Ordering::Relaxed) {
                    stats.record_connection(&info.host, info.handshake_ns);
                }
                stats.track_socket_telemetry(Arc::clone(&info.telemetry));
                let usage = if info.served.swap(true, Ordering::Relaxed) {
                    ConnectionUsage::Reused
                } else {
                    ConnectionUsage::Fresh
                };
                stats.record_request(usage, info.version);
            }
            let http_error = u16::from(response.status()) >= 400;
            if http_error {
                stats.request_error();
            }
            match prepare_response(response, max_body_bytes, stats.clone(), http_error).await {
                Ok(response) => Ok(response),
                Err(error) => {
                    if !http_error {
                        stats.request_error();
                    }
                    Err(ConnectorError::other(error, None))
                }
            }
        })
    }
}

fn bounded_response(
    mut response: HttpResponse,
    limit: usize,
    stats: SharedStatistics,
    http_error: bool,
) -> Result<HttpResponse, BodyLimitError> {
    let body = response.take_body();
    let maximum = u64_or_max(limit);
    if body.content_length().is_some_and(|size| size > maximum) {
        return Err(BodyLimitError::TooLarge { limit });
    }
    let body_eof = response.extension::<ResponseBodyEof>().cloned();
    let capped_body = stream::try_unfold(
        (body, 0_u64, body_eof),
        move |(mut body, total, body_eof)| {
            let stats = stats.clone();
            async move {
                match body.frame().await {
                    None => {
                        if let Some(body_eof) = body_eof.as_ref() {
                            body_eof.mark_complete();
                        }
                        Ok(None)
                    }
                    Some(Err(error)) => {
                        if !http_error {
                            stats.request_error();
                        }
                        Err(error)
                    }
                    Some(Ok(frame)) => match frame.into_data() {
                        Ok(bytes) => {
                            let chunk_size = u64_or_max(bytes.len());
                            let next_total = match total.checked_add(chunk_size) {
                                Some(total) if total <= maximum => total,
                                _ => {
                                    if !http_error {
                                        stats.request_error();
                                    }
                                    let error: BoxError =
                                        Box::new(BodyLimitError::TooLarge { limit });
                                    return Err(error);
                                }
                            };
                            Ok(Some((Frame::data(bytes), (body, next_total, body_eof))))
                        }
                        Err(frame) => Ok(Some((frame, (body, total, body_eof)))),
                    },
                }
            }
        },
    );
    *response.body_mut() = SdkBody::from_body_1_x(StreamBody::new(capped_body));
    Ok(response)
}
async fn prepare_response(
    response: HttpResponse,
    limit: usize,
    stats: SharedStatistics,
    http_error: bool,
) -> Result<HttpResponse, BoxError> {
    let mut response = bounded_response(response, limit, stats, http_error)?;
    if http_error {
        let body = response.take_body().collect().await?.to_bytes();
        *response.body_mut() = SdkBody::from(body);
    }
    decode_gzip_response(response, limit).await
}
async fn decode_gzip_response(
    mut response: HttpResponse,
    limit: usize,
) -> Result<HttpResponse, BoxError> {
    let is_gzip = response.headers().get(CONTENT_ENCODING).is_some_and(|value| {
        value
            .split(',')
            .any(|encoding| encoding.trim().eq_ignore_ascii_case("gzip"))
    });
    if !is_gzip {
        return Ok(response);
    }
    let compressed = response.take_body().collect().await?.to_bytes();
    let decoder = flate2::read::GzDecoder::new(compressed.as_ref());
    let mut decoded = Vec::new();
    decoder
        .take(u64_or_max(limit).saturating_add(1))
        .read_to_end(&mut decoded)
        .map_err(|error| Box::new(error) as BoxError)?;
    if decoded.len() > limit {
        return Err(Box::new(BodyLimitError::TooLarge { limit }));
    }
    response.headers_mut().remove(CONTENT_ENCODING);
    response.headers_mut().remove(CONTENT_LENGTH);
    *response.body_mut() = SdkBody::from(Bytes::from(decoded));
    Ok(response)
}

fn u64_or_max(value: usize) -> u64 {
    u64::try_from(value).map_or(u64::MAX, preserve)
}
fn preserve<T>(value: T) -> T {
    value
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use aws_smithy_runtime_api::http::{Response, StatusCode};
    use aws_smithy_types::body::SdkBody;
    use bytes::Bytes;
    use http_body_util::{BodyExt, StreamBody};

    use super::{BodyLimitError, bounded_response};
    use crate::stats::SharedStatistics;

    type TestResult<T = ()> = Result<T, Box<dyn Error>>;

    fn ensure(condition: bool, message: &str) -> TestResult {
        if condition {
            Ok(())
        } else {
            Err(std::io::Error::other(message.to_owned()).into())
        }
    }

    fn response(body: SdkBody) -> TestResult<Response> {
        let status = StatusCode::try_from(200_u16).map_err(std::io::Error::other)?;
        Ok(Response::new(status, body))
    }

    #[tokio::test]
    async fn idle_socket_holds_connection_permit_until_closed() -> TestResult {
        use std::sync::Arc;
        use std::time::Duration;

        use tokio::net::TcpListener;
        use tokio::sync::Semaphore;
        use tokio::time::timeout;
        use tower_service::Service;

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let mut inner = super::HyperTcpConnector::new();
        inner.enforce_http(false);
        let telemetry = Arc::new(super::SocketTelemetry::default());
        let mut connector = super::LimitedTcpConnector {
            inner,
            permits: Arc::new(Semaphore::new(1)),
            telemetry,
        };
        let uri: http::Uri = format!("http://{address}/").parse()?;
        let first = connector.clone().call(uri.clone()).await?;
        ensure(
            timeout(Duration::from_millis(20), connector.call(uri.clone()))
                .await
                .is_err(),
            "second connection should wait for the idle socket permit",
        )?;
        drop(first);
        let second = timeout(Duration::from_secs(1), connector.call(uri)).await??;
        let (accepted_first, _) = timeout(Duration::from_secs(1), listener.accept()).await??;
        let (accepted_second, _) = timeout(Duration::from_secs(1), listener.accept()).await??;
        drop((second, accepted_first, accepted_second));
        Ok(())
    }

    #[tokio::test]
    async fn connect_timeout_includes_tls_handshake_on_loopback() -> TestResult {
        use std::sync::Arc;
        use std::time::Duration;

        use tokio::net::TcpListener;
        use tokio::sync::Semaphore;
        use tokio::time::{sleep, timeout};
        use tower_service::Service;

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let server = tokio::spawn(async move {
            let (socket, _) = listener.accept().await?;
            sleep(Duration::from_millis(200)).await;
            drop(socket);
            Ok::<(), std::io::Error>(())
        });
        let mut tcp = super::HyperTcpConnector::new();
        tcp.enforce_http(false);
        let telemetry = Arc::new(super::SocketTelemetry::default());
        let low_level = super::LimitedTcpConnector {
            inner: tcp,
            permits: Arc::new(Semaphore::new(1)),
            telemetry: Arc::clone(&telemetry),
        };
        let https = super::HttpsConnectorBuilder::new()
            .with_tls_config(super::tls_config(&super::HttpClientOptions {
                native_roots: false,
                ..Default::default()
            })?)
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(low_level);
        let mut connector = super::MetadataConnector {
            inner: https,
            connect_timeout: Duration::from_millis(20),
            telemetry,
        };
        let uri: http::Uri = format!("https://{address}/").parse()?;
        let result = timeout(Duration::from_secs(1), connector.call(uri)).await?;
        ensure(
            matches!(result, Err(error) if error.kind() == std::io::ErrorKind::TimedOut),
            "TLS handshake should fail at the configured connection timeout",
        )?;
        server.await??;
        Ok(())
    }

    #[tokio::test]
    async fn chunked_body_is_capped_while_sdk_consumes_it() -> TestResult {
        let chunks = [
            Ok::<_, std::convert::Infallible>(http_body::Frame::data(Bytes::from_static(b"ab"))),
            Ok::<_, std::convert::Infallible>(http_body::Frame::data(Bytes::from_static(b"cd"))),
        ];
        let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
        ensure(
            body.content_length().is_none(),
            "stream content length should be unknown",
        )?;
        let statistics = SharedStatistics::default();
        let mut response = bounded_response(response(body)?, 3, statistics.clone(), false)?;
        let result = response.body_mut().collect().await;
        ensure(
            matches!(
                result,
                Err(error) if error
                    .downcast_ref::<BodyLimitError>()
                    .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 3 }))
            ),
            "chunked response should exceed the body limit",
        )?;
        ensure(
            statistics.snapshot().request_errors == 1,
            "request errors should be one",
        )?;
        Ok(())
    }

    #[tokio::test]
    async fn body_at_limit_is_forwarded_without_a_second_buffer() -> TestResult {
        let chunks = [Ok::<_, std::convert::Infallible>(http_body::Frame::data(
            Bytes::from_static(b"abc"),
        ))];
        let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
        let statistics = SharedStatistics::default();
        let mut response = bounded_response(response(body)?, 3, statistics.clone(), false)?;
        let output = response
            .body_mut()
            .collect()
            .await
            .map_err(std::io::Error::other)?;
        ensure(
            output.to_bytes().as_ref() == b"abc",
            "body bytes should be forwarded",
        )?;
        Ok(())
    }

    #[test]
    fn known_oversized_body_is_rejected_without_reading() -> TestResult {
        let body = SdkBody::from(Bytes::from_static(b"abcd"));
        let statistics = SharedStatistics::default();
        ensure(
            matches!(
                bounded_response(response(body)?, 3, statistics.clone(), false),
                Err(BodyLimitError::TooLarge { limit: 3 })
            ),
            "known oversized body should be rejected",
        )?;
        Ok(())
    }
    #[tokio::test]
    async fn gzip_response_is_decoded_with_both_size_limits() -> TestResult {
        use std::io::Write;

        use flate2::{Compression, write::GzEncoder};
        use http::header::CONTENT_ENCODING;

        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&vec![b'a'; 1024])?;
        let compressed = Bytes::from(encoder.finish()?);
        let mut oversized = response(SdkBody::from(compressed.clone()))?;
        oversized.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
        let capped = bounded_response(oversized, 64, SharedStatistics::default(), false)?;
        ensure(
            matches!(
                super::decode_gzip_response(capped, 64).await,
                Err(error) if error
                    .downcast_ref::<BodyLimitError>()
                    .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 64 }))
            ),
            "gzip expansion should be capped",
        )?;

        let mut valid = response(SdkBody::from(compressed))?;
        valid.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
        let capped = bounded_response(valid, 2048, SharedStatistics::default(), false)?;
        let mut decoded = super::decode_gzip_response(capped, 2048)
            .await
            .map_err(std::io::Error::other)?;
        let body = decoded
            .take_body()
            .collect()
            .await
            .map_err(std::io::Error::other)?
            .to_bytes();
        ensure(body.as_ref() == vec![b'a'; 1024], "gzip body should decode")?;
        Ok(())
    }

    #[test]
    fn valid_extra_ca_is_accepted_by_https_client_builder() -> TestResult {
        let _client = super::shared_http_client(super::HttpClientOptions {
            native_roots: false,
            extra_ca_pem: Some(
                include_bytes!("../../harness/tests/integration/proxy/amazon-root-ca-1.crt")
                    .to_vec(),
            ),
            ..Default::default()
        })?;
        Ok(())
    }
}
