#![cfg(all(feature = "sweep", unix))]

mod startup;

use anyhow::{Context, Result, ensure};
use inventory_harness::postgres::{TestDatabase, admin_url};
use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair};
use rustls_pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use sqlx::postgres::PgPoolOptions;
use std::{
    net::Ipv4Addr,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    process::{Child, Command},
    sync::{mpsc, oneshot},
    task::{JoinHandle, JoinSet},
};
use tokio_rustls::{TlsAcceptor, server::TlsStream};

const DEADLINE: Duration = Duration::from_secs(20);
const ACCOUNT: &str = "123456789012";
const REGIONS: [&str; 2] = ["us-east-1", "us-west-2"];

struct Fixture {
    root: tempfile::TempDir,
    catalog: PathBuf,
    credentials: PathBuf,
    config: PathBuf,
    database: TestDatabase,
}

impl Fixture {
    async fn create() -> Result<Self> {
        let root = tempfile::tempdir()?;
        let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/aws-api.catalog");
        ensure!(
            catalog.is_file(),
            "missing {}; run `inventory-harness catalog bootstrap --root .` (see README.md Build) before running this ignored Ctrl-C test",
            catalog.display()
        );
        let credentials = root.path().join("credentials");
        let config = root.path().join("config");
        std::fs::write(
            &credentials,
            "[ctrlc]\naws_access_key_id=AKIACTRLCTESTONLY\naws_secret_access_key=local-only-ctrl-c-secret\n",
        )?;
        std::fs::write(&config, "[profile ctrlc]\nregion=us-east-1\n")?;
        let database = TestDatabase::create(&admin_url()?).await?;
        Ok(Self {
            root,
            catalog,
            credentials,
            config,
            database,
        })
    }

    // Omitting --region exercises discovery of both regional scopes.
    fn spawn(&self, peer: &Peer, resume: bool) -> Result<Child> {
        self.spawn_with(peer, if resume { &["--resume"] } else { &[] })
    }

