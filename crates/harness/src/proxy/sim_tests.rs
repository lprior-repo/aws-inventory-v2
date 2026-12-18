//! Deterministic network simulations of the fault-injection proxy. The real
//! owner loop, sessions, fault decisions and upstream forwarding run over
//! turmoil sockets with seeded latency, partitions and listener refusal, and
//! every check is made on what the client and the upstream actually observe.
use super::{
    Config, DrainReport, Fault, IDLE_TIMEOUT, Proxy, ProxyError, Schedule, Scope, ScopeFilter,
    Snapshot,
    net::{Network, Stream},
};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    sync::{mpsc, oneshot},
    time::Instant,
};

const PROXY: &str = "proxy";
const UPSTREAM: &str = "upstream";
const CLIENT: &str = "client";
const PROXY_PORT: u16 = 8_080;
const UPSTREAM_PORT: u16 = 9_000;
const MAX_HEAD_LINES: usize = 64;
const SETTLE_POLLS: usize = 10_000;

const OK_HEAD: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\n\r\n";
const OK: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\n\r\n{\"ok\":\"value!\"}";
const UNSIGNED: &[u8] = b"GET / HTTP/1.1\r\nHost: example\r\nConnection: close\r\n\r\n";

type SimResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type Outcome = (Snapshot, DrainReport);

/// turmoil sockets behind the proxy's network seam.
struct Turmoil;

impl Network for Turmoil {
    type Stream = turmoil::net::TcpStream;
    type Listener = turmoil::net::TcpListener;

    async fn bind(address: SocketAddr) -> io::Result<Self::Listener> {
        turmoil::net::TcpListener::bind(address).await
    }

    async fn accept(listener: &Self::Listener) -> io::Result<Self::Stream> {
        listener.accept().await.map(|(socket, _peer)| socket)
    }

    fn local_addr(listener: &Self::Listener) -> io::Result<SocketAddr> {
        listener.local_addr()
    }

    async fn connect(host: &str, port: u16) -> io::Result<Self::Stream> {
        turmoil::net::TcpStream::connect((host, port)).await
    }
}

impl Stream for turmoil::net::TcpStream {
    // turmoil models no SO_LINGER. An injected reset is observed here as the
    // connection closing without a single response byte, which is the
    // behaviour clients act on; the kernel RST itself is covered by the
    // integration suite over real sockets.
    fn abort_on_close(&self) -> io::Result<()> {
        Ok(())
    }

    fn disable_coalescing(&self) -> io::Result<()> {
        self.set_nodelay(true)
    }
}

#[derive(Debug, PartialEq)]
enum Seen {
    Connection,
    Request(Vec<u8>),
}

fn simulation(seed: u64, duration: Duration) -> turmoil::Builder {
    let mut builder = turmoil::Builder::new();
    let _configured = builder
        .simulation_duration(duration)
        .min_message_latency(Duration::from_millis(1))
        .max_message_latency(Duration::from_millis(40))
        .rng_seed(seed);
    builder
}

fn config(seed: u64) -> Config {
    Config::new(format!("http://{UPSTREAM}:{UPSTREAM_PORT}"), seed)
}

fn ensure(condition: bool, message: impl FnOnce() -> String) -> SimResult {
    if condition {
        Ok(())
    } else {
        Err(message().into())
    }
}

/// An HTTP/1.1 origin that records every connection and request it sees and
/// answers each request with `OK`.
fn upstream(sim: &mut turmoil::Sim<'_>) -> mpsc::UnboundedReceiver<Seen> {
    let (seen, events) = mpsc::unbounded_channel();
    sim.host(UPSTREAM, move || {
        let seen = seen.clone();
        async move {
            let listener =
                turmoil::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, UPSTREAM_PORT)).await?;
            loop {
                let (socket, _peer) = listener.accept().await?;
                seen.send(Seen::Connection)?;
                drop(tokio::task::spawn_local(answer(socket, seen.clone())));
            }
        }
    });
    events
}

