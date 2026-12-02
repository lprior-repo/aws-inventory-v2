use std::fmt;
use std::future::{Future, poll_fn};
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::task::{Context as TaskContext, Poll, Waker};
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
use http::header::ACCEPT_ENCODING;
use http::{HeaderValue, Uri};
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
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tower_service::Service;

pub use crate::response_body::BodyLimitError;
use crate::response_body::prepare_response;
#[cfg(test)]
use crate::response_body::{bounded_response, decode_gzip_response};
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
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}
fn origin_key(uri: &Uri) -> Option<Box<str>> {
    let scheme = uri.scheme_str()?;
    let authority = uri.authority()?.as_str();
    Some(format!("{scheme}://{authority}").into_boxed_str())
}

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
    let idle = Arc::new(IdleRegistry::default());
    let tcp = LimitedTcpConnector {
        inner,
        permits: Arc::new(Semaphore::new(options.max_connections)),
        telemetry: Arc::clone(&telemetry),
        idle: Arc::clone(&idle),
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
        telemetry: Arc::clone(&telemetry),
    };
    let client = Client::builder(TokioExecutor::new())
        .pool_timer(TokioTimer::new())
        .pool_idle_timeout(options.pool_idle_timeout)
        .pool_max_idle_per_host(options.max_idle_per_host)
        .build(connector);
    Ok(SharedHttpClient::new(SdkHttpClient {
        client,
        telemetry,
        idle,
    }))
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
    telemetry: Arc<SocketTelemetry>,
    idle: Arc<IdleRegistry>,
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
            telemetry: Arc::clone(&self.telemetry),
            idle: Arc::clone(&self.idle),
        })
    }
}

#[derive(Clone)]
struct SdkConnector {
    client: HyperClient,
    telemetry: Arc<SocketTelemetry>,
    idle: Arc<IdleRegistry>,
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
        let telemetry = Arc::clone(&self.telemetry);
        let idle = Arc::clone(&self.idle);
        HttpConnectorFuture::new(async move {
            let uri = Uri::try_from(request.uri())
                .map_err(|error| ConnectorError::other(Box::new(error), None))?;
            let host = origin_key(&uri).ok_or_else(|| {
                ConnectorError::other(
                    Box::new(io::Error::other("request URI has no origin")),
                    None,
                )
            })?;
            let activity = idle.begin_request(host);
            if let Some(stats) = request.extension::<SharedStatistics>() {
                stats.track_socket_telemetry(Arc::clone(&telemetry));
            }
            let mut request = request
                .try_into_http1x()
                .map_err(|error| ConnectorError::other(Box::new(error), None))?;
            request
                .headers_mut()
                .entry(ACCEPT_ENCODING)
                .or_insert(HeaderValue::from_static("gzip"));
            let mut response = client.request(request).await.map_err(|error| {
                activity.finish();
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
                    telemetry.timeout();
                    ConnectorError::timeout(Box::new(error))
                } else {
                    ConnectorError::other(Box::new(error), None)
                }
            })?;
            response.extensions_mut().insert(Arc::clone(&activity));
            let connection_id = response.extensions().get::<ConnInfo>().map(|info| info.id);
            let version = response.version();
            let mut response = response.map(SdkBody::from_body_1_x);
            response.extensions_mut().insert(ResponseBodyEof::new());
            if let Some(connection_id) = connection_id {
                response.extensions_mut().insert(connection_id);
            }
            response.extensions_mut().insert(version);
            let mut response = HttpResponse::try_from(response)
                .map_err(|error| ConnectorError::other(Box::new(error), None))?;
            response.add_extension(Arc::clone(&activity));
            Ok(response)
        })
    }
}

struct ConnectionState {
    idle: AtomicBool,
    closing: AtomicBool,
    read_waker: Mutex<Option<Waker>>,
}

impl ConnectionState {
    fn new() -> Self {
        Self {
            idle: AtomicBool::new(false),
            closing: AtomicBool::new(false),
            read_waker: Mutex::new(None),
        }
    }

    fn mark_active(&self) {
        self.idle.store(false, Ordering::Release);
    }

