use super::*;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub(super) struct ConnInfo {
    pub(super) id: u64,
    pub(super) metric_scope: Option<Arc<crate::stats::TransportMetricScope>>,
    pub(super) version: http::Version,
    pub(super) served: Arc<AtomicBool>,
    pub(super) recorded: Arc<AtomicBool>,
    pub(super) host: Box<str>,
    pub(super) handshake_ns: u64,
    pub(super) phases: Option<deadline::PhaseSample>,
}

#[derive(Clone)]
pub(super) struct LimitedTcpConnector {
    pub(super) inner: HyperTcpConnector,
    pub(super) dials: Option<Arc<dial::DialGate>>,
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

// Hyper already tries all addresses it receives. A resolver can return
// only an unroutable address family during a burst. For a named endpoint,
// allow one fresh lookup and TCP attempt before any TLS or HTTP bytes are
// sent. Both attempts share the same outer deadline, permit and cancellation.
async fn connect_tcp<C>(inner: &mut C, uri: Uri) -> io::Result<C::Response>
where
    C: Service<Uri>,
    C::Error: std::error::Error + Send + Sync + 'static,
{
    poll_fn(|cx| inner.poll_ready(cx))
        .await
        .map_err(io::Error::other)?;
    let failure = match inner.call(uri.clone()).await {
        Ok(stream) => return Ok(stream),
        Err(error) => error,
    };
    if !io_chain_any(&failure, &|e| e.kind() == io::ErrorKind::NetworkUnreachable)
        || !uri.host().is_some_and(|host| {
            host.trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_err()
        })
    {
        return Err(io::Error::other(failure));
    }
    if let Some(host) = uri.host() {
        deadline::before_retry(host).await;
    }
    poll_fn(|cx| inner.poll_ready(cx))
        .await
        .map_err(io::Error::other)?;
    match inner.call(uri).await {
        // We already obtained an address. A contradictory lookup during
        // recovery cannot authorize skipping this endpoint for the sweep.
        Err(error) if crate::error::is_name_resolution_error(&error) => {
            Err(io::Error::other(failure))
        }
        result => result.map_err(io::Error::other),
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
        let dials = self.dials.as_ref().map(Arc::clone);
        let telemetry = Arc::clone(&self.telemetry);
        let idle = self.idle.clone();
        let pool = self.pool.clone();
        Box::pin(async move {
            let idle = idle
                .map(|idle| {
                    idle.upgrade().ok_or_else(|| {
                        io::Error::new(io::ErrorKind::Interrupted, "HTTP client was dropped")
                    })
                })
                .transpose()?;
            let host = if idle.is_some() {
                Some(origin_key(&uri).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "URI has no origin")
                })?)
            } else {
                None
            };
            let stream = Socket::adopt(connect_tcp(&mut inner, uri).await?.into_inner()).await?;
            deadline::enter(deadline::Phase::Tls);
            telemetry.opened();
            let lifecycle = idle
                .as_ref()
                .zip(host.as_ref())
                .map(|_| Arc::new(ConnectionState::in_pool(pool)));
            let marker = match (idle.as_ref(), host, lifecycle.as_ref()) {
                (Some(idle), Some(host), Some(lifecycle)) => {
                    Some(idle.register_connection(host, lifecycle))
                }
                _ => None,
            };
            let connection = PermittedIo {
                inner: TokioIo::new(CountingStream {
                    inner: stream,
                    telemetry: Arc::clone(&telemetry),
                    lifecycle: lifecycle.clone(),
                    marker,
                    dials: dials.clone(),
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
    pub(super) inner: Socket,
    pub(super) telemetry: Arc<SocketTelemetry>,
    pub(super) lifecycle: Option<Arc<ConnectionState>>,
    pub(super) marker: Option<ConnectionMarker>,
    pub(super) dials: Option<Arc<dial::DialGate>>,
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
            // RawWaker clone/drop can call back into a connection synchronously.
            let pending = context.waker().clone();
            let previous = lock(&lifecycle.read_waker).replace(pending);
            drop(previous);
            if let Err(error) = ensure_connection_open(lifecycle) {
                return Poll::Ready(Err(error));
            }
        }
        let before = buffer.filled().len();
        let result = Pin::new(&mut this.inner).poll_read(context, buffer);
        if result.is_ready()
            && let Some(lifecycle) = this.lifecycle.as_ref()
        {
            let previous = lock(&lifecycle.read_waker).take();
            drop(previous);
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

impl CountingStream {
    fn write_with(
        &mut self,
        write: impl FnOnce(Pin<&mut Socket>) -> Poll<io::Result<usize>>,
    ) -> Poll<io::Result<usize>> {
        if let Some(state) = self.lifecycle.as_ref()
            && let Err(error) = ensure_connection_open(state)
        {
            return Poll::Ready(Err(error));
        }
        let result = write(Pin::new(&mut self.inner));
        if let Poll::Ready(Ok(written)) = &result {
            self.telemetry.bytes_written(u64_or_max(*written));
            if let Some(dials) = &self.dials {
                dials.record_bytes(*written);
            }
        }
        result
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
        this.write_with(|inner| inner.poll_write(context, buffer))
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        context: &mut TaskContext<'_>,
        buffers: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        self.get_mut()
            .write_with(|inner| inner.poll_write_vectored(context, buffers))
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

// Carry the original deadline through Hyper, including on the first failure.
// Reading the registry again after dispatch could pick up a newer probe.
#[derive(Debug, thiserror::Error)]
#[error("{source}")]
struct OriginTimeout {
    until: Instant,
    source: io::Error,
}

/// Walks the error chain. `io::Error::source` skips the wrapped payload, so an `io::Error`
/// is inspected through `get_ref` as well.
fn io_chain_find<T>(
    error: &(dyn std::error::Error + 'static),
    find: impl Fn(&io::Error) -> Option<T>,
) -> Option<T> {
    let mut current = Some(error);
    while let Some(node) = current {
        if let Some(io_error) = node.downcast_ref::<io::Error>() {
            if let Some(value) = find(io_error) {
                return Some(value);
            }
            current = io_error.get_ref().map(|inner| {
                let inner: &(dyn std::error::Error + 'static) = inner;
                inner
            });
        } else {
            current = node.source();
        }
    }
    None
}

pub(super) fn io_chain_any(
    error: &(dyn std::error::Error + 'static),
    predicate: &dyn Fn(&io::Error) -> bool,
) -> bool {
    io_chain_find(error, |cause| predicate(cause).then_some(())).is_some()
}

pub(crate) fn origin_retry_delay(error: &(dyn std::error::Error + 'static)) -> Option<Duration> {
    io_chain_find(error, |cause| {
        let timeout = cause.get_ref()?.downcast_ref::<OriginTimeout>()?;
        Some(timeout.until.saturating_duration_since(Instant::now()))
    })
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

const MAX_FAILED_ORIGINS: usize = 4096;

#[derive(Clone, Copy)]
struct Failure {
    until: Instant,
    timed_out: bool,
}

impl Failure {
    fn wrap(self, source: io::Error) -> io::Error {
        if self.timed_out {
            io::Error::new(
                io::ErrorKind::TimedOut,
                OriginTimeout {
                    until: self.until,
                    source,
                },
            )
        } else {
            source
        }
    }
}

#[derive(Default)]
struct Failures {
    by_origin: HashMap<Arc<str>, Failure>,
    by_expiry: std::collections::BTreeSet<(Instant, Arc<str>)>,
}

impl Failures {
    fn remove(&mut self, origin: &str) {
        if let Some((name, failure)) = self.by_origin.remove_entry(origin) {
            self.by_expiry.remove(&(failure.until, name));
        }
    }

    fn insert(&mut self, origin: Arc<str>, failure: Failure) {
        self.by_expiry.insert((failure.until, Arc::clone(&origin)));
        self.by_origin.insert(origin, failure);
    }
}

/// A failed origin stays closed to new attempts until its cooldown expires.
/// A single probe then advances the deadline for the duration of its lease.
/// Uncapped transport bypasses the registry entirely.
#[derive(Default)]
pub(super) struct OriginCircuits {
    origins: Mutex<Failures>,
}

impl OriginCircuits {
    pub(super) fn admit(
        &self,
        origin: &str,
        now: Instant,
        probe_lease: Duration,
    ) -> io::Result<()> {
        let mut failures = lock(&self.origins);
        let Some((name, &failure)) = failures.by_origin.get_key_value(origin) else {
            return Ok(());
        };
        if now < failure.until {
            return Err(failure.wrap(io::Error::other(OriginCircuitOpen)));
        }
        let name = Arc::clone(name);
        failures.remove(origin);
        failures.insert(
            name,
            Failure {
                until: now.checked_add(probe_lease).unwrap_or(now),
                ..failure
            },
        );
        Ok(())
    }

    fn record_failure(&self, origin: &str, now: Instant, error: io::Error) -> io::Error {
        let failure = Failure {
            until: now.checked_add(ORIGIN_FAILURE_COOLDOWN).unwrap_or(now),
            timed_out: is_network_timeout(&error),
        };
        let mut failures = lock(&self.origins);
        failures.remove(origin);
        // Retain expired entries for another cooldown so returning origins
        // normally get a single probe. Never evict a live cooldown or probe.
        for _ in 0..8 {
            let Some((until, _)) = failures.by_expiry.first() else {
                break;
            };
            if *until > now
                || (failures.by_origin.len() < MAX_FAILED_ORIGINS
                    && now.duration_since(*until) < ORIGIN_FAILURE_COOLDOWN)
            {
                break;
            }
            if let Some((_, name)) = failures.by_expiry.pop_first() {
                failures.by_origin.remove(&name);
            }
        }
        // At saturation additional distinct failures remain uncached.
        if failures.by_origin.len() < MAX_FAILED_ORIGINS {
            failures.insert(origin.into(), failure);
            return failure.wrap(error);
        }
        error
    }

    pub(super) fn record_success(&self, origin: &str) {
        lock(&self.origins).remove(origin);
    }

    #[cfg(test)]
    pub(super) fn seed_failure(&self, origin: &str, now: Instant) {
        self.record_failure(origin, now, io::ErrorKind::ConnectionRefused.into());
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        lock(&self.origins).by_origin.is_empty()
    }
}

#[cfg(test)]
#[test]
fn failed_origin_churn_is_bounded_and_preserves_live_probes() -> io::Result<()> {
    let registry = OriginCircuits::default();
    let now = Instant::now();
    for index in 0..10_000 {
        registry.seed_failure(&index.to_string(), now);
    }
    let check = |expected| -> io::Result<()> {
        let failures = lock(&registry.origins);
        crate::check_eq(failures.by_origin.len(), expected)?;
        crate::check_eq(failures.by_expiry.len(), expected)?;
        Ok(())
    };
    check(MAX_FAILED_ORIGINS)?;
    crate::check_eq(
        registry.admit("0", now, Duration::from_secs(1)).is_err(),
        true,
    )?;
    let later = now + ORIGIN_FAILURE_COOLDOWN;
    registry.admit("0", later, Duration::from_secs(3))?;
    registry.seed_failure("new", later);
    check(MAX_FAILED_ORIGINS)?;
    crate::check_eq(
        registry.admit("0", later, Duration::from_secs(3)).is_err(),
        true,
    )?;
    registry.seed_failure("other", later + ORIGIN_FAILURE_COOLDOWN);
    check(MAX_FAILED_ORIGINS - 7)?;
    registry.record_success("other");
    check(MAX_FAILED_ORIGINS - 8)?;
    Ok(())
}

#[derive(Clone)]
pub(super) struct MetadataConnector<C> {
    pub(super) inner: C,
    pub(super) permits: Option<Arc<Semaphore>>,
    /// Present on the uncapped transport, which has no connection permits.
    pub(super) dials: Option<Arc<dial::DialGate>>,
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
        let dials = self.dials.as_ref().map(Arc::clone);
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
                    pool.as_ref()
                        .map_or(origin.as_ref(), |pool| pool.origin.as_ref()),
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
            let gated = dials
                .as_deref()
                .and_then(|dials| Some((dials, origin_key(&uri)?)));
            let mut started = Instant::now();
            let setup = async {
                poll_fn(|context| inner.poll_ready(context))
                    .await
                    .map_err(into_io_error)?;
                inner.call(uri).await.map_err(into_io_error)
            };
            let timed_out = |phase| io::Error::new(io::ErrorKind::TimedOut, phase);
            let attempt = if let Some((dials, name)) = gated.as_ref() {
                // Queue inside the request's demand scope, so a request that
                // the pool serves first withdraws its dial. Queue outside the
                // connect budget, which measures network work only.
                demand::connect(async {
                    let slot = dials.enter(name).await;
                    started = Instant::now();
                    match deadline::connect_timed_report(connect_timeout, setup).await {
                        Ok((result, handshake)) => {
                            if let Some(handshake) = handshake {
                                dials.sample_tcp(
                                    &host,
                                    handshake.tcp,
                                    handshake.tls,
                                    handshake.tcp >= dial::SLOW_CONNECT,
                                );
                            }
                            match result {
                                Ok(connection) => Ok((connection, Some(slot), handshake)),
                                Err(error) => {
                                    trace_dial(
                                        slot.wait_duration(),
                                        handshake.map_or(
                                            deadline::Timing {
                                                dns: Duration::ZERO,
                                                tcp: Duration::ZERO,
                                                tls: Duration::ZERO,
                                                cached_dns: false,
                                            },
                                            |handshake| deadline::Timing {
                                                dns: handshake.dns,
                                                tcp: handshake.tcp,
                                                tls: handshake.tls,
                                                cached_dns: handshake.cached_dns,
                                            },
                                        ),
                                        false,
                                        false,
                                    );
                                    slot.failed();
                                    Err(error)
                                }
                            }
                        }
                        Err(failure) => {
                            trace_dial(slot.wait_duration(), failure.timing, false, false);
                            dials.failed(&host, failure);
                            slot.failed();
                            Err(timed_out(failure.phase))
                        }
                    }
                })
                .await
            } else {
                match deadline::connect_timed_report(connect_timeout, demand::connect(setup)).await
                {
                    Ok((result, handshake)) => {
                        result.map(|connection| (connection, None, handshake))
                    }
                    Err(failure) => Err(timed_out(failure.phase)),
                }
            };
            let (connection, slot, handshake) = match attempt {
                Ok(connection) => {
                    if let Some(origin) = origin.as_deref() {
                        origins.record_success(origin);
                    }
                    connection
                }
                Err(error) => {
                    if let Some(origin) = origin.as_deref()
                        && is_unreachable(&error)
                    {
                        return Err(origins.record_failure(origin, Instant::now(), error));
                    }
                    return Err(error);
                }
            };
            let connected = connection.connected();
            if let Some(slot) = slot {
                let timing = handshake.map_or(
                    deadline::Timing {
                        dns: Duration::ZERO,
                        tcp: Duration::ZERO,
                        tls: Duration::ZERO,
                        cached_dns: false,
                    },
                    |handshake| deadline::Timing {
                        dns: handshake.dns,
                        tcp: handshake.tcp,
                        tls: handshake.tls,
                        cached_dns: handshake.cached_dns,
                    },
                );
                trace_dial(
                    slot.wait_duration(),
                    timing,
                    connected.is_negotiated_h2(),
                    true,
                );
                slot.connected(connected.is_negotiated_h2(), timing.tcp);
            }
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
            let phases = tls.then(|| deadline::phase_sample(handshake)).flatten();
            let handshake_ns = phases.map_or_else(
                || {
                    if tls {
                        crate::latency::duration_ns(started.elapsed())
                    } else {
                        0
                    }
                },
                |sample| sample.tls_ns,
            );
            if tls {
                telemetry.record_handshake(Duration::from_nanos(handshake_ns));
            }
            let info = ConnInfo {
                id: next_connection_id()?,
                metric_scope: None,
                version,
                served: Arc::new(AtomicBool::new(false)),
                recorded: Arc::new(AtomicBool::new(false)),
                host: host.into_boxed_str(),
                handshake_ns,
                phases,
            };
            Ok(ConnectionWithInfo {
                inner: connection,
                info,
                _permit: permit,
            })
        })
    }
}

fn duration_us(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

fn trace_dial(wait: Duration, timing: deadline::Timing, http2: bool, ok: bool) {
    tracing::trace!(target: "inventory_timing", kind = "connect",
        wait_us = duration_us(wait), dns_us = duration_us(timing.dns),
        tcp_us = duration_us(timing.tcp), tls_us = duration_us(timing.tls),
        http2, cached_dns = timing.cached_dns, ok);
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

#[cfg(test)]
mod route_tests;
mod stream;
pub(super) use stream::Socket;