    fn spawn_with(&self, peer: &Peer, args: &[&str]) -> Result<Child> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aws-inventory"));
        command
            .env_clear()
            .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
            .env("HOME", self.root.path())
            .env("AWS_CONFIG_FILE", &self.config)
            .env("AWS_SHARED_CREDENTIALS_FILE", &self.credentials)
            .env("AWS_EC2_METADATA_DISABLED", "true")
            .args(["sweep", "--database"])
            .arg(self.database.url())
            .arg("--catalog")
            .arg(&self.catalog)
            .args([
                "--service",
                "sts:GetCallerIdentity",
                "--service",
                "ec2:DescribeRegions",
                "--service",
                "ec2:DescribeInstances",
            ])
            .args(["--profile", "ctrlc", "--endpoint"])
            .arg(&peer.endpoint)
            .arg("--ca-bundle")
            .arg(&peer.ca)
            .args(["--account-execution-workers", "2"]);
        command
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .context("launching public sweep binary")
    }

    async fn pending_work_and_instance_records(&self) -> Result<(i64, i64, i64)> {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(self.database.url())
            .await?;
        let state = sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM inventory.work_queue WHERE state=0), \
             (SELECT COUNT(*) FROM inventory.work_queue WHERE state=1), \
             (SELECT COUNT(*) FROM inventory.resources WHERE kind='AWS::EC2::Instance')",
        )
        .fetch_one(&pool)
        .await?;
        pool.close().await;
        Ok(state)
    }

    async fn active_leases(&self) -> Result<i64> {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect(self.database.url())
            .await?;
        let count = sqlx::query_scalar("SELECT COUNT(*) FROM inventory.work_queue WHERE state=1")
            .fetch_one(&pool)
            .await?;
        pool.close().await;
        Ok(count)
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn ctrl_c_cancels_parallel_collection_and_releases_leases() -> Result<()> {
    signal_cancels_collection("-INT").await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn sigterm_cancels_parallel_collection_and_releases_leases() -> Result<()> {
    signal_cancels_collection("-TERM").await
}

async fn signal_cancels_collection(signal: &str) -> Result<()> {
    let fixture = Fixture::create().await?;
    let (stalled, mut arrivals) = mpsc::channel(2);
    let peer = Peer::start(fixture.root.path(), stalled, PeerBehavior::Stall).await?;
    let child = fixture.spawn(&peer, false)?;
    let pid = child.id().context("sweep CLI has no process id")?;
    assert_stalled_regions(&mut arrivals).await?;
    ensure!(
        fixture.active_leases().await? == 2,
        "both regional workers must hold leases before {signal}"
    );
    interrupt_and_assert(child, pid, signal).await?;
    assert_cancelled_queue(&fixture).await?;
    peer.stop().await?;
    assert_resume_completes(&fixture).await?;
    fixture.database.finish().await.map_err(Into::into)
}

async fn assert_stalled_regions(arrivals: &mut mpsc::Receiver<String>) -> Result<()> {
    let first = tokio::time::timeout(DEADLINE, arrivals.recv())
        .await
        .context("first worker never reached DescribeInstances")?
        .context("peer stopped before the first regional request")?;
    let second = tokio::time::timeout(DEADLINE, arrivals.recv())
        .await
        .context("second worker never reached DescribeInstances")?
        .context("peer stopped before the second regional request")?;
    ensure!(
        REGIONS.contains(&first.as_str()) && REGIONS.contains(&second.as_str()) && first != second,
        "stalled calls did not cover both discovered regions: {first}, {second}"
    );
    Ok(())
}

async fn interrupt_and_assert(child: Child, pid: u32, signal: &str) -> Result<()> {
    let sent = std::process::Command::new("kill")
        .args([signal, "--", &pid.to_string()])
        .status()
        .with_context(|| format!("sending {signal} to owned sweep CLI"))?;
    ensure!(sent.success(), "could not interrupt owned sweep CLI");
    let output = tokio::time::timeout(DEADLINE, child.wait_with_output())
        .await
        .with_context(|| format!("{signal} did not stop the sweep CLI before the deadline"))??;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.code() == Some(1) && diagnostic.contains("API execution cancelled"),
        "{signal} did not cancel collection: {:?}: {diagnostic}",
        output.status
    );
    Ok(())
}

async fn assert_cancelled_queue(fixture: &Fixture) -> Result<()> {
    let (pending, leases, instance_records) = fixture.pending_work_and_instance_records().await?;
    ensure!(
        pending >= 2 && leases == 0 && instance_records == 0,
        "cancellation must release leases, preserve resumable work, and commit no EC2 instances; found pending={pending}, leases={leases}, instances={instance_records}"
    );
    Ok(())
}

async fn assert_resume_completes(fixture: &Fixture) -> Result<()> {
    let (resume_stalled, mut resume_arrivals) = mpsc::channel(8);
    let peer = Peer::start(fixture.root.path(), resume_stalled, PeerBehavior::Respond).await?;
    let resumed = fixture.spawn(&peer, true)?;
    let output = tokio::time::timeout(DEADLINE, resumed.wait_with_output())
        .await
        .context("resumed sweep did not finish before the deadline")??;
    ensure!(
        output.status.success(),
        "resumed sweep failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (pending, leases, instance_records) = fixture.pending_work_and_instance_records().await?;
    ensure!(
        pending == 0 && leases == 0 && instance_records == 0,
        "resume did not settle pending work without orphaned leases or writes; found pending={pending}, leases={leases}, instances={instance_records}"
    );
    peer.stop().await?;
    startup::ensure_resume_order(&mut resume_arrivals).await
}

// Speaks production STS/EC2 Query over TLS; modes can hold discovery replies or
// regional DescribeInstances requests at deterministic synchronization points.
struct Peer {
    endpoint: String,
    ca: PathBuf,
    shutdown: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<Result<()>>>,
    readiness_gate: Option<Arc<tokio::sync::Semaphore>>,
}

#[derive(Clone, Copy)]
enum PeerBehavior {
    Observe,
    SlowHandshake,
    BlockedReadiness,
    Stall,
    Respond,
}

impl Peer {
    async fn start(
        directory: &Path,
        stalled: mpsc::Sender<String>,
        behavior: PeerBehavior,
    ) -> Result<Self> {
        let (acceptor, ca) = tls_acceptor(directory)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let endpoint = format!("https://{}", listener.local_addr()?);
        let (shutdown, receiver) = oneshot::channel();
        let readiness_barrier = matches!(behavior, PeerBehavior::BlockedReadiness)
            .then(|| Arc::new(tokio::sync::Barrier::new(2)));
        let readiness_gate = matches!(behavior, PeerBehavior::BlockedReadiness)
            .then(|| Arc::new(tokio::sync::Semaphore::new(0)));
        let task = tokio::spawn(serve(
            listener,
            acceptor,
            stalled,
            behavior,
            readiness_barrier,
            readiness_gate.clone(),
            receiver,
        ));
        Ok(Self {
            endpoint,
            ca,
            shutdown: Some(shutdown),
            task: Some(task),
            readiness_gate,
        })
    }

    fn release_readiness(&self) -> Result<()> {
        self.readiness_gate
            .as_ref()
            .context("peer has no blocked-readiness gate")?
            .add_permits(2);
        Ok(())
    }

    async fn stop(mut self) -> Result<()> {
        if let Some(shutdown) = self.shutdown.take() {
            let _closed = shutdown.send(());
        }
        let mut task = self.task.take().context("fixture peer task missing")?;
        match tokio::time::timeout(DEADLINE, &mut task).await {
            Ok(served) => served??,
            Err(error) => {
                task.abort();
                match task.await {
                    Ok(served) => served.context("fixture peer failed while stopping")?,
                    Err(join) if join.is_cancelled() => {}
                    Err(join) => return Err(join).context("joining aborted fixture peer"),
                }
                return Err(error).context("fixture peer did not stop");
            }
        }
        Ok(())
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

async fn serve(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    stalled: mpsc::Sender<String>,
    behavior: PeerBehavior,
    readiness_barrier: Option<Arc<tokio::sync::Barrier>>,
    readiness_gate: Option<Arc<tokio::sync::Semaphore>>,
    mut shutdown: oneshot::Receiver<()>,
) -> Result<()> {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept(), if connections.len() < 8 => {
                let (stream, _) = accepted?;
                connections.spawn(serve_connection(
                    stream,
                    acceptor.clone(),
                    stalled.clone(),
                    behavior,
                    readiness_barrier.clone(),
                    readiness_gate.clone(),
                ));
            }
            Some(finished) = connections.join_next(), if !connections.is_empty() => {
                finished??;
            }
        }
    }
    connections.shutdown().await;
    Ok(())
}

struct Request {
    method: String,
    target: String,
    body: String,
    authorization: String,
    content_type: String,
}

impl Request {
    fn action(&self) -> Result<&str> {
        ensure!(
            self.method == "POST" && self.target == "/",
            "AWS Query request must use POST /"
        );
        ensure!(
            self.content_type
                .starts_with("application/x-www-form-urlencoded"),
            "AWS Query request has an unexpected content type"
        );
        let action = self
            .body
            .split('&')
            .find_map(|part| part.strip_prefix("Action="))
            .context("AWS Query request omitted Action")?;
        let version = match action {
            "GetCallerIdentity" => "2011-06-15",
            "DescribeRegions" | "DescribeInstances" => "2016-11-15",
            _ => anyhow::bail!("unexpected AWS Query action {action}"),
        };
        ensure!(
            self.body
                .split('&')
                .any(|part| part.strip_prefix("Version=") == Some(version)),
            "AWS Query request used the wrong modeled API version"
        );
        Ok(action)
    }

    fn signing_scope(&self) -> Result<(&str, &str)> {
        let credential = self
            .authorization
            .split_once("Credential=")
            .map(|(_, value)| value)
            .context("SigV4 authorization omitted Credential")?
            .split(',')
            .next()
            .context("SigV4 credential scope missing")?;
        let mut fields = credential.split('/');
        let _access_key = fields.next().context("SigV4 access key missing")?;
        let _date = fields.next().context("SigV4 date missing")?;
        let region = fields.next().context("SigV4 region missing")?;
        let service = fields.next().context("SigV4 service missing")?;
        ensure!(
            fields.next() == Some("aws4_request") && fields.next().is_none(),
            "SigV4 credential scope is malformed"
        );
        ensure!(
            self.authorization.starts_with("AWS4-HMAC-SHA256 ")
                && self.authorization.contains("SignedHeaders=")
                && self.authorization.contains("Signature="),
            "AWS request is not signed with the expected SigV4 scheme"
        );
        Ok((region, service))
    }
}

async fn serve_connection(
    stream: TcpStream,
    acceptor: TlsAcceptor,
    stalled: mpsc::Sender<String>,
    behavior: PeerBehavior,
    readiness_barrier: Option<Arc<tokio::sync::Barrier>>,
    readiness_gate: Option<Arc<tokio::sync::Semaphore>>,
) -> Result<()> {
    if matches!(behavior, PeerBehavior::SlowHandshake) {
        // Start the stall only once the client has begun TLS. Each response
        // closes its socket, so both discovery and collection must reconnect.
        let mut record = [0_u8];
        ensure!(stream.peek(&mut record).await? == 1 && record == [22]);
        // Cross both the three-second setup default and Smithy's five-second
        // stall grace, while staying inside the requested ten-second window.
        tokio::time::sleep(Duration::from_millis(7_250)).await;
    }
    let mut tls = acceptor.accept(stream).await?;
    let request = read_request(&mut tls).await?;
    let action = request.action()?.to_owned();
    if matches!(
        behavior,
        PeerBehavior::Observe
            | PeerBehavior::SlowHandshake
            | PeerBehavior::BlockedReadiness
            | PeerBehavior::Respond
    ) {
        stalled
            .try_send(action.clone())
            .context("startup observer full or closed")?;
    }
    if matches!(behavior, PeerBehavior::BlockedReadiness)
        && matches!(action.as_str(), "GetCallerIdentity" | "DescribeRegions")
    {
        readiness_barrier
            .as_ref()
            .context("blocked readiness barrier missing")?
            .wait()
            .await;
        readiness_gate
            .as_ref()
            .context("blocked readiness gate missing")?
            .acquire()
            .await
            .context("blocked readiness gate closed")?
            .forget();
    }
    match action.as_str() {
        "GetCallerIdentity" => {
            ensure!(
                request.signing_scope()? == ("us-east-1", "sts"),
                "STS request used the wrong SigV4 service or region"
            );
            respond(&mut tls, &caller_identity()).await
        }
        "DescribeRegions" => {
            ensure!(
                request.signing_scope()? == ("us-east-1", "ec2"),
                "EC2 region discovery used the wrong SigV4 service or region"
            );
            respond(&mut tls, &regions_document()).await
        }
        "DescribeInstances" => {
            let (region, service) = request.signing_scope()?;
            ensure!(
                service == "ec2" && REGIONS.contains(&region),
                "EC2 regional request used an unexpected SigV4 scope"
            );
            match behavior {
                PeerBehavior::Stall => {
                    stalled
                        .send(region.to_owned())
                        .await
                        .context("stall observer dropped")?;
                    std::future::pending::<Result<()>>().await
                }
                PeerBehavior::Respond
                | PeerBehavior::Observe
                | PeerBehavior::SlowHandshake
                | PeerBehavior::BlockedReadiness => respond(&mut tls, empty_instances()).await,
            }
        }
        action => anyhow::bail!("unexpected production AWS operation {action}"),
    }
}

fn caller_identity() -> String {
    format!(
        "<GetCallerIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\"><GetCallerIdentityResult><Arn>arn:aws:iam::{ACCOUNT}:user/fixture</Arn><UserId>fixture</UserId><Account>{ACCOUNT}</Account></GetCallerIdentityResult><ResponseMetadata><RequestId>ctrl-c</RequestId></ResponseMetadata></GetCallerIdentityResponse>"
    )
}

fn regions_document() -> String {
    let regions = REGIONS
        .iter()
        .map(|region| format!("<item><regionName>{region}</regionName><endpoint>ec2.{region}.amazonaws.com</endpoint><optInStatus>opt-in-not-required</optInStatus></item>"))
        .collect::<String>();
    format!(
        "<DescribeRegionsResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>ctrl-c</requestId><regionInfo>{regions}</regionInfo></DescribeRegionsResponse>"
    )
}

fn empty_instances() -> &'static str {
    "<DescribeInstancesResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>ctrl-c</requestId><reservationSet/></DescribeInstancesResponse>"
}

async fn respond(tls: &mut TlsStream<TcpStream>, body: &str) -> Result<()> {
    let reply = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/xml\r\ncontent-length: {}\r\nconnection: close\r\nx-amzn-requestid: ctrl-c\r\n\r\n{body}",
        body.len()
    );
    tls.write_all(reply.as_bytes()).await?;
    Ok(())
}