async fn answer(socket: turmoil::net::TcpStream, seen: mpsc::UnboundedSender<Seen>) -> SimResult {
    let mut reader = BufReader::new(socket);
    while let Some(request) = read_head(&mut reader).await? {
        let close = request
            .windows(b"Connection: close".len())
            .any(|window| window == b"Connection: close");
        seen.send(Seen::Request(request))?;
        reader.get_mut().write_all(OK).await?;
        if close {
            break;
        }
    }
    Ok(())
}

/// Run the real proxy on the `proxy` host until the client signals `done`
/// and `sessions` sessions have finished, then drain it and hand back what it
/// recorded.
fn proxy(
    sim: &mut turmoil::Sim<'_>,
    config: Config,
    sessions: u64,
) -> (
    oneshot::Receiver<()>,
    oneshot::Sender<()>,
    oneshot::Receiver<Outcome>,
) {
    let (ready, started) = oneshot::channel();
    let (finish, done) = oneshot::channel();
    let (report, outcome) = oneshot::channel();
    sim.client(PROXY, async move {
        let bind = SocketAddr::from((Ipv4Addr::UNSPECIFIED, PROXY_PORT));
        let proxy = Proxy::start_on::<Turmoil>(config, bind).await?;
        ready
            .send(())
            .map_err(|()| "client stopped before the proxy started")?;
        done.await?;
        settle(&proxy, sessions).await?;
        let snapshot = proxy.snapshot()?;
        let drained = proxy.shutdown().await?;
        report
            .send((snapshot, drained))
            .map_err(|_unsent| "outcome receiver dropped")?;
        Ok(())
    });
    (started, finish, outcome)
}

async fn settle(proxy: &Proxy, sessions: u64) -> SimResult {
    for _ in 0..SETTLE_POLLS {
        if proxy.snapshot()?.counters.finished >= sessions {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    Err(format!("proxy never finished {sessions} sessions").into())
}

async fn read_head<R: AsyncBufRead + Unpin>(reader: &mut R) -> io::Result<Option<Vec<u8>>> {
    let mut head = Vec::new();
    for _ in 0..MAX_HEAD_LINES {
        let start = head.len();
        if reader.read_until(b'\n', &mut head).await? == 0 {
            return if head.is_empty() {
                Ok(None)
            } else {
                Err(io::ErrorKind::UnexpectedEof.into())
            };
        }
        if head.get(start..) == Some(b"\r\n".as_slice()) {
            return Ok(Some(head));
        }
    }
    Err(io::Error::other("HTTP head too long"))
}

fn content_length(head: &[u8]) -> io::Result<usize> {
    std::str::from_utf8(head)
        .map_err(io::Error::other)?
        .split("\r\n")
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _value)| name.eq_ignore_ascii_case("content-length"))
        .ok_or_else(|| io::Error::other("missing content-length"))?
        .1
        .trim()
        .parse()
        .map_err(io::Error::other)
}

/// Read one Content-Length framed response from a keep-alive connection.
async fn read_response<R: AsyncBufRead + Unpin>(reader: &mut R) -> io::Result<Vec<u8>> {
    let mut response = read_head(reader)
        .await?
        .ok_or(io::ErrorKind::UnexpectedEof)?;
    let head = response.len();
    response.resize(head.saturating_add(content_length(&response)?), 0);
    let body = response
        .get_mut(head..)
        .ok_or_else(|| io::Error::other("body"))?;
    reader.read_exact(body).await?;
    Ok(response)
}

async fn dial() -> io::Result<turmoil::net::TcpStream> {
    turmoil::net::TcpStream::connect((PROXY, PROXY_PORT)).await
}

/// One request on a fresh connection, read until the proxy closes it.
async fn exchange(request: &[u8]) -> io::Result<Vec<u8>> {
    let mut socket = dial().await?;
    socket.write_all(request).await?;
    let mut bytes = Vec::new();
    let _read = socket.read_to_end(&mut bytes).await?;
    Ok(bytes)
}

