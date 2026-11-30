#![cfg(all(feature = "sweep", unix))]

use anyhow::{Context, Result, ensure};
use catalog_tool::{endpoints, kind_map, names, overlay, runtime_catalog, smithy};
use inventory_harness::postgres::{TestDatabase, admin_url};
use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair};
use rustls_pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use std::{
    net::Ipv4Addr,
    path::{Path, PathBuf},
    process::{Output, Stdio},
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

const MODEL: &str = r#"{"smithy":"2.0","shapes":{
"n.ctrlc#Service":{"type":"service","version":"1","operations":[{"target":"n.ctrlc#GetCallerIdentity"},{"target":"n.ctrlc#DescribeRegions"},{"target":"n.ctrlc#ListItems"}],"traits":{"aws.api#service":{"sdkId":"CtrlC","endpointPrefix":"ctrlc","arnNamespace":"ctrlc"},"aws.auth#sigv4":{"name":"ctrlc"},"aws.protocols#restJson1":{}}},
"n.ctrlc#GetCallerIdentity":{"type":"operation","output":{"target":"n.ctrlc#IdentityOutput"},"traits":{"smithy.api#http":{"method":"GET","uri":"/identity"}}},
"n.ctrlc#IdentityOutput":{"type":"structure","members":{"Account":{"target":"smithy.api#String"}}},
"n.ctrlc#DescribeRegions":{"type":"operation","output":{"target":"n.ctrlc#RegionsOutput"},"traits":{"smithy.api#http":{"method":"GET","uri":"/regions"}}},
"n.ctrlc#RegionsOutput":{"type":"structure","members":{"Regions":{"target":"n.ctrlc#RegionList"}}},
"n.ctrlc#RegionList":{"type":"list","member":{"target":"n.ctrlc#Region"}},
"n.ctrlc#Region":{"type":"structure","members":{"RegionName":{"target":"smithy.api#String"}}},
"n.ctrlc#ListItems":{"type":"operation","output":{"target":"n.ctrlc#ListOutput"},"traits":{"smithy.api#http":{"method":"GET","uri":"/items"}}},
"n.ctrlc#ListOutput":{"type":"structure","members":{"Items":{"target":"n.ctrlc#Items"}}},
"n.ctrlc#Items":{"type":"list","member":{"target":"smithy.api#String"}}
}}"#;

fn fixture_policy() -> Result<overlay::ServiceOverlay> {
    let plan = |scope, items, identity| -> Result<overlay::OperationOverlay> {
        let mut plan = overlay::OperationOverlay::default();
        plan.class = Some(overlay::OverlayClass::Enumerate);
        plan.scope = Some(scope);
        plan.items = Some(overlay::ItemSelector::parse(items)?);
        plan.identity = Some(overlay::Identity::Key(vec![overlay::MemberPath::selected(
            identity,
        )?]));
        plan.paginator = Some(overlay::Paginator::None);
        Ok(plan)
    };
    overlay::ServiceOverlay::new(
        "ctrlc",
        vec![
            (
                "GetCallerIdentity",
                plan(overlay::Scope::Account, "$", "Account")?,
            ),
            (
                "DescribeRegions",
                plan(overlay::Scope::Region, "Regions", "RegionName")?,
            ),
            ("ListItems", plan(overlay::Scope::Region, "Items", "$")?),
        ],
    )
    .map_err(Into::into)
}