    fn request_close(&self) {
        self.closing.store(true, Ordering::Release);
        let waker = match self.read_waker.lock() {
            Ok(mut waker) => waker.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

struct IdleConnection {
    host: Box<str>,
    state: Weak<ConnectionState>,
}

#[derive(Default)]
struct IdleRegistryState {
    connections: Vec<IdleConnection>,
    active_requests: std::collections::HashMap<Box<str>, usize>,
}

#[derive(Default)]
struct IdleRegistry {
    state: Mutex<IdleRegistryState>,
    idle_notify: tokio::sync::Notify,
}

impl IdleRegistry {
    fn begin_request(self: &Arc<Self>, host: Box<str>) -> Arc<RequestActivity> {
        let mut state = lock(&self.state);
        let active = state.active_requests.entry(host.clone()).or_default();
        *active = active.saturating_add(1);
        for connection in &state.connections {
            if connection.host == host {
                if let Some(connection) = connection.state.upgrade() {
                    connection.idle.store(false, Ordering::Release);
                }
            }
        }
        Arc::new(RequestActivity {
            registry: Arc::clone(self),
            host,
            finished: AtomicBool::new(false),
        })
    }

    fn register_connection(&self, host: Box<str>, connection: &Arc<ConnectionState>) {
        let mut state = lock(&self.state);
        state
            .connections
            .retain(|entry| entry.state.strong_count() > 0);
        state.connections.push(IdleConnection {
            host,
            state: Arc::downgrade(connection),
        });
    }

    fn finish_request(&self, host: &str) {
        let mut state = lock(&self.state);
        let last_request = match state.active_requests.get(host).copied() {
            Some(active) if active > 1 => {
                if let Some(active) = state.active_requests.get_mut(host) {
                    *active = active.saturating_sub(1);
                }
                false
            }
            Some(_) => {
                state.active_requests.remove(host);
                true
            }
            None => false,
        };
        if last_request {
            for connection in &state.connections {
                if connection.host.as_ref() == host {
                    if let Some(connection) = connection.state.upgrade() {
                        if !connection.closing.load(Ordering::Acquire) {
                            connection.idle.store(true, Ordering::Release);
                        }
                    }
                }
            }
        }
        drop(state);
        if last_request {
            self.idle_notify.notify_one();
        }
    }

    fn evict_one(&self) -> bool {
        let mut evicted = false;
        let mut registry = lock(&self.state);
        registry.connections.retain(|entry| {
            let Some(connection) = entry.state.upgrade() else {
                return false;
            };
            if !evicted && connection.idle.swap(false, Ordering::AcqRel) {
                connection.request_close();
                evicted = true;
                false
            } else {
                !connection.closing.load(Ordering::Acquire)
            }
        });
        evicted
    }
    async fn wait_for_idle(&self) {
        self.idle_notify.notified().await;
    }
}

pub(crate) struct RequestActivity {
    registry: Arc<IdleRegistry>,
    host: Box<str>,
    finished: AtomicBool,
}

impl RequestActivity {
    pub(crate) fn finish(&self) {
        if !self.finished.swap(true, Ordering::AcqRel) {
            self.registry.finish_request(&self.host);
        }
    }
}

impl Drop for RequestActivity {
    fn drop(&mut self) {
        self.finish();
    }
}
struct AdmissionWaitGuard {
    telemetry: Arc<SocketTelemetry>,
    started: Instant,
}

impl AdmissionWaitGuard {
    fn new(telemetry: Arc<SocketTelemetry>) -> Self {
        Self {
            telemetry,
            started: Instant::now(),
        }
    }
}

impl Drop for AdmissionWaitGuard {
    fn drop(&mut self) {
        let wait_ns = u64::try_from(self.started.elapsed().as_nanos()).map_or(u64::MAX, preserve);
        self.telemetry.record_admission_wait(wait_ns);
    }
}

async fn acquire_permit(
    permits: Arc<Semaphore>,
    idle: Arc<IdleRegistry>,
    telemetry: Arc<SocketTelemetry>,
) -> io::Result<tokio::sync::OwnedSemaphorePermit> {
    if let Ok(permit) = Arc::clone(&permits).try_acquire_owned() {
        return Ok(permit);
    }
    let _wait = AdmissionWaitGuard::new(Arc::clone(&telemetry));
    loop {
        if idle.evict_one() {
            telemetry.evicted_idle_connection();
        }
        tokio::select! {
            permit = Arc::clone(&permits).acquire_owned() => {
                return permit.map_err(io::Error::other);
            }
            _ = idle.wait_for_idle() => {}
        }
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
}

#[derive(Clone)]
struct LimitedTcpConnector {
    inner: HyperTcpConnector,
    permits: Arc<Semaphore>,
    telemetry: Arc<SocketTelemetry>,
    idle: Arc<IdleRegistry>,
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
        let idle = Arc::clone(&self.idle);
        Box::pin(async move {
            let host = origin_key(&uri)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "URI has no origin"))?;
            let permit = acquire_permit(
                Arc::clone(&permits),
                Arc::clone(&idle),
                Arc::clone(&telemetry),
            )
            .await?;
            poll_fn(|context| inner.poll_ready(context))
                .await
                .map_err(io::Error::other)?;
            let stream = inner
                .call(uri)
                .await
                .map_err(io::Error::other)?
                .into_inner();
            telemetry.opened();
            let lifecycle = Arc::new(ConnectionState::new());
            idle.register_connection(host, &lifecycle);
            Ok(PermittedIo {
                inner: TokioIo::new(CountingStream {
                    inner: stream,
                    telemetry: Arc::clone(&telemetry),
                    lifecycle: Arc::clone(&lifecycle),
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
    lifecycle: Arc<ConnectionState>,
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
        if let Err(error) = ensure_connection_open(&this.lifecycle) {
            return Poll::Ready(Err(error));
        }
        if let Ok(mut waker) = this.lifecycle.read_waker.lock() {
            *waker = Some(context.waker().clone());
        }
        if let Err(error) = ensure_connection_open(&this.lifecycle) {
            return Poll::Ready(Err(error));
        }
        let before = buffer.filled().len();
        let result = Pin::new(&mut this.inner).poll_read(context, buffer);
        if result.is_ready() {
            if let Ok(mut waker) = this.lifecycle.read_waker.lock() {
                waker.take();
            }
        }
        let received = buffer.filled().len().saturating_sub(before);
        this.telemetry.bytes_read(u64_or_max(received));
        result
    }
}

fn ensure_connection_open(state: &ConnectionState) -> io::Result<()> {
    if state.closing.load(Ordering::Acquire) {
        Err(io::Error::new(
            io::ErrorKind::ConnectionAborted,
            "idle pooled connection evicted",
        ))
    } else {
        Ok(())
    }
}

impl AsyncWrite for CountingStream {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        this.lifecycle.mark_active();
        let result = match ensure_connection_open(&this.lifecycle) {
            Ok(()) => Pin::new(&mut this.inner).poll_write(context, buffer),
            Err(error) => Poll::Ready(Err(error)),
        };
        match result {
            Poll::Ready(Ok(written)) => {
                this.telemetry.bytes_written(u64_or_max(written));
                Poll::Ready(Ok(written))
            }
            result => result,
        }
    }
    fn poll_flush(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(context)
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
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
            if tls {
                telemetry.record_handshake(Duration::from_nanos(handshake_ns));
            }
            let info = ConnInfo {
                id: next_connection_id()?,
                version,
                served: Arc::new(AtomicBool::new(false)),
                recorded: Arc::new(AtomicBool::new(false)),
                host: host.into_boxed_str(),
                handshake_ns,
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
    fn call(&self, mut request: HttpRequest) -> HttpConnectorFuture {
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
        request.add_extension(stats.clone());
        let inner = self.inner.call(request);
        HttpConnectorFuture::new(async move {
            let response = match inner.await {
                Ok(response) => response,
                Err(error) => {
                    stats.request_error();
                    return Err(error);
                }
            };
            let activity = response.extension::<Arc<RequestActivity>>().cloned();
            if let Some(info) = response.extension::<ConnInfo>() {
                if !info.recorded.swap(true, Ordering::Relaxed) {
                    stats.record_connection(&info.host, info.handshake_ns);
                }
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
            match prepare_response(
                response,
                max_body_bytes,
                stats.clone(),
                http_error,
                activity,
            )
            .await
            {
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

pub(crate) fn u64_or_max(value: usize) -> u64 {
    u64::try_from(value).map_or(u64::MAX, preserve)
}
fn preserve<T>(value: T) -> T {
    value
}

#[cfg(test)]
#[path = "transport_tests.rs"]
mod tests;