/// The client saw the connection end without one response byte.
fn closed_silently(result: &io::Result<Vec<u8>>) -> bool {
    match result {
        Ok(bytes) => bytes.is_empty(),
        Err(error) => error.kind() == io::ErrorKind::ConnectionReset,
    }
}

fn signed(service: &str) -> Vec<u8> {
    format!(
        "GET /{service} HTTP/1.1\r\nHost: {service}.us-east-1.amazonaws.com\r\n\
         Authorization: AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20261218/us-east-1/{service}/aws4_request, \
         SignedHeaders=host, Signature=abc\r\n\r\n"
    )
    .into_bytes()
}

fn drain(events: &mut mpsc::UnboundedReceiver<Seen>) -> Vec<Seen> {
    std::iter::from_fn(|| events.try_recv().ok()).collect()
}

fn schedule(config: &mut Config, faults: &[(u64, Fault)]) {
    config
        .schedule
        .extend(faults.iter().map(|&(ordinal, fault)| Schedule {
            scope: Scope::Unsigned,
            ordinal,
            fault,
        }));
}

fn fault_count(snapshot: &Snapshot, fault: Fault) -> u64 {
    snapshot.counters.faults.get(&fault).copied().unwrap_or(0)
}

#[test]
fn keep_alive_requests_are_forwarded_byte_exact_over_one_reused_upstream() -> SimResult {
    const DELAY: Duration = Duration::from_millis(250);
    for seed in 0..8 {
        let mut sim = simulation(seed, Duration::from_secs(60)).build();
        let mut events = upstream(&mut sim);
        let mut config = config(seed);
        config.latency = vec![(ScopeFilter::default(), DELAY)];
        let (started, finish, outcome) = proxy(&mut sim, config, 1);
        let requests = [signed("s3"), signed("ec2"), signed("sqs")];
        let sent = requests.clone();
        sim.client(CLIENT, async move {
            started.await?;
            let mut reader = BufReader::new(dial().await?);
            for request in &sent {
                reader.get_mut().write_all(request).await?;
                let began = Instant::now();
                let response = read_response(&mut reader).await?;
                ensure(response == OK, || {
                    format!("seed {seed}: unexpected response {response:?}")
                })?;
                ensure(began.elapsed() >= DELAY, || {
                    format!("seed {seed}: configured latency was not applied")
                })?;
            }
            drop(reader);
            finish.send(()).map_err(|()| "proxy stopped early")?;
            Ok(())
        });
        sim.run()?;

        let (snapshot, drained) = outcome.blocking_recv()?;
        let expected: Vec<_> = std::iter::once(Seen::Connection)
            .chain(requests.into_iter().map(Seen::Request))
            .collect();
        let seen = drain(&mut events);
        ensure(seen == expected, || {
            format!("seed {seed}: upstream saw {seen:?}")
        })?;
        let counters = &snapshot.counters;
        ensure(
            (counters.accepted, counters.requests, counters.forwarded) == (1, 3, 3),
            || format!("seed {seed}: counters {counters:?}"),
        )?;
        ensure(
            (drained.accepted, drained.completed, drained.failed) == (1, 1, 0),
            || format!("seed {seed}: drain {drained:?}"),
        )?;
    }
    Ok(())
}