async fn read_request(stream: &mut TlsStream<TcpStream>) -> Result<Request> {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 1024];
    for _ in 0..32 {
        let read = stream.read(&mut buffer).await?;
        ensure!(read > 0, "incomplete AWS Query request");
        bytes.extend_from_slice(buffer.get(..read).context("HTTP read length overflow")?);
        if let Some(header_end) = bytes.windows(4).position(|window| window == b"\r\n\r\n")
            && let Some(request) = parse_request(&bytes, header_end)?
        {
            return Ok(request);
        }
    }
    anyhow::bail!("AWS Query request exceeds the fixed 32-KiB bound")
}

fn parse_request(bytes: &[u8], header_end: usize) -> Result<Option<Request>> {
    let headers = std::str::from_utf8(
        bytes
            .get(..header_end)
            .context("HTTP headers out of bounds")?,
    )?;
    let content_length = header_value(headers, "content-length")?.parse::<usize>()?;
    let body_start = header_end
        .checked_add(4)
        .context("HTTP header length overflow")?;
    let request_end = body_start
        .checked_add(content_length)
        .context("HTTP body length overflow")?;
    ensure!(request_end <= 32_768, "AWS Query request exceeds 32 KiB");
    if bytes.len() < request_end {
        return Ok(None);
    }
    let request_line = headers
        .lines()
        .next()
        .context("missing HTTP request line")?;
    let mut fields = request_line.split_ascii_whitespace();
    let method = fields.next().context("HTTP method missing")?.to_owned();
    let target = fields.next().context("HTTP target missing")?.to_owned();
    ensure!(
        fields.next() == Some("HTTP/1.1") && fields.next().is_none(),
        "expected an HTTP/1.1 AWS Query request"
    );
    let authorization = header_value(headers, "authorization")?.to_owned();
    let content_type = header_value(headers, "content-type")?.to_owned();
    let body = std::str::from_utf8(
        bytes
            .get(body_start..request_end)
            .context("HTTP request body out of bounds")?,
    )?
    .to_owned();
    Ok(Some(Request {
        method,
        target,
        body,
        authorization,
        content_type,
    }))
}

fn header_value<'a>(headers: &'a str, name: &str) -> Result<&'a str> {
    headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(header, _)| header.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
        .context("required HTTP header missing")
}

fn tls_acceptor(directory: &Path) -> Result<(TlsAcceptor, PathBuf)> {
    let mut parameters = CertificateParams::new(vec!["127.0.0.1".to_owned()])?;
    parameters.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_key = KeyPair::generate()?;
    let ca = parameters.self_signed(&ca_key)?;
    let issuer = rcgen::Issuer::from_params(&parameters, &ca_key);
    let key = KeyPair::generate()?;
    let leaf = CertificateParams::new(vec!["127.0.0.1".to_owned()])?.signed_by(&key, &issuer)?;
    let ca_path = directory.join("ctrl-c-ca.pem");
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
