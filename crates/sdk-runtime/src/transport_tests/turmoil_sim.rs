//! Deterministic network simulations of connection admission. The real
//! `MetadataConnector` (connection permits, admission deadline, connect
//! deadline and per-origin circuit) dials over turmoil sockets with seeded
//! latency and partitions, behind a real hyper client and server.
use std::{
    convert::Infallible,
    error::Error,
    future::Future,
    io,
    net::Ipv4Addr,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll},
    time::Duration,
};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response, body::Incoming, service::service_fn};
use hyper_util::{
    client::legacy::{
        Client,
        connect::{Connected, Connection},
    },
    rt::{TokioExecutor, TokioIo},
};
use tokio::{sync::Semaphore, time::Instant};

use super::super::{
    IdleRegistry, MetadataConnector, OriginCircuits, SocketTelemetry, is_admission_timeout,
    is_origin_circuit_open, is_unreachable,
};

const PORT: u16 = 80;
const SEEDS: u64 = 8;
const ADMISSION: Duration = Duration::from_secs(2);
const CONNECT: Duration = Duration::from_secs(3);
const SLOW: Duration = Duration::from_secs(10);

type SimResult<T = ()> = Result<T, Box<dyn Error>>;
type SimClient = Client<MetadataConnector<TurmoilConnector>, Full<Bytes>>;

/// Dials turmoil sockets and counts every dial it is asked to make.
#[derive(Clone)]
struct TurmoilConnector {
    dials: Arc<AtomicUsize>,
}

struct SimConnection(TokioIo<turmoil::net::TcpStream>);

impl tower_service::Service<http::Uri> for TurmoilConnector {
    type Response = SimConnection;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = io::Result<SimConnection>> + Send>>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, uri: http::Uri) -> Self::Future {
        let dials = Arc::clone(&self.dials);
        Box::pin(async move {
            let host = uri
                .host()
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "URI host missing"))?
                .to_owned();
            let port = uri.port_u16().unwrap_or(PORT);
            let _dialled = dials.fetch_add(1, Ordering::SeqCst);
            let stream = turmoil::net::TcpStream::connect((host.as_str(), port)).await?;
            Ok(SimConnection(TokioIo::new(stream)))
        })
    }
}

impl Connection for SimConnection {
    fn connected(&self) -> Connected {
        Connected::new()
    }
}

impl hyper::rt::Read for SimConnection {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: hyper::rt::ReadBufCursor<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(context, buffer)
    }
}

impl hyper::rt::Write for SimConnection {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(context, buffer)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(context)
    }
}

/// The client side of one simulation: a hyper client over the real connector.
/// Each request holds its origin's activity, as the production client does.
struct Dialer {
    client: SimClient,
    dials: Arc<AtomicUsize>,
    origins: Arc<OriginCircuits>,
    idle: Arc<IdleRegistry>,
}

impl Dialer {
    fn new(permits: usize) -> Self {
        let dials = Arc::new(AtomicUsize::new(0));
        let idle = Arc::new(IdleRegistry::default());
        let origins = Arc::new(OriginCircuits::default());
        let connector = MetadataConnector {
            inner: TurmoilConnector {
                dials: Arc::clone(&dials),
            },
            permits: Some(Arc::new(Semaphore::new(permits))),
            dials: None,
            idle: Arc::downgrade(&idle),
            pool: None,
            admission_timeout: ADMISSION,
            connect_timeout: CONNECT,
            telemetry: Arc::new(SocketTelemetry::default()),
            origins: Arc::clone(&origins),
        };
        Self {
            client: Client::builder(TokioExecutor::new()).build(connector),
            dials,
            origins,
            idle,
        }
    }

    fn dials(&self) -> usize {
        self.dials.load(Ordering::SeqCst)
    }

    async fn get(&self, host: &str, path: &str) -> SimResult<Bytes> {
        let origin = format!("http://{host}:{PORT}");
        let uri: http::Uri = format!("{origin}{path}").parse()?;
        let _activity = self.idle.begin_request(origin.into_boxed_str());
        let response = self.client.get(uri).await?;
        Ok(response.into_body().collect().await?.to_bytes())
    }
}

fn simulation(seed: u64) -> turmoil::Builder {
    let mut builder = turmoil::Builder::new();
    let _configured = builder
        .simulation_duration(Duration::from_secs(120))
        .min_message_latency(Duration::from_millis(1))
        .max_message_latency(Duration::from_millis(50))
        .rng_seed(seed);
    builder
}

/// An HTTP/1.1 origin that echoes the request path, after `SLOW` for `/slow`.
fn origin(sim: &mut turmoil::Sim<'_>, name: &str, accepted: &Arc<AtomicUsize>) {
    let accepted = Arc::clone(accepted);
    sim.host(name, move || {
        let accepted = Arc::clone(&accepted);
        async move {
            let listener = turmoil::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).await?;
            loop {
                let (stream, _peer) = listener.accept().await?;
                let _accepted = accepted.fetch_add(1, Ordering::SeqCst);
                drop(tokio::spawn(async move {
                    let service = service_fn(|request: Request<Incoming>| async move {
                        if request.uri().path() == "/slow" {
                            tokio::time::sleep(SLOW).await;
                        }
                        let body = Bytes::from(request.uri().path().to_owned());
                        Ok::<_, Infallible>(Response::new(Full::new(body)))
                    });
                    hyper::server::conn::http1::Builder::new()
                        .serve_connection(TokioIo::new(stream), service)
                        .await
                }));
            }
        }
    });
}