const KINDS: kind_map::MappingSource<'static> = kind_map::MappingSource {
    version: 1,
    reviewed: "2026-11-29",
    reviewer: "Ctrl-C fixture",
    default_unmapped_reason: None,
    cfn: &[],
    relations: &[],
    parent_relations: &[],
    compound_relations: &[],
    additional_emissions: &[],
    relation_targets: &[],
    api_only: &[
        kind_map::ApiOnlyMapping {
            kind: "AWS::ApiOnly::CtrlCAccount",
            reason: "Bootstrap account",
        },
        kind_map::ApiOnlyMapping {
            kind: "AWS::ApiOnly::CtrlCRegion",
            reason: "Bootstrap region",
        },
        kind_map::ApiOnlyMapping {
            kind: "AWS::ApiOnly::CtrlCScalar",
            reason: "Scalar items",
        },
    ],
    operations: &[
        kind_map::OperationMapping {
            service: "ctrlc",
            operation: "GetCallerIdentity",
            kind: "AWS::ApiOnly::CtrlCAccount",
        },
        kind_map::OperationMapping {
            service: "ctrlc",
            operation: "DescribeRegions",
            kind: "AWS::ApiOnly::CtrlCRegion",
        },
        kind_map::OperationMapping {
            service: "ctrlc",
            operation: "ListItems",
            kind: "AWS::ApiOnly::CtrlCScalar",
        },
    ],
    bootstraps: &[
        kind_map::BootstrapMapping::AccountIdentity {
            service: "ctrlc",
            operation: "GetCallerIdentity",
            account_path: "Account",
        },
        kind_map::BootstrapMapping::RegionDiscovery {
            service: "ctrlc",
            operation: "DescribeRegions",
            regions_path: "Regions",
            region_name_path: "RegionName",
            opt_in_status_path: None,
        },
    ],
};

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
        let source = root.path().join("source");
        let models = source.join("models/ctrlc/service/2026-01-01");
        std::fs::create_dir_all(&models)?;
        std::fs::write(models.join("model.json"), MODEL)?;
        let checked = overlay::check_policies(
            &source,
            &[fixture_policy()?],
            &catalog_tool::classes::DenyList::builtin(),
        )?;
        let registry = smithy::Registry::parse("Account\nItems\nRegionName\nRegions\n")?;
        let base = smithy::build_catalog(&source, &registry, "ctrl-c-consumer-fixture")?;
        let kinds = KINDS.compile(&names::Exceptions::none())?;
        let endpoints =
            std::collections::BTreeMap::from([("ctrlc".to_owned(), verified_endpoint()?)]);
        let catalog = root.path().join("fixture.catalog");
        let bytes = runtime_catalog::augment(&base, &checked, &kinds, &endpoints)?;
        std::fs::write(&catalog, bytes)?;
        let credentials = root.path().join("credentials");
        let config = root.path().join("config");
        std::fs::write(
            &credentials,
            "[ctrlc]\naws_access_key_id=AKIACTRLCFIXTURE\naws_secret_access_key=local-only-ctrl-c-secret\n",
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

    // No `--region`: region discovery yields both scopes so two account
    // workers can each hold a distinct leased region at the same time.
    fn spawn(&self, peer: &Peer) -> Result<Child> {
        Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
            .env_clear()
            .env("HOME", self.root.path())
            .env("AWS_CONFIG_FILE", &self.config)
            .env("AWS_SHARED_CREDENTIALS_FILE", &self.credentials)
            .env("AWS_EC2_METADATA_DISABLED", "true")
            .args(["sweep", "--database"])
            .arg(self.database.url())
            .arg("--catalog")
            .arg(&self.catalog)
            .args(["--profile", "ctrlc", "--endpoint"])
            .arg(&peer.endpoint)
            .arg("--ca-bundle")
            .arg(&peer.ca)
            .args(["--concurrency", "2", "--account-execution-workers", "2"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .context("launching public sweep binary")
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
    let fixture = Fixture::create().await?;
    let (stalled, mut arrivals) = mpsc::unbounded_channel();
    let peer = Peer::start(fixture.root.path(), stalled).await?;
    let child = fixture.spawn(&peer)?;
    let pid = child.id().context("sweep CLI has no process id")?;

    for _ in 0..REGIONS.len() {
        tokio::time::timeout(DEADLINE, arrivals.recv())
            .await
            .context("second worker never reached the stalled region request")?
            .context("stalled peer stopped before both workers arrived")?;
    }
    let leased = fixture.active_leases().await?;
    ensure!(
        leased == 2,
        "both account workers must hold leases before Ctrl-C, found {leased}"
    );

    let signal = std::process::Command::new("kill")
        .args(["-INT", "--", &pid.to_string()])
        .status()
        .context("sending Ctrl-C to owned sweep CLI")?;
    ensure!(signal.success(), "could not interrupt owned sweep CLI");
    let output: Output = tokio::time::timeout(DEADLINE, child.wait_with_output())
        .await
        .context("Ctrl-C did not stop the sweep CLI before the deadline")??;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.code() == Some(1) && diagnostic.contains("API execution cancelled"),
        "Ctrl-C did not cancel parallel sweep collection: {:?}: {diagnostic}",
        output.status
    );
    ensure!(
        fixture.active_leases().await? == 0,
        "cancelled sweep left work leases active"
    );
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}

fn verified_endpoint() -> Result<endpoints::VerifiedEndpoint> {
    let url = "https://ctrlc.invalid";
    let properties =
        json!({"authSchemes":[{"name":"sigv4","signingName":"ctrlc","signingRegion":"us-east-1"}]});
    let endpoint = json!({"url":url,"properties":properties});
    let document = json!({"version":"1.0","parameters":{"Region":{"type":"string"}},"rules":[{"type":"endpoint","conditions":[],"endpoint":endpoint}]});
    let rules = endpoints::RuleSet::parse(Path::new("fixture-endpoint.json"), &document)?;
    let cases = serde_json::from_value::<Vec<endpoints::Case>>(
        json!([{"params":{"Region":"us-east-1"},"expect":{"endpoint":endpoint}}]),
    )?;
    rules
        .run_cases(&cases)?
        .verified_endpoint(Some("ctrlc"))
        .map_err(|error| anyhow::anyhow!("fixture endpoint derivation failed: {error:?}"))
}

// Serves identity and region discovery, then holds every region enumeration
// open without responding. Connections are concurrent so each account worker
// can stall in its own request while the other is still in flight.
struct Peer {
    endpoint: String,
    ca: PathBuf,
    shutdown: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<Result<()>>>,
}

impl Peer {
    async fn start(directory: &Path, stalled: mpsc::UnboundedSender<()>) -> Result<Self> {
        let (acceptor, ca) = tls_acceptor(directory)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let endpoint = format!("https://{}", listener.local_addr()?);
        let (shutdown, receiver) = oneshot::channel();
        let task = tokio::spawn(serve(listener, acceptor, stalled, receiver));
        Ok(Self {
            endpoint,
            ca,
            shutdown: Some(shutdown),
            task: Some(task),
        })
    }

    async fn stop(mut self) -> Result<()> {
        if let Some(shutdown) = self.shutdown.take() {
            let _closed = shutdown.send(());
        }
        let mut task = self.task.take().context("stalled TLS peer task missing")?;
        match tokio::time::timeout(DEADLINE, &mut task).await {
            Ok(served) => served??,
            Err(error) => {
                task.abort();
                let _ = task.await;
                return Err(error).context("stalled TLS peer did not stop");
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
    stalled: mpsc::UnboundedSender<()>,
    mut shutdown: oneshot::Receiver<()>,
) -> Result<()> {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let (stream, _) = accepted?;
                connections.spawn(serve_connection(stream, acceptor.clone(), stalled.clone()));
            }
            Some(_finished) = connections.join_next(), if !connections.is_empty() => {}
        }
    }
    connections.shutdown().await;
    Ok(())
}

async fn serve_connection(
    stream: TcpStream,
    acceptor: TlsAcceptor,
    stalled: mpsc::UnboundedSender<()>,
) -> Result<()> {
    let mut tls = acceptor.accept(stream).await?;
    let target = read_request(&mut tls).await?;
    let (path, _query) = target.split_once('?').unwrap_or((target.as_str(), ""));
    match path {
        "/identity" => respond(&mut tls, "200 OK", json!({"Account": ACCOUNT})).await,
        "/regions" => {
            let regions: Vec<_> = REGIONS
                .iter()
                .map(|region| json!({"RegionName": region}))
                .collect();
            respond(&mut tls, "200 OK", json!({"Regions": regions})).await
        }
        "/items" => {
            stalled
                .send(())
                .map_err(|_| anyhow::anyhow!("stall observer dropped"))?;
            std::future::pending::<Result<()>>().await
        }
        _ => {
            respond(
                &mut tls,
                "400 Bad Request",
                json!({"message": "unexpected request"}),
            )
            .await
        }
    }
}

async fn respond(
    tls: &mut TlsStream<TcpStream>,
    status: &str,
    body: serde_json::Value,
) -> Result<()> {
    let body = body.to_string();
    let reply = format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\nx-amzn-requestid: ctrl-c\r\n\r\n{body}",
        body.len()
    );
    tls.write_all(reply.as_bytes()).await?;
    Ok(())
}

async fn read_request(stream: &mut TlsStream<TcpStream>) -> Result<String> {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 1024];
    for _ in 0..32 {
        let read = stream.read(&mut buffer).await?;
        ensure!(read > 0, "incomplete HTTP request");
        bytes.extend_from_slice(buffer.get(..read).context("HTTP read length overflow")?);
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            let headers =
                std::str::from_utf8(bytes.get(..end).context("HTTP headers out of bounds")?)?;
            ensure!(
                headers.lines().any(|line| line
                    .to_ascii_lowercase()
                    .starts_with("authorization: aws4-hmac-sha256 ")),
                "unsigned request reached sweep fixture"
            );
            let line = headers.lines().next().context("missing request line")?;
            let target = line
                .strip_prefix("GET ")
                .and_then(|line| line.strip_suffix(" HTTP/1.1"))
                .context("expected REST-JSON GET request")?;
            return Ok(target.to_owned());
        }
    }
    anyhow::bail!("request exceeds the fixed 32-KiB header bound")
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