#[test]
fn scheduled_faults_are_applied_at_their_ordinals() -> SimResult {
    const STALL_PROBE: &[u8] = b"more";
    for seed in 0..4 {
        let mut sim = simulation(seed, Duration::from_secs(60)).build();
        let mut events = upstream(&mut sim);
        let mut config = config(seed);
        schedule(
            &mut config,
            &[
                (0, Fault::Throttle),
                (1, Fault::Truncation),
                (2, Fault::Stall),
                (3, Fault::Reset),
            ],
        );
        let (started, finish, outcome) = proxy(&mut sim, config, 5);
        sim.client(CLIENT, async move {
            started.await?;

            let throttled = exchange(UNSIGNED).await?;
            ensure(
                throttled.starts_with(b"HTTP/1.1 400 ")
                    && throttled
                        .windows(b"ThrottlingException".len())
                        .any(|window| window == b"ThrottlingException"),
                || format!("seed {seed}: not throttled: {throttled:?}"),
            )?;

            let truncated = exchange(UNSIGNED).await?;
            ensure(
                truncated.starts_with(OK_HEAD)
                    && truncated.len() < OK.len()
                    && OK.starts_with(&truncated),
                || format!("seed {seed}: not truncated: {truncated:?}"),
            )?;

            let mut stalled = dial().await?;
            stalled.write_all(UNSIGNED).await?;
            let mut byte = [0u8; 1];
            let waited =
                tokio::time::timeout(Duration::from_secs(5), stalled.read(&mut byte)).await;
            ensure(waited.is_err(), || {
                format!("seed {seed}: stalled request was answered: {waited:?}")
            })?;
            stalled.write_all(STALL_PROBE).await?;
            stalled.shutdown().await?;
            let _closed = stalled.read(&mut byte).await?;
            drop(stalled);

            let reset = exchange(UNSIGNED).await;
            ensure(closed_silently(&reset), || {
                format!("seed {seed}: reset connection answered: {reset:?}")
            })?;

            let forwarded = exchange(UNSIGNED).await?;
            ensure(forwarded == OK, || {
                format!("seed {seed}: unexpected response {forwarded:?}")
            })?;
            finish.send(()).map_err(|()| "proxy stopped early")?;
            Ok(())
        });
        sim.run()?;

        let (snapshot, drained) = outcome.blocking_recv()?;
        let requests = drain(&mut events)
            .into_iter()
            .filter(|event| matches!(event, Seen::Request(_)))
            .count();
        ensure(requests == 2, || {
            format!("seed {seed}: upstream saw {requests} requests, expected truncation + clean")
        })?;
        for fault in [
            Fault::Throttle,
            Fault::Truncation,
            Fault::Stall,
            Fault::Reset,
        ] {
            ensure(fault_count(&snapshot, fault) == 1, || {
                format!("seed {seed}: {fault:?} not recorded once: {snapshot:?}")
            })?;
        }
        let counters = &snapshot.counters;
        ensure(
            (counters.forwarded, counters.stalled_bytes) == (2, 4),
            || format!("seed {seed}: counters {counters:?}"),
        )?;
        ensure(
            (drained.accepted, drained.completed, drained.failed) == (5, 5, 0),
            || format!("seed {seed}: drain {drained:?}"),
        )?;
    }
    Ok(())
}

