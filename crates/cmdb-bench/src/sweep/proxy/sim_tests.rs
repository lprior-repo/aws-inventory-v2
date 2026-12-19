//! Deterministic network simulations of the sweep's TLS front: the real
//! accept loop, TLS termination and byte relay to the fault proxy, driven
//! over turmoil sockets with seeded latency and held links.
use super::transport::{self, Network, Report};
use rustls_pki_types::{CertificateDer, ServerName, pem::PemObject};
use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader},
    sync::{mpsc, oneshot},
    time::Instant,
};
use tokio_rustls::{
    TlsAcceptor, TlsConnector,
    rustls::{ClientConfig, RootCertStore},
};
use tokio_util::sync::CancellationToken;

const FRONT: &str = "front";
const UPSTREAM: &str = "upstream";
const CLIENT: &str = "client";
const FRONT_PORT: u16 = 8_443;
const UPSTREAM_PORT: u16 = 9_000;
const HANDSHAKE_DEADLINE: Duration = Duration::from_secs(10);
const MAX_HEAD_LINES: usize = 64;

type SimResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// turmoil sockets behind the front's network seam.
struct Turmoil;

impl Network for Turmoil {
    type Stream = turmoil::net::TcpStream;
    type Listener = turmoil::net::TcpListener;

    async fn accept(listener: &Self::Listener) -> io::Result<Self::Stream> {
        listener.accept().await.map(|(socket, _peer)| socket)
    }

    async fn connect(address: SocketAddr) -> io::Result<Self::Stream> {
        turmoil::net::TcpStream::connect(address).await
    }
}

fn simulation(seed: u64) -> turmoil::Builder {
    let mut builder = turmoil::Builder::new();
    let _configured = builder
        .simulation_duration(Duration::from_secs(120))
        .min_message_latency(Duration::from_millis(1))
        .max_message_latency(Duration::from_millis(40))
        .rng_seed(seed);
    builder
}

fn ensure(condition: bool, message: impl FnOnce() -> String) -> SimResult {
    if condition {
        Ok(())
    } else {
        Err(message().into())
    }
}

/// A server identity for the front and a client that trusts only it.
fn identities() -> SimResult<(TlsAcceptor, TlsConnector)> {
    let (config, pem) = transport::identity()?;
    let mut roots = RootCertStore::empty();
    for certificate in CertificateDer::pem_slice_iter(pem.as_bytes()) {
        roots.add(certificate?)?;
    }
    let client = ClientConfig::builder_with_provider(Arc::new(
        tokio_rustls::rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Ok((
        TlsAcceptor::from(Arc::new(config)),
        TlsConnector::from(Arc::new(client)),
    ))
}

/// The fault proxy's place: an HTTP/1.1 origin that echoes each request body
/// back and records every request it receives.
fn upstream(sim: &mut turmoil::Sim<'_>) -> mpsc::UnboundedReceiver<Vec<u8>> {
    let (seen, requests) = mpsc::unbounded_channel();
    sim.host(UPSTREAM, move || {
        let seen = seen.clone();
        async move {
            let listener =
                turmoil::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, UPSTREAM_PORT)).await?;
            loop {
                let (socket, _peer) = listener.accept().await?;
                drop(tokio::task::spawn_local(echo(socket, seen.clone())));
            }
        }
    });
    requests
}

async fn echo(socket: turmoil::net::TcpStream, seen: mpsc::UnboundedSender<Vec<u8>>) -> SimResult {
    let mut reader = BufReader::new(socket);
    let Some(mut request) = read_head(&mut reader).await? else {
        return Ok(());
    };
    let head = request.len();
    request.resize(head.saturating_add(content_length(&request)?), 0);
    reader
        .read_exact(request.get_mut(head..).ok_or("body")?)
        .await?;
    let body = request.get(head..).ok_or("body")?.to_vec();
    seen.send(request)?;
    let mut response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(&body);
    reader.get_mut().write_all(&response).await?;
    reader.get_mut().shutdown().await?;
    Ok(())
}

