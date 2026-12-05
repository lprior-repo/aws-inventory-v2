use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use bytes::Bytes;
use futures_util::{StreamExt, TryStreamExt, stream};
use http::{Request, Response, header};
use http_body_util::Full;
use hyper::{body::Incoming, server::conn, service::service_fn};
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio_rustls::{TlsAcceptor, rustls};
use tokio_util::sync::CancellationToken;

use super::{Case, Pool, Protocol, SuiteResult};

pub(super) fn payload(length: usize, seed: u64) -> Bytes {
    let mut state = seed;
    (0..length)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let [.., byte] = state.to_le_bytes();
            byte
        })
        .collect::<Vec<_>>()
        .into()
}

#[derive(Default)]
struct Statistics {
    connections: AtomicU64,
    requests: AtomicU64,
    errors: AtomicU64,
    tls_full: AtomicU64,
    tls_resumed: AtomicU64,
    connection_errors: AtomicU64,
}

#[derive(Debug)]
pub(super) struct Snapshot {
    pub connections: u64,
    pub requests: u64,
    pub errors: u64,
    tls_full: u64,
    tls_resumed: u64,
    connection_errors: u64,
}

impl Snapshot {
    pub(super) fn record_delta(
        &self,
        before: &Self,
        output: &mut BTreeMap<String, u64>,
    ) -> SuiteResult {
        for (name, current, previous) in [
            ("tcp_connections", self.connections, before.connections),
            ("peer_requests", self.requests, before.requests),
            ("http_error_responses", self.errors, before.errors),
            ("tls_full_handshakes", self.tls_full, before.tls_full),
            (
                "tls_resumed_handshakes",
                self.tls_resumed,
                before.tls_resumed,
            ),
            (
                "peer_connection_errors",
                self.connection_errors,
                before.connection_errors,
            ),
        ] {
            let delta = current
                .checked_sub(previous)
                .ok_or("network counter moved backwards")?;
            output.insert(name.into(), delta);
        }
        Ok(())
    }
}

pub(super) struct Peer {
    addresses: Vec<SocketAddr>,
    ca_pem: Option<Vec<u8>>,
    statistics: Arc<Statistics>,
    cancel: CancellationToken,
    tasks: JoinSet<SuiteResult>,
}

impl Peer {
    pub(super) async fn start(case: &Case, payload: Bytes) -> SuiteResult<Self> {
        let (acceptor, ca_pem) = if case.protocol.tls() {
            let protocol = case.protocol;
            let resumption = case.pool == Pool::Reconnect;
            let (acceptor, pem) =
                tokio::task::spawn_blocking(move || certificate(protocol, resumption)).await??;
            (Some(acceptor), Some(pem))
        } else {
            (None, None)
        };
        let mut peer = Self {
            addresses: Vec::new(),
            ca_pem,
            statistics: Arc::default(),
            cancel: CancellationToken::new(),
            tasks: JoinSet::new(),
        };
        peer.addresses.try_reserve_exact(case.origins)?;
        let mut listeners = Vec::new();
        listeners.try_reserve_exact(case.origins)?;
        for _ in 0..case.origins {
            let listener = TcpListener::bind("127.0.0.1:0").await?;
            peer.addresses.push(listener.local_addr()?);
            listeners.push(listener);
        }
        // Complete fallible setup before spawning any task. A failed bind or
        // allocation therefore cannot leave partially started listeners.
        for listener in listeners {
            let context = ServerContext {
                case: case.clone(),
                payload: payload.clone(),
                statistics: Arc::clone(&peer.statistics),
                cancel: peer.cancel.clone(),
                acceptor: acceptor.clone(),
            };
            peer.tasks.spawn(serve(listener, context));
        }
        Ok(peer)
    }

    pub(super) fn addresses(&self) -> &[SocketAddr] {
        &self.addresses
    }