#[test]
fn silent_upstream_trips_the_idle_deadline_and_the_proxy_recovers() -> SimResult {
    for seed in 0..4 {
        let mut sim = simulation(seed, Duration::from_secs(240)).build();
        let mut events = upstream(&mut sim);
        let (started, finish, outcome) = proxy(&mut sim, config(seed), 3);
        let first = signed("s3");
        let sent = first.clone();
        sim.client(CLIENT, async move {
            started.await?;

            // A partition after the upstream connection is established: the
            // forwarded request vanishes and the response read must time out.
            let mut reader = BufReader::new(dial().await?);
            reader.get_mut().write_all(&sent).await?;
            let response = read_response(&mut reader).await?;
            ensure(response == OK, || {
                format!("seed {seed}: unexpected response {response:?}")
            })?;
            turmoil::partition(PROXY, UPSTREAM);
            let began = Instant::now();
            reader.get_mut().write_all(UNSIGNED).await?;
            let mut rest = Vec::new();
            let cut = reader.read_to_end(&mut rest).await.map(|_read| rest);
            silent_after_deadline(seed, "partitioned response", &cut, began)?;
            turmoil::repair(PROXY, UPSTREAM);

            // A held link while dialling: the upstream connect must time out.
            turmoil::hold(PROXY, UPSTREAM);
            let began = Instant::now();
            let held = exchange(UNSIGNED).await;
            silent_after_deadline(seed, "held connect", &held, began)?;
            turmoil::release(PROXY, UPSTREAM);

            let recovered = exchange(UNSIGNED).await?;
            ensure(recovered == OK, || {
                format!("seed {seed}: no recovery after repair: {recovered:?}")
            })?;
            finish.send(()).map_err(|()| "proxy stopped early")?;
            Ok(())
        });
        sim.run()?;

        let (snapshot, drained) = outcome.blocking_recv()?;
        let requests: Vec<_> = drain(&mut events)
            .into_iter()
            .filter_map(|event| match event {
                Seen::Request(request) => Some(request),
                Seen::Connection => None,
            })
            .collect();
        ensure(requests == [first, UNSIGNED.to_vec()], || {
            format!("seed {seed}: upstream saw {requests:?}")
        })?;
        ensure(snapshot.counters.forwarded == 3, || {
            format!("seed {seed}: counters {:?}", snapshot.counters)
        })?;
        ensure(
            (drained.accepted, drained.completed, drained.failed) == (3, 3, 2)
                && matches!(drained.last_error, Some(ProxyError::Timeout)),
            || format!("seed {seed}: drain {drained:?}"),
        )?;
    }
    Ok(())
}

fn silent_after_deadline(
    seed: u64,
    what: &str,
    result: &io::Result<Vec<u8>>,
    began: Instant,
) -> SimResult {
    let waited = began.elapsed();
    ensure(closed_silently(result), || {
        format!("seed {seed}: {what} answered: {result:?}")
    })?;
    ensure(waited >= IDLE_TIMEOUT, || {
        format!("seed {seed}: {what} gave up after {waited:?}, before the idle deadline")
    })
}

#[test]
fn refused_connection_fault_closes_the_listener_for_its_window() -> SimResult {
    const WINDOW: Duration = Duration::from_secs(5);
    for seed in 0..4 {
        let mut sim = simulation(seed, Duration::from_secs(60)).build();
        let mut events = upstream(&mut sim);
        let mut config = config(seed);
        config.refusal_duration = WINDOW;
        schedule(&mut config, &[(0, Fault::RefusedConnection)]);
        let (started, finish, outcome) = proxy(&mut sim, config, 2);
        sim.client(CLIENT, async move {
            started.await?;
            let refusing = exchange(UNSIGNED).await;
            ensure(closed_silently(&refusing), || {
                format!("seed {seed}: refusing request answered: {refusing:?}")
            })?;
            for probe in 0..2 {
                let attempt = dial().await;
                ensure(
                    attempt
                        .as_ref()
                        .is_err_and(|error| error.kind() == io::ErrorKind::ConnectionRefused),
                    || format!("seed {seed}: probe {probe} inside the window: {attempt:?}"),
                )?;
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            tokio::time::sleep(WINDOW).await;
            let resumed = exchange(UNSIGNED).await?;
            ensure(resumed == OK, || {
                format!("seed {seed}: listener did not resume: {resumed:?}")
            })?;
            finish.send(()).map_err(|()| "proxy stopped early")?;
            Ok(())
        });
        sim.run()?;

        let (snapshot, drained) = outcome.blocking_recv()?;
        let requests = drain(&mut events)
            .into_iter()
            .filter(|event| matches!(event, Seen::Request(_)))
            .count();
        ensure(requests == 1, || {
            format!("seed {seed}: upstream saw {requests} requests")
        })?;
        ensure(
            fault_count(&snapshot, Fault::RefusedConnection) == 1,
            || format!("seed {seed}: refusal not recorded: {snapshot:?}"),
        )?;
        ensure(
            (drained.accepted, drained.completed, drained.failed) == (2, 2, 0),
            || format!("seed {seed}: drain {drained:?}"),
        )?;
    }
    Ok(())
}
