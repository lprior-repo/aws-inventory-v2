use super::*;

#[derive(Clone, Debug)]
pub(super) struct ConnInfo {
    pub(super) id: u64,
    pub(super) version: http::Version,
    pub(super) served: Arc<AtomicBool>,
    pub(super) recorded: Arc<AtomicBool>,
    pub(super) host: Box<str>,
    pub(super) handshake_ns: u64,
}

#[derive(Clone)]
pub(super) struct LimitedTcpConnector {
    pub(super) inner: HyperTcpConnector,
    pub(super) telemetry: Arc<SocketTelemetry>,
    pub(super) idle: Option<Weak<IdleRegistry>>,
    pub(super) pool: Option<Arc<PoolGeneration>>,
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
        let telemetry = Arc::clone(&self.telemetry);
        let idle = self.idle.clone();
        let pool = self.pool.clone();
        Box::pin(async move {
            let idle = if let Some(idle) = idle {
                Some(idle.upgrade().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::Interrupted, "HTTP client was dropped")
                })?)
            } else {
                None
            };
            let host = if idle.is_some() {
                Some(origin_key(&uri).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "URI has no origin")
                })?)
            } else {
                None
            };
            poll_fn(|context| inner.poll_ready(context))
                .await
                .map_err(io::Error::other)?;
            let stream = inner
                .call(uri)
                .await
                .map_err(io::Error::other)?
                .into_inner();
            telemetry.opened();
            let lifecycle = idle
                .as_ref()
                .map(|_| Arc::new(ConnectionState::in_pool(pool)));
            let marker = match (idle.as_ref(), host, lifecycle.as_ref()) {
                (Some(idle), Some(host), Some(lifecycle)) => {
                    idle.register_connection(host, lifecycle);
                    Some(ConnectionMarker {
                        lifecycle: Arc::downgrade(lifecycle),
                        idle: Arc::downgrade(idle),
                    })
                }
                _ => None,
            };
            let connection = PermittedIo {
                inner: TokioIo::new(CountingStream {
                    inner: stream,
                    telemetry: Arc::clone(&telemetry),
                    lifecycle: lifecycle.clone(),
                    marker,
                }),
                telemetry,
            };
            if let Some(lifecycle) = lifecycle {
                ensure_pool_current(lifecycle.pool.as_deref())?;
            }
            Ok(connection)
        })
    }
}

pub(super) struct CountingStream {
    pub(super) inner: TcpStream,
    pub(super) telemetry: Arc<SocketTelemetry>,
    pub(super) lifecycle: Option<Arc<ConnectionState>>,
    pub(super) marker: Option<ConnectionMarker>,
}