/// Run the real TLS front until the client cancels it, then hand back its
/// report.
fn front(
    sim: &mut turmoil::Sim<'_>,
    acceptor: TlsAcceptor,
    cancel: CancellationToken,
) -> (oneshot::Receiver<()>, oneshot::Receiver<Report>) {
    let (ready, started) = oneshot::channel();
    let (report, outcome) = oneshot::channel();
    sim.client(FRONT, async move {
        let listener = turmoil::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, FRONT_PORT)).await?;
        let upstream = SocketAddr::new(turmoil::lookup(UPSTREAM), UPSTREAM_PORT);
        ready
            .send(())
            .map_err(|()| "client stopped before the front started")?;
        let served = transport::serve::<Turmoil>(listener, acceptor, upstream, cancel).await?;
        report
            .send(served)
            .map_err(|_unsent| "report receiver dropped")?;
        Ok(())
    });
    (started, outcome)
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
        .map_or(Ok(0), |(_name, value)| {
            value.trim().parse().map_err(io::Error::other)
        })
}

fn payload(length: usize, seed: u64) -> Vec<u8> {
    let mut state = seed;
    (0..length)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let [.., byte] = state.to_le_bytes();
            byte
        })
        .collect()
}

fn post(body: &[u8]) -> Vec<u8> {
    let mut request = format!(
        "POST /echo HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    request.extend_from_slice(body);
    request
}

async fn dial() -> io::Result<turmoil::net::TcpStream> {
    turmoil::net::TcpStream::connect((FRONT, FRONT_PORT)).await
}

async fn read_all<R: AsyncRead + Unpin>(reader: &mut R) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let _read = reader.read_to_end(&mut bytes).await?;
    Ok(bytes)
}

/// One request over TLS through the front, read until the relay closes.
async fn exchange(connector: &TlsConnector, request: &[u8]) -> io::Result<Vec<u8>> {
    let name = ServerName::try_from("127.0.0.1").map_err(io::Error::other)?;
    let mut tls = connector.connect(name, dial().await?).await?;
    tls.write_all(request).await?;
    tls.flush().await?;
    let mut bytes = Vec::new();
    match tls.read_to_end(&mut bytes).await {
        Ok(_read) => Ok(bytes),
        // The relay may drop TCP without a close_notify once the upstream
        // has finished; what arrived before that is the whole answer.
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(bytes),
        Err(error) => Err(error),
    }
}

fn echoed(body: &[u8]) -> Vec<u8> {
    let mut response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(body);
    response
}

/// The relay ended without forwarding a single application byte.
fn no_answer(result: &io::Result<Vec<u8>>) -> bool {
    match result {
        Ok(bytes) => bytes.is_empty(),
        Err(error) => matches!(
            error.kind(),
            io::ErrorKind::ConnectionReset | io::ErrorKind::UnexpectedEof
        ),
    }
}

fn drain(requests: &mut mpsc::UnboundedReceiver<Vec<u8>>) -> Vec<Vec<u8>> {
    std::iter::from_fn(|| requests.try_recv().ok()).collect()
}

#[test]
fn tls_requests_are_relayed_byte_exact_in_both_directions() -> SimResult {
    for seed in 0..8 {
        let (acceptor, connector) = identities()?;
        let mut sim = simulation(seed).build();
        let mut requests = upstream(&mut sim);
        let cancel = CancellationToken::new();
        let (started, outcome) = front(&mut sim, acceptor, cancel.clone());
        let bodies = [
            Vec::new(),
            payload(1, seed),
            payload(70_000, seed.wrapping_add(1)),
        ];
        let sent: Vec<_> = bodies.iter().map(|body| post(body)).collect();
        let expected = sent.clone();
        sim.client(CLIENT, async move {
            started.await?;
            for body in &bodies {
                let response = exchange(&connector, &post(body)).await?;
                ensure(response == echoed(body), || {
                    format!(
                        "seed {seed}: {}-byte body came back as {} bytes",
                        body.len(),
                        response.len()
                    )
                })?;
            }
            cancel.cancel();
            Ok(())
        });
        sim.run()?;

        let report = outcome.blocking_recv()?;
        ensure(report.connection_failures == 0, || {
            format!("seed {seed}: report {report:?}")
        })?;
        let seen = drain(&mut requests);
        ensure(seen == expected, || {
            format!(
                "seed {seed}: upstream saw {} requests, not the {} sent byte-exact",
                seen.len(),
                sent.len()
            )
        })?;
    }
    Ok(())
}