fn io_failure<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a io::Error> {
    let mut source = Some(error);
    while let Some(current) = source {
        if let Some(io_error) = current.downcast_ref::<io::Error>() {
            return Some(io_error);
        }
        source = current.source();
    }
    None
}

fn ensure(condition: bool, message: impl FnOnce() -> String) -> SimResult {
    if condition {
        Ok(())
    } else {
        Err(message().into())
    }
}

#[test]
fn sequential_requests_reuse_one_admitted_connection_under_seeded_latency() -> SimResult {
    for seed in 0..SEEDS {
        let accepted = Arc::new(AtomicUsize::new(0));
        let mut sim = simulation(seed).build();
        origin(&mut sim, "server", &accepted);
        sim.client("client", async move {
            let dialer = Dialer::new(1);
            for request in 0..5 {
                let path = format!("/r{request}");
                let body = dialer.get("server", &path).await?;
                ensure(body == path.as_bytes(), || {
                    format!("seed {seed}: {path} came back as {body:?}")
                })?;
            }
            ensure(dialer.dials() == 1, || {
                format!(
                    "seed {seed}: {} dials for 5 keep-alive requests",
                    dialer.dials()
                )
            })?;
            Ok(())
        });
        sim.run()?;
        let connections = accepted.load(Ordering::SeqCst);
        ensure(connections == 1, || {
            format!("seed {seed}: origin accepted {connections} connections")
        })?;
    }
    Ok(())
}

#[test]
fn an_unreachable_origin_opens_its_circuit_without_leaking_the_connection_permit() -> SimResult {
    let server = Arc::new(AtomicUsize::new(0));
    let other = Arc::new(AtomicUsize::new(0));
    let mut sim = simulation(11).build();
    origin(&mut sim, "server", &server);
    origin(&mut sim, "other", &other);
    sim.client("client", async move {
        let dialer = Dialer::new(1);
        turmoil::partition("client", "server");
        let start = Instant::now();
        let first = dialer.get("server", "/").await;
        let elapsed = Instant::now().duration_since(start);
        let failure = first.err().ok_or("a partitioned origin answered")?;
        let cause = io_failure(failure.as_ref()).ok_or("dial failure carried no io error")?;
        ensure(is_unreachable(cause), || {
            format!("partitioned dial failed with {cause:?}, not as unreachable")
        })?;
        ensure(elapsed <= CONNECT, || {
            format!("partitioned dial took {elapsed:?}, past the {CONNECT:?} connect deadline")
        })?;
        ensure(dialer.dials() == 1, || format!("{} dials", dialer.dials()))?;

        let again = dialer.get("server", "/").await;
        let failure = again.err().ok_or("an open circuit admitted a dial")?;
        ensure(is_origin_circuit_open(failure.as_ref()), || {
            format!("retry failed with {failure:?}, not with the open origin circuit")
        })?;
        ensure(dialer.dials() == 1, || {
            format!("the open circuit still dialled: {} dials", dialer.dials())
        })?;
        ensure(!dialer.origins.is_empty(), || {
            "no origin circuit recorded".to_owned()
        })?;

        let body = dialer.get("other", "/healthy").await?;
        ensure(body == b"/healthy".as_slice(), || {
            format!("other answered {body:?}")
        })?;
        ensure(dialer.dials() == 2, || format!("{} dials", dialer.dials()))?;
        Ok(())
    });
    sim.run()?;
    ensure(server.load(Ordering::SeqCst) == 0, || {
        "the partitioned origin accepted a connection".to_owned()
    })?;
    ensure(other.load(Ordering::SeqCst) == 1, || {
        "the healthy origin was not reached through the released permit".to_owned()
    })
}

#[test]
fn a_busy_connection_permit_fails_a_second_origin_at_the_admission_deadline() -> SimResult {
    for seed in 0..SEEDS {
        let server = Arc::new(AtomicUsize::new(0));
        let other = Arc::new(AtomicUsize::new(0));
        let mut sim = simulation(seed).build();
        origin(&mut sim, "server", &server);
        origin(&mut sim, "other", &other);
        sim.client("client", async move {
            let dialer = Arc::new(Dialer::new(1));
            let busy = Arc::clone(&dialer);
            let slow = tokio::spawn(async move {
                busy.get("server", "/slow")
                    .await
                    .map_err(|error| error.to_string())
            });
            while dialer.dials() == 0 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            let start = Instant::now();
            let waiting = dialer.get("other", "/fast").await;
            let elapsed = Instant::now().duration_since(start);
            let failure = waiting
                .err()
                .ok_or("a second origin dialled past a held permit")?;
            ensure(is_admission_timeout(failure.as_ref()), || {
                format!("seed {seed}: second origin failed with {failure:?}, not at admission")
            })?;
            ensure(
                elapsed >= ADMISSION
                    && elapsed < ADMISSION.saturating_add(Duration::from_millis(100)),
                || {
                    format!(
                        "seed {seed}: admission gave up after {elapsed:?}, not at {ADMISSION:?}"
                    )
                },
            )?;
            let body = slow.await??;
            ensure(body == b"/slow".as_slice(), || {
                format!("seed {seed}: slow answered {body:?}")
            })?;
            ensure(dialer.dials() == 1, || {
                format!("seed {seed}: {} dials", dialer.dials())
            })?;
            Ok(())
        });
        sim.run()?;
        ensure(other.load(Ordering::SeqCst) == 0, || {
            format!("seed {seed}: the second origin was dialled without a permit")
        })?;
    }
    Ok(())
}
