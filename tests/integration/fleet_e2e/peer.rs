#[path = "peer/protocol.rs"]
mod protocol;
#[path = "peer/script.rs"]
mod script;

pub(super) use script::{Phase, Script};

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Instant,
};

use anyhow::{Context, Result, ensure};
use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair};
use rustls_pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::{
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
};
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;

use super::{DEADLINE, REGION};

const MAX_CONNECTIONS: usize = 128;
const MAX_REQUESTS: usize = 262_656;

#[derive(Clone, Debug)]
pub(super) enum Behavior {
    Complete,
    IdentityMismatch(String),
    DenyAfterFirstPage(String),
    Scripted(Arc<Script>),
}

pub(super) struct Scenario {
    accounts: BTreeSet<String>,
    pages: u16,
    rows: u16,
    behavior: Behavior,
    requests: Mutex<Vec<Request>>,
    regions: Vec<String>,
    probe_plan: Option<super::catalog::ProbePlan>,
    delay: std::time::Duration,
    payload: String,
    active: std::sync::atomic::AtomicUsize,
    connections: std::sync::atomic::AtomicUsize,
    peak_active: std::sync::atomic::AtomicUsize,
}

#[derive(Clone, Debug)]
pub(super) struct Request {
    pub(super) account: String,
    pub(super) region: String,
    pub(super) service: String,
    pub(super) operation: String,
    pub(super) connection_id: usize,
    pub(super) page: Option<u16>,
    pub(super) root: Option<u16>,
    pub(super) received: Instant,
    pub(super) reply_ready: Option<Instant>,
}

impl Scenario {
    pub(super) fn new(
        accounts: &[String],
        pages: u16,
        rows: u16,
        behavior: Behavior,
    ) -> Result<Self> {
        ensure!((1..=128).contains(&accounts.len()), "fixture account bound");
        ensure!((2..=16).contains(&pages), "fixture page bound");
        ensure!((1..=256).contains(&rows), "fixture row bound");
        Ok(Self {
            accounts: accounts.iter().cloned().collect(),
            pages,
            rows,
            behavior,
            requests: Mutex::new(Vec::new()),
            regions: vec![REGION.to_owned()],
            probe_plan: None,
            delay: std::time::Duration::ZERO,
            payload: String::new(),
            active: std::sync::atomic::AtomicUsize::new(0),
            connections: std::sync::atomic::AtomicUsize::new(0),
            peak_active: std::sync::atomic::AtomicUsize::new(0),
        })
    }

    pub(super) fn probe(mut self, roots: u16, delay_ms: u16, payload_bytes: u16) -> Result<Self> {
        ensure!(
            (1..=64).contains(&roots) && delay_ms <= 250,
            "probe root/delay bound"
        );
        let plan = super::catalog::probe_plan(roots)?;
        let per_account = usize::from(roots)
            .checked_mul(usize::from(self.pages))
            .and_then(|value| value.checked_add(2))
            .context("probe request budget overflow")?;
        let requests = self
            .accounts
            .len()
            .checked_mul(per_account)
            .and_then(|value| value.checked_mul(2))
            .context("probe request budget overflow")?;
        ensure!(requests <= MAX_REQUESTS, "probe exceeds request log budget");
        self.regions = plan.regions.clone();
        self.probe_plan = Some(plan);
        self.delay = std::time::Duration::from_millis(u64::from(delay_ms));
        ensure!(payload_bytes <= 2048, "probe payload bound");
        self.payload = (0..payload_bytes)
            .map(|index| {
                let code = u32::from(b'a')
                    .checked_add(u32::from(index % 26))
                    .context("probe payload code point overflow")?;
                char::from_u32(code).context("probe payload code point invalid")
            })
            .collect::<Result<String>>()?;
        Ok(self)
    }
    fn root_index(&self, operation: &str, region: &str) -> Option<u16> {
        match &self.probe_plan {
            Some(plan) => plan.root_index(operation, region),
            None => match operation {
                "DescribeInstances" => Some(0),
                "ListBuckets" => Some(1),
                _ => None,
            },
        }
    }

    pub(super) fn peak_active(&self) -> usize {
        self.peak_active.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub(super) fn requests(&self) -> Result<Vec<Request>> {
        self.requests_from(0)
    }

    pub(super) fn requests_from(&self, offset: usize) -> Result<Vec<Request>> {
        let requests = self
            .requests
            .lock()
            .map_err(|_| anyhow::anyhow!("request log poisoned"))?;
        Ok(requests
            .get(offset..)
            .context("fixture request log offset")?
            .to_vec())
    }

    fn record(&self, request: Request) -> Result<()> {
        let mut requests = self
            .requests
            .lock()
            .map_err(|_| anyhow::anyhow!("request log poisoned"))?;
        ensure!(
            requests.len() < MAX_REQUESTS,
            "fixture request budget exhausted"
        );
        requests.push(request);
        Ok(())
    }
}

pub(super) struct Peer {
    pub(super) endpoint: String,
    pub(super) ca: PathBuf,
    pub(super) scenario: Arc<Scenario>,
    cancel: CancellationToken,
    task: Option<JoinHandle<Result<()>>>,
}

impl Peer {
    pub(super) async fn start(directory: &Path, scenario: Scenario) -> Result<Self> {
        let (acceptor, ca) = tls_acceptor(directory)?;
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
        let endpoint = format!("https://{}", listener.local_addr()?);
        let cancel = CancellationToken::new();
        let scenario = Arc::new(scenario);
        let task = tokio::spawn(serve(
            listener,
            acceptor,
            Arc::clone(&scenario),
            cancel.clone(),
        ));
        Ok(Self {
            endpoint,
            ca,
            scenario,
            cancel,
            task: Some(task),
        })
    }