impl Connection for CountingStream {
    fn connected(&self) -> Connected {
        match &self.marker {
            Some(marker) => Connected::new().extra(marker.clone()),
            None => Connected::new(),
        }
    }
}
impl AsyncRead for CountingStream {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if let Some(lifecycle) = this.lifecycle.as_ref() {
            if let Err(error) = ensure_connection_open(lifecycle) {
                return Poll::Ready(Err(error));
            }
            if let Ok(mut waker) = lifecycle.read_waker.lock() {
                *waker = Some(context.waker().clone());
            }
            if let Err(error) = ensure_connection_open(lifecycle) {
                return Poll::Ready(Err(error));
            }
        }
        let before = buffer.filled().len();
        let result = Pin::new(&mut this.inner).poll_read(context, buffer);
        if result.is_ready()
            && let Some(lifecycle) = this.lifecycle.as_ref()
            && let Ok(mut waker) = lifecycle.read_waker.lock()
        {
            waker.take();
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
        // Request ownership, not transport writes, defines activity. TLS and
        // HTTP/2 control writes may occur on unused speculative/idle sockets.
        // begin_request protects existing sockets; registration protects new
        // sockets when their origin still has an outstanding request.
        let result = match this
            .lifecycle
            .as_ref()
            .map_or(Ok(()), |state| ensure_connection_open(state))
        {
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

pub(super) struct PermittedIo<T> {
    inner: T,
    pub(super) telemetry: Arc<SocketTelemetry>,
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
pub(super) const ORIGIN_FAILURE_COOLDOWN: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub(super) struct OriginCircuitOpen;

impl fmt::Display for OriginCircuitOpen {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("origin connect circuit open after unreachable connect")
    }
}

impl std::error::Error for OriginCircuitOpen {}

/// Walks the error chain. `io::Error::source` skips the wrapped payload, so an `io::Error`
/// is inspected through `get_ref` as well.
pub(super) fn io_chain_any(
    error: &(dyn std::error::Error + 'static),
    predicate: &dyn Fn(&io::Error) -> bool,
) -> bool {
    let mut current = Some(error);
    while let Some(node) = current {
        if let Some(io_error) = node.downcast_ref::<io::Error>() {
            if predicate(io_error) {
                return true;
            }
            current = io_error.get_ref().map(|inner| {
                let inner: &(dyn std::error::Error + 'static) = inner;
                inner
            });
        } else {
            current = node.source();
        }
    }
    false
}

pub(super) fn is_unreachable(error: &io::Error) -> bool {
    io_chain_any(error, &|io_error| {
        matches!(
            io_error.kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::ConnectionRefused
        )
    })
}

pub(crate) fn is_origin_circuit_open(error: &(dyn std::error::Error + 'static)) -> bool {
    io_chain_any(error, &|io_error| {
        io_error
            .get_ref()
            .is_some_and(|inner| inner.is::<OriginCircuitOpen>())
    })
}

pub(super) fn is_admission_timeout(error: &(dyn std::error::Error + 'static)) -> bool {
    io_chain_any(error, &|io_error| {
        io_error
            .get_ref()
            .is_some_and(|inner| inner.is::<AdmissionTimeout>())
    })
}

pub(super) fn is_network_timeout(error: &(dyn std::error::Error + 'static)) -> bool {
    !is_admission_timeout(error)
        && io_chain_any(error, &|io_error| {
            io_error.kind() == io::ErrorKind::TimedOut
        })
}

#[derive(Clone, Copy)]
struct OriginCircuit {
    open_until: Instant,
    probe_lease_until: Option<Instant>,
}

/// Per-origin connect failure circuit. After a connect times out or is refused, the origin
/// fails fast for `ORIGIN_FAILURE_COOLDOWN`; then a single probe connect is admitted at a
/// time, its lease lasting one connect timeout.
#[derive(Default)]
pub(super) struct OriginCircuits {
    origins: Mutex<HashMap<Box<str>, OriginCircuit>>,
}

impl OriginCircuits {
    pub(super) fn admit(
        &self,
        origin: &str,
        now: Instant,
        probe_lease: Duration,
    ) -> io::Result<()> {
        let mut origins = lock(&self.origins);
        let Some(circuit) = origins.get_mut(origin) else {
            return Ok(());
        };
        if now < circuit.open_until || circuit.probe_lease_until.is_some_and(|lease| now < lease) {
            return Err(io::Error::other(OriginCircuitOpen));
        }
        circuit.probe_lease_until = Some(now.checked_add(probe_lease).unwrap_or(now));
        Ok(())
    }

    pub(super) fn record_failure(&self, origin: &str, now: Instant) {
        lock(&self.origins).insert(
            origin.into(),
            OriginCircuit {
                open_until: now.checked_add(ORIGIN_FAILURE_COOLDOWN).unwrap_or(now),
                probe_lease_until: None,
            },
        );
    }

    pub(super) fn record_success(&self, origin: &str) {
        lock(&self.origins).remove(origin);
    }

    #[cfg(test)]
    pub(super) fn seed_failure(&self, origin: &str, now: Instant) {
        self.record_failure(origin, now);
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        lock(&self.origins).is_empty()
    }
}

#[derive(Clone)]
pub(super) struct MetadataConnector<C> {
    pub(super) inner: C,
    pub(super) permits: Option<Arc<Semaphore>>,
    pub(super) idle: Weak<IdleRegistry>,
    pub(super) pool: Option<Arc<PoolGeneration>>,
    pub(super) admission_timeout: Duration,
    pub(super) connect_timeout: Duration,
    pub(super) telemetry: Arc<SocketTelemetry>,
    pub(super) origins: Arc<OriginCircuits>,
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

    fn poll_ready(&mut self, _context: &mut TaskContext<'_>) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        let mut inner = self.inner.clone();
        let permits = self.permits.as_ref().map(Arc::clone);
        let idle = self.idle.clone();
        let pool = self.pool.clone();
        let admission_timeout = self.admission_timeout;
        let connect_timeout = self.connect_timeout;
        let telemetry = Arc::clone(&self.telemetry);
        let origins = Arc::clone(&self.origins);
        Box::pin(async move {
            let host = uri
                .host()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "URI host missing"))?
                .to_owned();
            let (permit, origin) = if let Some(permits) = permits {
                let idle = idle.upgrade().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::Interrupted, "HTTP client was dropped")
                })?;
                let origin = origin_key(&uri).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "URI has no origin")
                })?;
                let permit = acquire_permit_with_timeout(
                    permits,
                    idle,
                    Arc::clone(&telemetry),
                    &origin,
                    pool.as_deref(),
                    admission_timeout,
                )
                .await?;
                (Some(permit), Some(origin))
            } else {
                (None, None)
            };
            ensure_pool_current(pool.as_deref())?;
            if let Some(origin) = origin.as_deref() {
                origins.admit(origin, Instant::now(), connect_timeout)?;
            }
            let tls = uri.scheme_str() == Some("https");
            let started = Instant::now();
            let attempt = timeout(connect_timeout, async {
                poll_fn(|context| inner.poll_ready(context))
                    .await
                    .map_err(into_io_error)?;
                inner.call(uri).await.map_err(into_io_error)
            })
            .await;
            let connection = match attempt {
                Ok(Ok(connection)) => {
                    if let Some(origin) = origin.as_deref() {
                        origins.record_success(origin);
                    }
                    connection
                }
                Ok(Err(error)) if !is_unreachable(&error) => return Err(error),
                Ok(Err(error)) => {
                    if let Some(origin) = origin.as_deref() {
                        origins.record_failure(origin, Instant::now());
                    }
                    return Err(error);
                }
                Err(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "connection timed out",
                    ));
                }
            };
            let connected = connection.connected();
            let mut extras = Extensions::new();
            connected.get_extras(&mut extras);
            if let Some(marker) = extras.get::<ConnectionMarker>() {
                marker.report(connected.is_negotiated_h2());
            }
            let version = if connected.is_negotiated_h2() {
                http::Version::HTTP_2
            } else {
                http::Version::HTTP_11
            };
            let handshake_ns = if tls {
                crate::latency::duration_ns(started.elapsed())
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
                _permit: permit,
            })
        })
    }
}

pub(super) fn next_connection_id() -> io::Result<u64> {
    NEXT_CONNECTION_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .map_err(|_| io::Error::other("connection identifier space exhausted"))
}

pub(super) fn into_io_error<E: Into<BoxError>>(error: E) -> io::Error {
    io::Error::other(error.into())
}

pub(super) struct ConnectionWithInfo<T> {
    inner: T,
    pub(super) info: ConnInfo,
    _permit: Option<tokio::sync::OwnedSemaphorePermit>,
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