    pub(super) fn ca_pem(&self) -> Option<&[u8]> {
        self.ca_pem.as_deref()
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        Snapshot {
            connections: self.statistics.connections.load(Ordering::Relaxed),
            requests: self.statistics.requests.load(Ordering::Relaxed),
            errors: self.statistics.errors.load(Ordering::Relaxed),
            tls_full: self.statistics.tls_full.load(Ordering::Relaxed),
            tls_resumed: self.statistics.tls_resumed.load(Ordering::Relaxed),
            connection_errors: self.statistics.connection_errors.load(Ordering::Relaxed),
        }
    }

    pub(super) async fn stop(&mut self) -> SuiteResult {
        self.cancel.cancel();
        match tokio::time::timeout(Duration::from_secs(5), self.drain()).await {
            Ok(result) => result,
            Err(error) => {
                self.tasks.abort_all();
                let cleanup = self.drain().await;
                Err(format!("network peer shutdown deadline: {error}; drain: {cleanup:?}").into())
            }
        }
    }

    async fn drain(&mut self) -> SuiteResult {
        let mut errors = Vec::new();
        for _ in 0..super::MAX_ORIGINS {
            match self.tasks.join_next().await {
                Some(Ok(Ok(()))) => {}
                Some(Ok(Err(error))) => errors.push(error.to_string()),
                Some(Err(error)) => errors.push(error.to_string()),
                None => break,
            }
        }
        if !self.tasks.is_empty() {
            return Err("network peer exceeded its task budget".into());
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join("; ").into())
        }
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        self.cancel.cancel();
        self.tasks.abort_all();
    }
}

fn certificate(protocol: Protocol, resumption: bool) -> SuiteResult<(TlsAcceptor, Vec<u8>)> {
    let certificate = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()])?;
    let key = rustls_pki_types::PrivatePkcs8KeyDer::from(certificate.signing_key.serialize_der());
    let mut config = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])?
    .with_no_client_auth()
    .with_single_cert(vec![certificate.cert.der().clone()], key.into())?;
    config.alpn_protocols = vec![match protocol {
        Protocol::Https2 => b"h2".to_vec(),
        Protocol::Http1 | Protocol::Https1 => b"http/1.1".to_vec(),
    }];
    if !resumption {
        config.send_tls13_tickets = 0;
        config.session_storage = Arc::new(rustls::server::NoServerSessionStorage {});
    }
    Ok((
        TlsAcceptor::from(Arc::new(config)),
        certificate.cert.pem().into_bytes(),
    ))
}

#[derive(Clone)]
struct ServerContext {
    case: Case,
    payload: Bytes,
    statistics: Arc<Statistics>,
    cancel: CancellationToken,
    acceptor: Option<TlsAcceptor>,
}

async fn serve(listener: TcpListener, context: ServerContext) -> SuiteResult {
    // Every logical request can establish a connection; allow one extra wave
    // for Hyper's speculative connections. Active sockets remain bounded.
    let budget = context
        .case
        .requests
        .checked_add(context.case.preflight_requests())
        .and_then(|count| count.checked_add(super::MAX_CONCURRENCY))
        .ok_or("network connection budget overflow")?;
    let incoming = stream::try_unfold(
        (listener, context.cancel.clone()),
        |(listener, cancel)| async move {
            tokio::select! {
                biased;
                () = cancel.cancelled() => Ok(None),
                accepted = listener.accept() => {
                    let (socket, _) = accepted?;
                    Ok::<_, std::io::Error>(Some((socket, (listener, cancel))))
                }
            }
        },
    );
    incoming
        .take(budget)
        .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { Box::new(error) })
        .map_ok(|socket| connection(socket, context.clone()))
        .try_buffer_unordered(256)
        .try_fold((), |(), ()| async { Ok(()) })
        .await
}