    pub(super) async fn stop(mut self) -> Result<()> {
        self.cancel.cancel();
        let mut task = self.task.take().context("TLS peer task missing")?;
        match tokio::time::timeout(DEADLINE, &mut task).await {
            Ok(result) => result?,
            Err(error) => {
                task.abort();
                let drained = task.await;
                ensure!(
                    matches!(drained, Err(ref join) if join.is_cancelled()),
                    "TLS peer failed while aborting: {drained:?}"
                );
                Err(error.into())
            }
        }
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        self.cancel.cancel();
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

async fn serve(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    scenario: Arc<Scenario>,
    cancel: CancellationToken,
) -> Result<()> {
    let mut tasks = JoinSet::new();
    let result = loop {
        tokio::select! {
            biased;
            () = cancel.cancelled() => break Ok(()),
            joined = tasks.join_next(), if !tasks.is_empty() => {
                match joined {
                    Some(Ok(Ok(()))) => {},
                    // A client may drop a pooled connection at any point.
                    Some(Ok(Err(error)))
                        if anyhow::Error::downcast_ref::<std::io::Error>(&error).is_some_and(idle_disconnect) => {}
                    Some(Ok(Err(error))) => {
                        eprintln!("fleet fixture connection failed: {error:#}");
                        break Err(error);
                    }
                    Some(Err(error)) => break Err(error.into()),
                    None => break Err(anyhow::anyhow!("connection task vanished")),
                }
            },
            accepted = listener.accept(), if tasks.len() < MAX_CONNECTIONS => {
                let (stream, _) = match accepted {
                    Ok(connection) => connection,
                    Err(error) => break Err(error.into()),
                };
                let acceptor = acceptor.clone();
                let scenario = Arc::clone(&scenario);
                let cancel = cancel.clone();
                tasks.spawn(async move {
                    tokio::select! {
                        biased;
                        () = cancel.cancelled() => Ok(()),
                        served = tokio::time::timeout(DEADLINE, connection(stream, acceptor, scenario)) => served?,
                    }
                });
            }
        }
    };
    cancel.cancel();
    let mut failure = result.err();
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok(Ok(())) => {}
            Ok(Err(error)) if failure.is_none() => failure = Some(error),
            Err(error) if failure.is_none() => failure = Some(error.into()),
            _ => {}
        }
    }
    failure.map_or(Ok(()), Err)
}

fn idle_disconnect(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::ConnectionReset
            // Windows reports a peer that closed first as WSAECONNABORTED.
            | std::io::ErrorKind::ConnectionAborted
    )
}

async fn connection(
    stream: TcpStream,
    acceptor: TlsAcceptor,
    scenario: Arc<Scenario>,
) -> Result<()> {
    use tokio::io::AsyncWriteExt;

    stream.set_nodelay(true)?;
    let mut tls = match acceptor.accept(stream).await {
        Ok(tls) => tls,
        Err(error) if idle_disconnect(&error) => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    let connection_id = scenario
        .connections
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    for _ in 0..256 {
        let Some(mut request) = protocol::read(&mut tls, &scenario, connection_id).await? else {
            return Ok(());
        };
        let flight = request.root.map(|_| InFlight::new(&scenario));
        let reply = protocol::respond(&request, &scenario)?;
        if flight.is_some() && !scenario.delay.is_zero() {
            tokio::time::sleep(scenario.delay).await;
        }
        let bytes = match reply {
            protocol::Response::Bytes(bytes) => {
                request.reply_ready = Some(Instant::now());
                scenario.record(request)?;
                bytes
            }
            protocol::Response::Blocked { gate, reply } => {
                scenario.record(request)?;
                gate.wait().await;
                let Some(bytes) = reply else {
                    return Ok(());
                };
                bytes
            }
        };
        tls.write_all(bytes.as_bytes()).await?;
        tls.flush().await?;
    }
    Ok(())
}

struct InFlight<'a>(&'a Scenario);

impl<'a> InFlight<'a> {
    fn new(scenario: &'a Scenario) -> Self {
        use std::sync::atomic::Ordering;
        let active = scenario
            .active
            .fetch_add(1, Ordering::Relaxed)
            .saturating_add(1);
        scenario.peak_active.fetch_max(active, Ordering::Relaxed);
        Self(scenario)
    }
}

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.0
            .active
            .fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

fn tls_acceptor(directory: &Path) -> Result<(TlsAcceptor, PathBuf)> {
    let mut parameters = CertificateParams::new(vec!["127.0.0.1".to_owned()])?;
    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_key = KeyPair::generate()?;
    let ca = parameters.self_signed(&ca_key)?;
    let issuer = rcgen::Issuer::from_params(&parameters, &ca_key);
    let key = KeyPair::generate()?;
    let leaf = CertificateParams::new(vec!["127.0.0.1".to_owned()])?.signed_by(&key, &issuer)?;
    let ca_path = directory.join("fleet-ca.pem");
    std::fs::write(&ca_path, ca.pem())?;
    let provider = Arc::new(tokio_rustls::rustls::crypto::aws_lc_rs::default_provider());
    let config = tokio_rustls::rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf.der().clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
        )?;
    Ok((TlsAcceptor::from(Arc::new(config)), ca_path))
}