#[test]
fn failed_handshakes_and_an_unreachable_upstream_are_counted_and_survived() -> SimResult {
    for seed in 0..4 {
        let (acceptor, connector) = identities()?;
        let mut sim = simulation(seed).build();
        let mut requests = upstream(&mut sim);
        let cancel = CancellationToken::new();
        let (started, outcome) = front(&mut sim, acceptor, cancel.clone());
        let body = payload(512, seed);
        let expected = post(&body);
        sim.client(CLIENT, async move {
            started.await?;

            // Plain HTTP at the TLS port: the handshake fails, nothing is
            // relayed.
            let mut plain = dial().await?;
            plain.write_all(&post(b"plaintext")).await?;
            let refused = read_all(&mut plain).await;
            ensure(
                refused
                    .as_ref()
                    .map_or(true, |bytes| !bytes.starts_with(b"HTTP/")),
                || format!("seed {seed}: plaintext was relayed: {refused:?}"),
            )?;

            // A client that never says hello is cut at the handshake deadline.
            let began = Instant::now();
            let mut silent = dial().await?;
            let closed = read_all(&mut silent).await;
            let waited = began.elapsed();
            ensure(no_answer(&closed) && waited >= HANDSHAKE_DEADLINE, || {
                format!("seed {seed}: silent client closed after {waited:?}: {closed:?}")
            })?;

            // An upstream that swallows the dial is cut at the connect
            // deadline, after a successful handshake.
            turmoil::hold(FRONT, UPSTREAM);
            let began = Instant::now();
            let held = exchange(&connector, &post(b"held")).await;
            let waited = began.elapsed();
            ensure(no_answer(&held) && waited >= HANDSHAKE_DEADLINE, || {
                format!("seed {seed}: held upstream answered after {waited:?}: {held:?}")
            })?;
            turmoil::release(FRONT, UPSTREAM);

            // The front keeps serving after every failure.
            let response = exchange(&connector, &post(&body)).await?;
            ensure(response == echoed(&body), || {
                format!("seed {seed}: no recovery: {} bytes", response.len())
            })?;
            cancel.cancel();
            Ok(())
        });
        sim.run()?;

        let report = outcome.blocking_recv()?;
        ensure(report.connection_failures == 3, || {
            format!("seed {seed}: expected 3 counted failures, report {report:?}")
        })?;
        let seen = drain(&mut requests);
        ensure(seen == [expected], || {
            format!("seed {seed}: upstream saw {} requests", seen.len())
        })?;
    }
    Ok(())
}

#[test]
fn cancellation_stops_the_front_and_releases_in_flight_relays() -> SimResult {
    for seed in 0..4 {
        let (acceptor, connector) = identities()?;
        let mut sim = simulation(seed).build();
        let mut requests = upstream(&mut sim);
        let cancel = CancellationToken::new();
        let (started, outcome) = front(&mut sim, acceptor, cancel.clone());
        sim.client(CLIENT, async move {
            started.await?;
            // Hold the upstream link once the handshake is done, so the relay
            // is parked mid-flight dialling an upstream that never answers.
            let name = ServerName::try_from("127.0.0.1")?;
            let mut tls = connector.connect(name, dial().await?).await?;
            turmoil::hold(FRONT, UPSTREAM);
            tls.write_all(&post(b"parked")).await?;
            tls.flush().await?;
            tokio::time::sleep(Duration::from_secs(1)).await;
            let began = Instant::now();
            cancel.cancel();
            let mut bytes = Vec::new();
            let closed = tls.read_to_end(&mut bytes).await.map(|_read| bytes);
            let waited = began.elapsed();
            ensure(no_answer(&closed) && waited < HANDSHAKE_DEADLINE, || {
                format!("seed {seed}: in-flight relay outlived cancel by {waited:?}: {closed:?}")
            })?;
            Ok(())
        });
        sim.run()?;

        // The front only reports once `serve` has returned, so a report here
        // means cancellation stopped the accept loop and drained the relay.
        let report = outcome.blocking_recv()?;
        ensure(report.connection_failures == 0, || {
            format!("seed {seed}: a cancelled relay was counted as failed: {report:?}")
        })?;
        let seen = drain(&mut requests);
        ensure(seen.is_empty(), || {
            format!("seed {seed}: held upstream saw {} requests", seen.len())
        })?;
    }
    Ok(())
}