async fn connection(socket: TcpStream, context: ServerContext) -> SuiteResult {
    socket.set_nodelay(true)?;
    increment(&context.statistics.connections)?;
    let result = tokio::select! {
        biased;
        () = context.cancel.cancelled() => return Ok(()),
        result = serve_transport(socket, &context) => result,
    };
    if result.is_err() {
        // Hyper may discard a speculative HTTP/2 connection. Count all peer
        // errors; exact response, protocol and request checks still must pass.
        increment(&context.statistics.connection_errors)?;
    }
    Ok(())
}

async fn serve_transport(socket: TcpStream, context: &ServerContext) -> SuiteResult {
    if let Some(acceptor) = &context.acceptor {
        let stream =
            tokio::time::timeout(Duration::from_secs(10), acceptor.accept(socket)).await??;
        match stream.get_ref().1.handshake_kind() {
            Some(rustls::HandshakeKind::Resumed) => increment(&context.statistics.tls_resumed)?,
            Some(
                rustls::HandshakeKind::Full | rustls::HandshakeKind::FullWithHelloRetryRequest,
            ) => increment(&context.statistics.tls_full)?,
            None => return Err("TLS handshake completed without an observed handshake kind".into()),
        }
        serve_http(stream, context.clone()).await
    } else {
        serve_http(socket, context.clone()).await
    }
}

async fn serve_http<S>(socket: S, context: ServerContext) -> SuiteResult
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let protocol = context.case.protocol;
    let service = service_fn(move |request| response(request, context.clone()));
    if protocol == Protocol::Https2 {
        conn::http2::Builder::new(TokioExecutor::new())
            .max_concurrent_streams(128)
            .initial_stream_window_size(4 * 1024 * 1024)
            .initial_connection_window_size(16 * 1024 * 1024)
            .serve_connection(TokioIo::new(socket), service)
            .await?;
    } else {
        conn::http1::Builder::new()
            .timer(TokioTimer::new())
            .header_read_timeout(Duration::from_secs(30))
            .max_buf_size(32_768)
            .serve_connection(TokioIo::new(socket), service)
            .await?;
    }
    Ok(())
}

async fn response(
    request: Request<Incoming>,
    context: ServerContext,
) -> SuiteResult<Response<Full<Bytes>>> {
    if request.method() != http::Method::GET {
        return Err("peer only accepts GET requests".into());
    }
    let (warmup, id_text) = request
        .uri()
        .path()
        .strip_prefix("/warmup/")
        .map(|id| (true, id))
        .or_else(|| {
            request
                .uri()
                .path()
                .strip_prefix("/measure/")
                .map(|id| (false, id))
        })
        .ok_or("unexpected benchmark request path")?;
    let id = id_text.parse::<usize>()?;
    let budget = if warmup {
        context.case.preflight_requests()
    } else {
        context.case.requests
    };
    if id >= budget {
        return Err("request ID exceeds the configured finite workload".into());
    }
    increment(&context.statistics.requests)?;
    let status = if warmup {
        200
    } else {
        context.case.fault.status(id)
    };
    if status != 200 {
        increment(&context.statistics.errors)?;
    }
    if context.case.response_delay_ms > 0 {
        tokio::select! {
            () = context.cancel.cancelled() => return Err("peer cancelled".into()),
            () = tokio::time::sleep(Duration::from_millis(context.case.response_delay_ms)) => {}
        }
    }
    let mut response = Response::builder()
        .status(status)
        .header(header::CONTENT_LENGTH, context.payload.len())
        .header("x-benchmark-request-id", id_text);
    if status == 429 {
        response = response.header(header::RETRY_AFTER, "0");
    }
    if context.case.pool == Pool::Reconnect {
        response = response.header(header::CONNECTION, "close");
    }
    Ok(response.body(Full::new(context.payload))?)
}

fn increment(counter: &AtomicU64) -> SuiteResult {
    counter
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
            value.checked_add(1)
        })
        .map(|_| ())
        .map_err(|_| "network peer counter overflow".into())
}
