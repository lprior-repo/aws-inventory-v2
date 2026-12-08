//! `mockserver synth`: serves synthesized responses for the registry operations, routed by
//! the Host header, the operation named in the request, and the SigV4 scope.
//!
//! Usage: `mockserver synth --models DIR [--listen ADDR] [--cert-out PEM] [--no-tls]
//! [--resources N] [--regions-count K] [--latency-ms B] [--jitter-ms J] [--throttle P]
//! [--deny svc:Op]... [--disabled-region R]... [--seed S] [--threads T] [--stats]
//! [--accept-delay-ms D] [--throttle-model aws] [--throttle-bucket svc[:op]=C/R]...`.
//!
//! The first stdout line is `listening ADDR`. `GET /__expected` returns the rows a sweep must
//! load, `GET /__stats` the request counters. `--expected-out FILE` writes the same expectation
//! to a file at startup.

use crate::cache::{Cache, Key};
use crate::catalog::{
    ACCOUNT, Catalog, GLOBAL_REGION, Op, Page, Scope, page_count, page_of, page_size,
};
use crate::faults::{FaultConfig, Faults, Stats};
use crate::reply::{Encoding, Reply, Wire, error, region_items, request_id};
use crate::request::{self, Head, MAX_BODY, check_sigv4, parse_host};
use crate::shard::{self, NameKind};
use crate::throttle::Throttles;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use synth::{Protocol, SynthParams, parse_token};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

/// Parsed command line.
#[derive(Debug)]
pub struct Config {
    pub models: PathBuf,
    pub listen: String,
    pub cert_out: Option<PathBuf>,
    pub tls: bool,
    pub resources: u64,
    pub regions: usize,
    pub faults: FaultConfig,
    pub seed: u64,
    pub threads: usize,
    pub stats: bool,
    /// Write the expected rows (`/__expected`) to this file at startup.
    pub expected_out: Option<PathBuf>,
    /// Build every page of the configured scale before the listener starts.
    pub warm: bool,
    /// Cap every page at this many items.
    pub page_cap: Option<u64>,
    /// Which responses are chunked.
    pub chunked: ChunkMode,
    /// Gzip responses for clients that accept it.
    pub gzip: bool,
    /// Chains per sharded scope the sweep uses (`--shards`), for `--deny-shard`.
    pub shards: usize,
    /// Shards to refuse: (service prefix, operation, shard index).
    pub deny_shards: Vec<(String, String, usize)>,
    /// A region with fixed counts for some operations (`--hot-region`, `--hot-items`).
    pub hot: Option<crate::catalog::Hot>,
    /// The first log group and parameter of each scope are named exactly like an expanded
    /// prefix of the name tree (`/aws/lambda/`, `/app/`), so a sharded sweep must find them.
    pub exact_names: bool,
    /// Log groups come back in generation order, not sorted by name (`--unsorted-log-groups`).
    pub unsorted_log_groups: bool,
    /// Log group prefixes match case-insensitively (`--ci-prefix`).
    pub ci_prefix: bool,
    /// Delay before each new connection is served: stands for the TLS handshake round trips
    /// (`--accept-delay-ms`). The kernel completes the TCP handshake, so this is the TLS part.
    pub accept_delay_ms: u64,
    /// `--throttle-model aws`: token buckets with the published AWS limits.
    pub throttle_aws: bool,
    /// `--throttle-bucket svc[:op]=C/R` overrides, in the order given.
    pub throttle_buckets: Vec<String>,
}

/// Largest page count a request may produce (the synthesizer's own cap).
const MAX_PAGES: u64 = 10_000;

/// Parses the arguments after `synth`.
pub fn parse_args(args: &[String]) -> Result<Config, String> {
    let mut cfg = Config {
        models: PathBuf::new(),
        listen: "127.0.0.1:0".into(),
        cert_out: None,
        tls: true,
        resources: 10_000,
        regions: 17,
        faults: FaultConfig::default(),
        seed: 1,
        threads: 2,
        stats: false,
        expected_out: None,
        warm: false,
        page_cap: None,
        chunked: ChunkMode::Real,
        gzip: true,
        shards: 16,
        deny_shards: Vec::new(),
        hot: None,
        exact_names: false,
        unsorted_log_groups: false,
        ci_prefix: false,
        accept_delay_ms: 0,
        throttle_aws: false,
        throttle_buckets: Vec::new(),
    };
    let mut have_models = false;
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut value = |name: &str| -> Result<String, String> {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        let num = |text: String, name: &str| -> Result<u64, String> {
            text.parse()
                .map_err(|_| format!("{name} must be a whole number"))
        };
        match flag.as_str() {
            "--models" => {
                cfg.models = value("--models")?.into();
                have_models = true;
            }
            "--listen" => cfg.listen = value("--listen")?,
            "--cert-out" => cfg.cert_out = Some(value("--cert-out")?.into()),
            "--no-tls" => cfg.tls = false,
            "--resources" => cfg.resources = num(value("--resources")?, "--resources")?,
            "--regions-count" => {
                cfg.regions = num(value("--regions-count")?, "--regions-count")? as usize
            }
            "--latency-ms" => cfg.faults.latency_ms = num(value("--latency-ms")?, "--latency-ms")?,
            "--jitter-ms" => cfg.faults.jitter_ms = num(value("--jitter-ms")?, "--jitter-ms")?,
            "--throttle" => {
                cfg.faults.throttle = value("--throttle")?
                    .parse()
                    .map_err(|_| "--throttle must be a number between 0 and 1".to_owned())?
            }
            "--deny" => cfg.faults.deny.push(value("--deny")?),
            "--disabled-region" => cfg.faults.disabled.push(value("--disabled-region")?),
            "--seed" => cfg.seed = num(value("--seed")?, "--seed")?,
            "--threads" => cfg.threads = num(value("--threads")?, "--threads")?.max(1) as usize,
            "--stats" => cfg.stats = true,
            "--accept-delay-ms" => {
                cfg.accept_delay_ms = num(value("--accept-delay-ms")?, "--accept-delay-ms")?
            }
            "--throttle-model" => {
                cfg.throttle_aws = match value("--throttle-model")?.as_str() {
                    "aws" => true,
                    other => return Err(format!("--throttle-model must be aws, not {other}")),
                }
            }
            "--throttle-bucket" => cfg.throttle_buckets.push(value("--throttle-bucket")?),
            "--expected-out" => cfg.expected_out = Some(value("--expected-out")?.into()),
            "--warm" => cfg.warm = true,
            "--chunked" => cfg.chunked = ChunkMode::parse(&value("--chunked")?)?,
            "--gzip" => cfg.gzip = true,
            "--shards" => cfg.shards = num(value("--shards")?, "--shards")? as usize,
            "--hot-region" => {
                let region = num(value("--hot-region")?, "--hot-region")? as usize;
                hot_mut(&mut cfg).region = region;
            }
            "--hot-items" => {
                let items = parse_hot_items(&value("--hot-items")?)?;
                hot_mut(&mut cfg).items = items;
            }
            "--deny-shard" => cfg
                .deny_shards
                .push(parse_shard_deny(&value("--deny-shard")?)?),
            "--no-gzip" => cfg.gzip = false,
            "--exact-names" => cfg.exact_names = true,
            "--unsorted-log-groups" => cfg.unsorted_log_groups = true,
            "--ci-prefix" => cfg.ci_prefix = true,
            "--page-cap" => {
                let cap = num(value("--page-cap")?, "--page-cap")?;
                if cap == 0 {
                    return Err("--page-cap must be at least 1".into());
                }
                cfg.page_cap = Some(cap);
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    if !have_models {
        return Err("--models DIR is required".into());
    }
    if cfg.tls && cfg.cert_out.is_none() {
        return Err("TLS needs --cert-out PEM (or pass --no-tls)".into());
    }
    if !(2..=16).contains(&cfg.shards) {
        return Err("--shards must be between 2 and 16".into());
    }
    Ok(cfg)
}

/// The hot region of the config, created on first use (region 0, no items).
fn hot_mut(cfg: &mut Config) -> &mut crate::catalog::Hot {
    cfg.hot.get_or_insert(crate::catalog::Hot {
        region: 0,
        items: Vec::new(),
    })
}

/// `Op=N,Op=N` for `--hot-items`: operation names and their item counts in the hot region.
fn parse_hot_items(text: &str) -> Result<Vec<(String, u64)>, String> {
    text.split(',')
        .map(|pair| {
            let (name, count) = pair.split_once('=').ok_or("--hot-items takes Op=N,Op=N")?;
            let count = count
                .parse::<u64>()
                .map_err(|_| format!("--hot-items: {count} is not a count"))?;
            Ok((name.to_owned(), count))
        })
        .collect()
}

/// `svc:Op:k` for `--deny-shard`: the shard index `k` of operation `Op` on service `svc`.
fn parse_shard_deny(text: &str) -> Result<(String, String, usize), String> {
    let parts: Vec<&str> = text.split(':').collect();
    let [svc, op, k] = parts.as_slice() else {
        return Err("--deny-shard takes svc:Op:k".into());
    };
    let k = k
        .parse::<usize>()
        .map_err(|_| "--deny-shard index must be a whole number".to_owned())?;
    Ok(((*svc).to_owned(), (*op).to_owned(), k))
}

/// Everything a connection needs, shared by all of them.
struct State {
    catalog: Catalog,
    faults: Faults,
    stats: Stats,
    seed: u64,
    requests: AtomicU64,
    /// Synthesized pages, plain.
    cache: Cache<Key, Reply>,
    /// Pages as sent: per framing, memoized like `cache`.
    encoded: Cache<(Key, Encoding), Wire>,
    chunked: ChunkMode,
    gzip: bool,
    /// Responses sent chunked, and gzipped.
    framed_chunked: AtomicU64,
    framed_gzip: AtomicU64,
    shards: usize,
    deny_shards: Vec<(String, String, usize)>,
    exact_names: bool,
    unsorted_log_groups: bool,
    ci_prefix: bool,
    /// Connections accepted so far.
    accepts: AtomicU64,
    accept_delay: Duration,
    /// Token buckets that answer throttling errors (`--throttle-model`, `--throttle-bucket`).
    throttle: Throttles,
}

/// Runs the synth-driven mock until SIGINT or SIGTERM.
pub fn run(args: &[String]) -> Result<(), String> {
    let cfg = parse_args(args)?;
    let catalog = Catalog::load(
        &cfg.models,
        cfg.regions,
        cfg.resources,
        cfg.page_cap,
        cfg.hot.as_ref(),
    )?;
    let faults = Faults::new(&cfg.faults, cfg.seed)?;
    if let Some(path) = &cfg.expected_out {
        let text = catalog.expected().to_string();
        std::fs::write(path, text + "\n").map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    let acceptor = if cfg.tls {
        let path = cfg.cert_out.clone().unwrap_or_default();
        let prefixes: Vec<&str> = catalog.services.iter().map(|s| s.prefix.as_str()).collect();
        Some(tls_acceptor(&prefixes, &catalog.regions, &path)?)
    } else {
        None
    };
    let state = Arc::new(State {
        catalog,
        faults,
        stats: Stats::default(),
        seed: cfg.seed,
        requests: AtomicU64::new(0),
        cache: Cache::new(),
        encoded: Cache::new(),
        chunked: cfg.chunked,
        gzip: cfg.gzip,
        framed_chunked: AtomicU64::new(0),
        framed_gzip: AtomicU64::new(0),
        shards: cfg.shards,
        deny_shards: cfg.deny_shards.clone(),
        exact_names: cfg.exact_names,
        unsorted_log_groups: cfg.unsorted_log_groups,
        ci_prefix: cfg.ci_prefix,
        accepts: AtomicU64::new(0),
        accept_delay: Duration::from_millis(cfg.accept_delay_ms),
        throttle: Throttles::new(cfg.throttle_aws, &cfg.throttle_buckets)?,
    });
    if cfg.warm {
        let (count, took) = warm(&state, cfg.threads)?;
        eprintln!(
            "warm: {count} responses, {} MiB, in {} ms",
            state.cache.bytes(|r| r.body.len() as u64) / (1 << 20),
            took.as_millis()
        );
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(cfg.threads)
        .enable_all()
        .build()
        .map_err(|e| format!("runtime: {e}"))?;
    let print_stats = cfg.stats;
    rt.block_on(async move {
        let listener = listen(&cfg.listen).map_err(|e| format!("bind {}: {e}", cfg.listen))?;
        let local = listener.local_addr().map_err(|e| e.to_string())?;
        println!("listening {local}");
        let mut term = signal(SignalKind::terminate()).map_err(|e| e.to_string())?;
        let mut int = signal(SignalKind::interrupt()).map_err(|e| e.to_string())?;
        loop {
            tokio::select! {
                accepted = listener.accept() => match accepted {
                    Ok((sock, _)) => {
                        let _ = sock.set_nodelay(true);
                        state.accepts.fetch_add(1, Ordering::Relaxed);
                        let state = state.clone();
                        match acceptor.clone() {
                            Some(acceptor) => {
                                tokio::spawn(async move {
                                    tokio::time::sleep(state.accept_delay).await;
                                    if let Ok(tls) = acceptor.accept(sock).await {
                                        let _ = serve(tls, state).await;
                                    }
                                });
                            }
                            None => {
                                tokio::spawn(async move {
                                    tokio::time::sleep(state.accept_delay).await;
                                    let _ = serve(sock, state).await;
                                });
                            }
                        }
                    }
                    Err(_) => tokio::time::sleep(std::time::Duration::from_millis(10)).await,
                },
                _ = term.recv() => break,
                _ = int.recv() => break,
            }
        }
        if print_stats {
            eprintln!("{}", stats_with_cache(&state));
        }
        Ok(())
    })
}

/// A self-signed certificate naming every host the mock serves: each `{prefix}.{region}`
/// pair, since some prefixes have two labels (`api.ecr`) that a wildcard cannot cover, and
/// each global `{prefix}.amazonaws.com`. Writes the PEM to `path` for `--ca-file`.
fn tls_acceptor(
    prefixes: &[&str],
    regions: &[String],
    path: &PathBuf,
) -> Result<tokio_rustls::TlsAcceptor, String> {
    let mut sans = vec!["localhost".to_owned(), "127.0.0.1".to_owned()];
    for prefix in prefixes {
        sans.push(format!("{prefix}.amazonaws.com"));
        sans.extend(
            regions
                .iter()
                .map(|r| format!("{prefix}.{r}.amazonaws.com")),
        );
    }
    let ck = rcgen::generate_simple_self_signed(sans).map_err(|e| format!("certificate: {e}"))?;
    std::fs::write(path, ck.cert.pem()).map_err(|e| format!("write {}: {e}", path.display()))?;
    eprintln!("certificate PEM written to {}", path.display());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
    let mut cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| format!("tls versions: {e}"))?
    .with_no_client_auth()
    .with_single_cert(vec![ck.cert.der().clone()], key)
    .map_err(|e| format!("tls certificate: {e}"))?;
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(cfg)))
}

/// One keep-alive connection: read a request, answer it, repeat until the client closes.
async fn serve<S>(mut sock: S, state: Arc<State>) -> std::io::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut buf: Vec<u8> = Vec::with_capacity(16 * 1024);
    loop {
        let (head, head_len) = loop {
            match request::parse_head(&buf) {
                Ok(Some(parsed)) => break parsed,
                Ok(None) => {}
                Err(e) => return reject(&mut sock, Reply::plain(400, &e)).await,
            }
            if buf.len() > 64 * 1024 {
                return reject(&mut sock, Reply::plain(431, "request head too large")).await;
            }
            if sock.read_buf(&mut buf).await? == 0 {
                return Ok(());
            }
        };
        if head.chunked {
            return reject(
                &mut sock,
                Reply::plain(400, "chunked request bodies are not supported"),
            )
            .await;
        }
        if head.content_length > MAX_BODY {
            return reject(&mut sock, Reply::plain(413, "request body too large")).await;
        }
        let total = head_len + head.content_length;
        while buf.len() < total {
            if sock.read_buf(&mut buf).await? == 0 {
                return Ok(());
            }
        }
        let reply = handle(&state, &head, &buf[head_len..total]);
        if reply.chunked {
            state.framed_chunked.fetch_add(1, Ordering::Relaxed);
        }
        if reply.headers.iter().any(|(k, _)| k == "Content-Encoding") {
            state.framed_gzip.fetch_add(1, Ordering::Relaxed);
        }
        buf.drain(..total);
        if !head.target.starts_with("/__") {
            let delay = state.faults.latency();
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
        }
        sock.write_all(&reply.head(head.close)).await?;
        sock.write_all(&reply.body).await?;
        if head.close {
            return Ok(());
        }
    }
}

async fn reject<S: AsyncWrite + Unpin>(sock: &mut S, reply: Reply) -> std::io::Result<()> {
    sock.write_all(&reply.frame(true)).await
}

/// Which responses are sent chunked (`--chunked`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkMode {
    /// Every response.
    All,
    /// ec2 and s3 responses, as AWS sends them.
    Real,
    /// Never.
    None,
}

impl ChunkMode {
    fn parse(text: &str) -> Result<Self, String> {
        match text {
            "all" => Ok(Self::All),
            "real" => Ok(Self::Real),
            "none" => Ok(Self::None),
            other => Err(format!("--chunked must be all, real or none, not {other}")),
        }
    }

    /// Whether responses of endpoint `prefix` are chunked.
    pub fn applies(self, prefix: &str) -> bool {
        match self {
            Self::All => true,
            Self::Real => matches!(prefix, "ec2" | "s3"),
            Self::None => false,
        }
    }
}

/// A response for one request: a fresh one, or a shared one from the cache.
enum Answer {
    Built(Wire),
    Shared(Arc<Wire>),
}

impl std::ops::Deref for Answer {
    type Target = Wire;

    fn deref(&self) -> &Wire {
        match self {
            Answer::Built(wire) => wire,
            Answer::Shared(wire) => wire.as_ref(),
        }
    }
}

/// What routing decided: a reply built for this request, or a page that is cached.
enum Routed {
    Raw(Reply),
    Cached(Arc<Reply>, Key),
}

impl From<Reply> for Routed {
    fn from(reply: Reply) -> Self {
        Routed::Raw(reply)
    }
}

/// Answers one request: routes it, then frames the reply for this client.
fn handle(st: &State, head: &Head, body: &[u8]) -> Answer {
    let encoding = encoding_for(st, head);
    match route(st, head, body) {
        Routed::Raw(reply) => match reply.to_wire(encoding, fnv(&head.target)) {
            Ok(wire) => Answer::Built(wire),
            Err(e) => Answer::Built(plain_wire(500, &e)),
        },
        Routed::Cached(reply, key) => {
            match st.encoded.get_or_build((key, encoding), || {
                reply.to_wire(encoding, key_seed(st.seed, &key))
            }) {
                Ok(wire) => Answer::Shared(wire),
                Err(e) => Answer::Built(plain_wire(500, &e)),
            }
        }
    }
}

/// The framing for this request: gzip when the client accepts it and the server gzips, and
/// chunked when the endpoint's chunk mode says so.
fn encoding_for(st: &State, head: &Head) -> Encoding {
    let chunked = head
        .host
        .as_deref()
        .and_then(parse_host)
        .is_some_and(|ep| st.chunked.applies(&ep.prefix));
    Encoding {
        gzip: st.gzip && head.accept_gzip,
        chunked,
    }
}

/// A plain-text error that is not a protocol error (a serialization failure).
fn plain_wire(status: u16, message: &str) -> Wire {
    Wire {
        status,
        headers: vec![("Content-Type".into(), "text/plain".into())],
        body: message.as_bytes().to_vec(),
        chunked: false,
    }
}

/// Chunk seed of a cached page: fixed by the server seed and the page, so every request for
/// it gets the same framing.
fn key_seed(seed: u64, key: &Key) -> u64 {
    let scope = match key.scope {
        Scope::Global => u64::MAX,
        Scope::Region(i) => i as u64,
    };
    mix(
        mix(seed, key.op as u64),
        mix(
            scope,
            key.page.index ^ (key.page.pages << 24) ^ (key.page.items << 44),
        ),
    )
}

/// Routes one request. Pure apart from the counters: the caller applies the latency. Faults
/// are decided here, per request; only a successful page is looked up in the cache.
fn route(st: &State, head: &Head, body: &[u8]) -> Routed {
    let path = head.target.split('?').next().unwrap_or("");
    if head.method == "GET" && path == "/__stats" {
        return Reply::json(200, &stats_with_cache(st)).into();
    }
    if head.method == "GET" && path == "/__expected" {
        return Reply::json(200, &st.catalog.expected()).into();
    }
    let counter = st.requests.fetch_add(1, Ordering::Relaxed);
    let rid = request_id(counter);
    // Every other error carries the namespace (awsJson `__type`), as real services do for
    // some of them.
    let prefixed = rid.ends_with(['1', '3', '5', '7', '9', 'b', 'd', 'f']);
    let sig = match check_sigv4(head) {
        Ok(sig) => sig,
        Err(e) => {
            st.stats.unsigned.fetch_add(1, Ordering::Relaxed);
            return Reply::plain(403, &format!("mockserver: {e}")).into();
        }
    };
    let Some(ep) = head.host.as_deref().and_then(parse_host) else {
        return Reply::plain(404, "mockserver: Host is not an AWS endpoint").into();
    };
    let Some(svc) = st.catalog.service(&ep.prefix) else {
        return Reply::plain(404, "mockserver: no service for this host").into();
    };
    let model = &st.catalog.services[svc].model;
    let proto = model.protocol();
    let fail = |status: u16, code: &str, message: &str| {
        error(&ep.prefix, proto, status, code, message, &rid, prefixed)
    };
    let action = request::form_action(head, body);
    let op = match model.operation_for_request(
        &head.method,
        &head.target,
        head.x_amz_target.as_deref(),
        action.as_deref(),
    ) {
        Ok(op) => op.name.clone(),
        Err(e) => return Reply::plain(400, &format!("mockserver: {e}")).into(),
    };
    let Some(idx) = st.catalog.find(&ep.prefix, &op) else {
        return Reply::plain(400, &format!("mockserver: {op} is not a served operation")).into();
    };
    let entry = &st.catalog.ops[idx];
    st.stats.count_op(&format!("{}:{}", ep.prefix, op));

    let scope = if entry.global {
        Scope::Global
    } else {
        let Some(label) = ep.region.as_deref() else {
            return fail(
                400,
                "InvalidParameterValue",
                "a regional operation needs a regional endpoint",
            )
            .into();
        };
        match st.catalog.regions.iter().position(|r| r == label) {
            Some(i) => Scope::Region(i),
            None => return Reply::plain(404, "mockserver: region is not served").into(),
        }
    };
    let (region_label, signing_region) = match scope {
        Scope::Global => (GLOBAL_REGION, "us-east-1".to_owned()),
        Scope::Region(i) => (
            st.catalog.regions[i].as_str(),
            st.catalog.regions[i].clone(),
        ),
    };
    if sig.service != model.signing_name() || sig.region != signing_region {
        return Reply::plain(403, "mockserver: SigV4 scope does not match the endpoint").into();
    }
    if let Scope::Region(_) = scope
        && st.faults.disabled.contains(region_label)
    {
        st.stats.disabled.fetch_add(1, Ordering::Relaxed);
        let code = if proto == Protocol::Ec2Query {
            "AuthFailure"
        } else {
            "UnrecognizedClientException"
        };
        return fail(403, code, "the region is not enabled for this account").into();
    }
    if st.faults.denied(&ep.prefix, &op) {
        st.stats.denied.fetch_add(1, Ordering::Relaxed);
        let code = if proto == Protocol::RestJson1 {
            "AccessDeniedException"
        } else {
            "AccessDenied"
        };
        return fail(403, code, "injected denial").into();
    }
    let random = st.faults.throttled();
    if random || st.throttle.limited(&ep.prefix, region_label, &op, body) {
        st.stats.throttled.fetch_add(1, Ordering::Relaxed);
        st.throttle.record_throttled(&ep.prefix, region_label);
        return throttle_reply(proto, &fail).into();
    }

    if entry.shard.is_some() && matches!(scope, Scope::Region(_)) {
        if shard_denied(st, entry, body) {
            st.stats.denied.fetch_add(1, Ordering::Relaxed);
            return fail(403, "AccessDenied", "injected denial of one shard").into();
        }
        return sharded_reply(st, entry, scope, head, body);
    }
    let total = st.catalog.items(entry, scope);
    let page = match paginate(head, body, entry, total, st.catalog.page_cap) {
        Ok(page) => page,
        Err(e) => return fail(400, "InvalidParameterValue", &e).into(),
    };
    let key = Key {
        op: idx,
        scope,
        page,
    };
    match st
        .cache
        .get_or_build(key, || build_reply(&st.catalog, st.seed, idx, scope, page))
    {
        Ok(reply) => Routed::Cached(reply, key),
        Err(e) => Reply::plain(500, &e).into(),
    }
}

/// The protocol's throttling error: 429 with Retry-After for restJson1, 503 for ec2Query, a
/// 400 Throttling for the query and XML protocols, and a 400 ThrottlingException otherwise.
fn throttle_reply(proto: Protocol, fail: &dyn Fn(u16, &str, &str) -> Reply) -> Reply {
    match proto {
        Protocol::RestJson1 => {
            let mut reply = fail(429, "TooManyRequestsException", "Rate exceeded");
            reply.headers.push(("Retry-After".into(), "1".into()));
            reply
        }
        Protocol::Ec2Query => fail(503, "RequestLimitExceeded", "Request limit exceeded."),
        Protocol::AwsQuery | Protocol::RestXml => fail(400, "Throttling", "Rate exceeded"),
        _ => fail(400, "ThrottlingException", "Rate exceeded"),
    }
}

/// Whether the request's filter values are one shard that `--deny-shard` names. Only EC2
/// filters name shards the sweep numbers, so the other kinds are never denied.
fn shard_denied(st: &State, entry: &Op, body: &[u8]) -> bool {
    let Some(fastpath::shard::Shard::Filter { name, prefix }) = entry.shard else {
        return false;
    };
    let values = shard::filter_values(body, name);
    let Some(k) = shard::shard_of(&values, prefix, st.shards) else {
        return false;
    };
    let svc = st.catalog.services[entry.service].prefix.as_str();
    st.deny_shards
        .iter()
        .any(|(s, op, shard)| s == svc && *op == entry.name && *shard == k)
}

/// One page of a sharded listing. The items are every item of the scope that matches the
/// request's narrowing (all of them, without one), paged in the request's page size. Each item
/// carries the value its narrowing selects (an ID or a name), so a filtered and an unfiltered
/// list agree.
fn sharded_reply(st: &State, entry: &Op, scope: Scope, head: &Head, body: &[u8]) -> Routed {
    let service = &st.catalog.services[entry.service];
    let Some(shard) = entry.shard else {
        return Reply::plain(500, "mockserver: operation is not sharded").into();
    };
    let Scope::Region(i) = scope else {
        return Reply::plain(500, "mockserver: sharded listings are regional").into();
    };
    let region = st.catalog.regions[i].as_str();
    let base = mix(st.seed, fnv(region) ^ fnv(entry.table) ^ fnv(&entry.name));
    let total = st.catalog.items(entry, scope);
    // The item member, the value of each item, and the items the request selects.
    let (member, values, matched): (&str, Vec<String>, Vec<usize>) = match shard {
        fastpath::shard::Shard::Filter { name, prefix } => {
            let Some(member) = shard::id_member(name) else {
                return Reply::plain(500, "mockserver: no ID member for the shard filter").into();
            };
            let ids: Vec<String> = (0..total)
                .map(|g| shard::item_id(prefix, mix(base, g)))
                .collect();
            let filter = shard::filter_values(body, name);
            let matched = (0..ids.len())
                .filter(|&g| filter.is_empty() || filter.iter().any(|v| shard::glob(v, &ids[g])))
                .collect();
            (member, ids, matched)
        }
        fastpath::shard::Shard::Prefix { member, .. } => {
            let prefixes: Vec<String> = shard::json_string_member(body, member)
                .filter(|p| !p.is_empty())
                .into_iter()
                .collect();
            let names = name_items(NameKind::LogGroups, base, total, st.exact_names);
            let mut matched: Vec<usize> = (0..names.len())
                .filter(|&g| {
                    if st.ci_prefix {
                        shard::begins_with_any_ci(&prefixes, &names[g])
                    } else {
                        shard::begins_with_any(&prefixes, &names[g])
                    }
                })
                .collect();
            // DescribeLogGroups lists in ASCII order of name, unless the mock is told otherwise.
            if !st.unsorted_log_groups {
                matched.sort_by(|&a, &b| names[a].cmp(&names[b]));
            }
            ("logGroupName", names, matched)
        }
        fastpath::shard::Shard::BeginsWith { .. } => {
            let begins = shard::parameter_values(body, "BeginsWith");
            let equals = shard::parameter_values(body, "Equals");
            let names = name_items(NameKind::Parameters, base, total, st.exact_names);
            let matched = (0..names.len())
                .filter(|&g| {
                    (equals.is_empty() || equals.contains(&names[g]))
                        && shard::begins_with_any(&begins, &names[g])
                })
                .collect();
            ("Name", names, matched)
        }
    };
    let page = match paginate(head, body, entry, matched.len() as u64, st.catalog.page_cap) {
        Ok(page) => page,
        Err(e) => return Reply::plain(400, &e).into(),
    };
    let size = match page_size_of(head, body, entry, st.catalog.page_cap) {
        Ok(size) => size,
        Err(e) => return Reply::plain(400, &e).into(),
    };
    let start = (page.index * size) as usize;
    let page_values: Vec<String> = matched
        .get(start..start + page.items as usize)
        .unwrap_or_default()
        .iter()
        .map(|&g| values[g].clone())
        .collect();
    let params = SynthParams {
        items: page_values.len(),
        page: page.index as usize,
        pages: page.pages as usize,
        seed: mix(st.seed, fnv(entry.table) ^ fnv(region) ^ fnv(&entry.name)),
        items_path_override: entry.items_path,
    };
    match synth::respond_with_ids(&service.model, &entry.name, &params, member, &page_values) {
        Ok(resp) => Routed::Raw(Reply {
            status: resp.status,
            headers: resp.headers,
            body: resp.body,
        }),
        Err(e) => Reply::plain(500, &format!("mockserver: synthesis failed: {e}")).into(),
    }
}

/// The names of a scope's items, one per index, from the scope's hash `base`. With
/// `exact_names`, the first item is named exactly like an expanded prefix of the name tree.
fn name_items(kind: NameKind, base: u64, total: u64, exact_names: bool) -> Vec<String> {
    (0..total)
        .map(|g| match (g, exact_names, kind) {
            (0, true, NameKind::LogGroups) => "/aws/lambda/".to_owned(),
            (0, true, NameKind::Parameters) => "/app/".to_owned(),
            _ => shard::item_name(kind, mix(base, g)),
        })
        .collect()
}

/// Synthesizes the reply for one page of operation `idx` in `scope`. Its bytes depend only on
/// these arguments and the server's configuration, which is what makes it memoizable.
fn build_reply(
    cat: &Catalog,
    seed: u64,
    idx: usize,
    scope: Scope,
    page: Page,
) -> Result<Reply, String> {
    let entry = &cat.ops[idx];
    let service = &cat.services[entry.service];
    let region_label = match scope {
        Scope::Global => GLOBAL_REGION,
        Scope::Region(i) => cat.regions[i].as_str(),
    };
    let params = SynthParams {
        items: page.items as usize,
        page: page.index as usize,
        pages: page.pages as usize,
        seed: mix(
            seed,
            fnv(entry.table) ^ fnv(region_label) ^ fnv(&entry.name),
        ),
        items_path_override: entry.items_path,
    };
    let resp = synth::respond(&service.model, &entry.name, &params)
        .map_err(|e| format!("mockserver: synthesis failed: {e}"))?;
    let body = match (service.prefix.as_str(), entry.name.as_str()) {
        ("ec2", "DescribeRegions") => describe_regions_body(&cat.regions),
        ("sts", "GetCallerIdentity") => caller_identity_body(),
        _ => resp.body,
    };
    Ok(Reply {
        status: resp.status,
        headers: resp.headers,
        body,
    })
}

/// A whole DescribeRegions response (ec2Query), one `regionInfo` item per region.
fn describe_regions_body(regions: &[String]) -> Vec<u8> {
    format!(
        "<DescribeRegionsResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\">\
         <requestId>{}</requestId><regionInfo>{}</regionInfo></DescribeRegionsResponse>",
        request_id(0),
        region_items(regions)
    )
    .into_bytes()
}

/// A whole GetCallerIdentity response (awsQuery). Account, UserId and Arn are always present.
fn caller_identity_body() -> Vec<u8> {
    format!(
        "<GetCallerIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\">\
         <GetCallerIdentityResult><Arn>arn:aws:iam::{ACCOUNT}:user/bench</Arn>\
         <UserId>AIDABENCHEXAMPLE</UserId><Account>{ACCOUNT}</Account></GetCallerIdentityResult>\
         <ResponseMetadata><RequestId>{}</RequestId></ResponseMetadata>\
         </GetCallerIdentityResponse>",
        request_id(0)
    )
    .into_bytes()
}

/// Generates every page the configured scale can ask for, on `threads` threads, and returns
/// how many replies it stored and how long that took. Pages are built at the model's maximum
/// page size (the default for operations without one), capped by `--page-cap`. Other sizes are
/// still built on first use.
fn warm(st: &State, threads: usize) -> Result<(usize, Duration), String> {
    let started = Instant::now();
    let mut jobs: Vec<(usize, Scope, Page)> = Vec::new();
    for (idx, op) in st.catalog.ops.iter().enumerate() {
        let size = page_size(op, op.max_page.map(|m| m as u64), st.catalog.page_cap);
        for (scope, total) in st.catalog.scopes(op) {
            let pages = if op.paginated {
                page_count(total, size)
            } else {
                1
            };
            if pages > MAX_PAGES {
                return Err(format!(
                    "{}:{} needs {pages} pages at {size} items; the page cap is {MAX_PAGES}",
                    op.table, idx
                ));
            }
            jobs.extend((0..pages).map(|i| (idx, scope, page_of(total, size, i, pages))));
        }
    }
    let threads = threads.clamp(1, jobs.len().max(1));
    let chunk = jobs.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> = jobs
            .chunks(chunk)
            .map(|part| {
                scope.spawn(move || -> Result<(), String> {
                    for &(idx, scope, page) in part {
                        let key = Key {
                            op: idx,
                            scope,
                            page,
                        };
                        let plain = st.cache.get_or_build(key, || {
                            build_reply(&st.catalog, st.seed, idx, scope, page)
                        })?;
                        for encoding in warm_encodings(st, idx) {
                            st.encoded.get_or_build((key, encoding), || {
                                plain.to_wire(encoding, key_seed(st.seed, &key))
                            })?;
                        }
                    }
                    Ok(())
                })
            })
            .collect();
        for worker in workers {
            worker
                .join()
                .map_err(|_| "warm-up thread panicked".to_owned())??;
        }
        Ok::<(), String>(())
    })?;
    Ok((jobs.len(), started.elapsed()))
}

/// The framings a client can ask for from operation `idx`: plain, and gzipped when the server
/// gzips, each chunked when the endpoint's chunk mode says so.
fn warm_encodings(st: &State, idx: usize) -> Vec<Encoding> {
    let entry = &st.catalog.ops[idx];
    let chunked = st
        .chunked
        .applies(&st.catalog.services[entry.service].prefix);
    let gzips: &[bool] = if st.gzip { &[false, true] } else { &[false] };
    gzips
        .iter()
        .map(|&gzip| Encoding { gzip, chunked })
        .collect()
}

/// The request counters, with the cache counters beside them.
fn stats_with_cache(st: &State) -> serde_json::Value {
    let mut value = st.stats.snapshot();
    value["cache"] = serde_json::json!({
        "hits": st.cache.hits(),
        "misses": st.cache.misses(),
        "entries": st.cache.len(),
        "body_bytes": st.cache.bytes(|r| r.body.len() as u64),
    });
    value["framing"] = serde_json::json!({
        "chunked": st.framed_chunked.load(Ordering::Relaxed),
        "gzip": st.framed_gzip.load(Ordering::Relaxed),
    });
    value["encoded"] = serde_json::json!({
        "entries": st.encoded.len(),
        "body_bytes": st.encoded.bytes(|w| w.body.len() as u64),
    });
    value["connections"] = serde_json::json!(st.accepts.load(Ordering::Relaxed));
    value["throttle"] = st.throttle.snapshot();
    value
}

/// Page the request asks for and how many items it holds. Non-paginated operations return
/// everything at once.
fn paginate(
    head: &Head,
    body: &[u8],
    op: &Op,
    total: u64,
    cap: Option<u64>,
) -> Result<Page, String> {
    if !op.paginated {
        return Ok(Page {
            index: 0,
            pages: 1,
            items: total,
        });
    }
    let size = page_size_of(head, body, op, cap)?;
    let pages = page_count(total, size);
    if pages > MAX_PAGES {
        return Err(format!(
            "{pages} pages exceed the cap; request a larger page"
        ));
    }
    let index = match &op.token {
        None => 0,
        Some(wire) => match request::param(head, body, wire)? {
            None => 0,
            Some(token) => {
                let page = parse_token(&token)
                    .ok_or("the pagination token is not one this mock issued")?;
                if page as u64 >= pages {
                    return Err("the pagination token is past the last page".into());
                }
                page as u64
            }
        },
    };
    Ok(page_of(total, size, index, pages))
}

/// Items per page the request asks for, as the mock serves it.
fn page_size_of(head: &Head, body: &[u8], op: &Op, cap: Option<u64>) -> Result<u64, String> {
    let requested = match &op.page_size {
        Some(wire) => request::param(head, body, wire)?
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v >= 1),
        None => None,
    };
    Ok(page_size(op, requested, cap))
}

/// FNV-1a over the bytes of `s`.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

/// Mixes two words into one seed.
fn mix(a: u64, b: u64) -> u64 {
    let mut z = a ^ b.rotate_left(29) ^ 0x9E37_79B9_7F4A_7C15;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shard;
    use std::path::Path;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn arguments_parse_with_defaults_and_repeats() {
        let cfg = parse_args(&args(&[
            "--models",
            "/m",
            "--no-tls",
            "--deny",
            "ec2:DescribeVolumes",
            "--deny",
            "iam:ListRoles",
            "--disabled-region",
            "ap-south-1",
            "--latency-ms",
            "50",
            "--jitter-ms",
            "20",
            "--stats",
        ]))
        .unwrap();
        assert!(!cfg.tls);
        assert_eq!(cfg.resources, 10_000);
        assert_eq!(cfg.regions, 17);
        assert_eq!(cfg.faults.deny.len(), 2);
        assert_eq!(cfg.faults.latency_ms, 50);
        assert!(cfg.stats);
    }

    #[test]
    fn bad_arguments_are_named() {
        assert!(
            parse_args(&args(&["--no-tls"]))
                .unwrap_err()
                .contains("--models")
        );
        assert!(
            parse_args(&args(&["--models", "/m"]))
                .unwrap_err()
                .contains("--cert-out")
        );
        assert!(parse_args(&args(&["--models", "/m", "--no-tls", "--bogus"])).is_err());
        assert!(parse_args(&args(&["--models", "/m", "--no-tls", "--resources", "x"])).is_err());
    }

    /// A paginated global operation with a form token and page size, capped at 1000.
    fn list_roles() -> Op {
        Op {
            service: 0,
            name: "ListRoles".into(),
            table: "iam_list_roles",
            global: true,
            paginated: true,
            max_page: Some(1000),
            default_page: 100,
            items_path: None,
            token: Some(crate::catalog::Wire::Form("Marker".into())),
            page_size: Some(crate::catalog::Wire::Form("MaxItems".into())),
            fixed: None,
            weight: 1,
            items: Vec::new(),
            global_items: 0,
            shard: None,
        }
    }

    #[test]
    fn pages_split_items_exactly() {
        let op = list_roles();
        let head = Head::default();
        let first = paginate(&head, b"MaxItems=5000", &op, 2500, None).unwrap();
        assert_eq!(
            first,
            Page {
                index: 0,
                pages: 3,
                items: 1000
            }
        );
        let defaulted = paginate(&head, b"", &op, 2500, None).unwrap();
        assert_eq!(
            defaulted,
            Page {
                index: 0,
                pages: 25,
                items: 100
            }
        );
        let last = paginate(&head, b"MaxItems=1000&Marker=x", &op, 2500, None).unwrap_err();
        assert!(last.contains("not one this mock issued"));
        let token = synth::token_for(2);
        let body = format!("MaxItems=1000&Marker={}", percent_encode(&token));
        let page = paginate(&head, body.as_bytes(), &op, 2500, None).unwrap();
        assert_eq!(
            page,
            Page {
                index: 2,
                pages: 3,
                items: 500
            }
        );
        let empty = paginate(&head, b"", &op, 0, None).unwrap();
        assert_eq!(
            empty,
            Page {
                index: 0,
                pages: 1,
                items: 0
            }
        );
    }

    fn percent_encode(s: &str) -> String {
        s.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect()
    }

    #[test]
    fn seeds_depend_on_every_input() {
        assert_ne!(mix(1, fnv("a")), mix(1, fnv("b")));
        assert_ne!(mix(1, fnv("a")), mix(2, fnv("a")));
        assert_eq!(mix(5, fnv("x")), mix(5, fnv("x")));
    }

    #[test]
    fn page_cap_overrides_larger_requests_and_keeps_smaller_ones() {
        let op = list_roles();
        let head = Head::default();
        let capped = paginate(&head, b"MaxItems=1000", &op, 2500, Some(100)).unwrap();
        assert_eq!(
            capped,
            Page {
                index: 0,
                pages: 25,
                items: 100
            }
        );
        let smaller = paginate(&head, b"MaxItems=16", &op, 2500, Some(100)).unwrap();
        assert_eq!(
            smaller,
            Page {
                index: 0,
                pages: 157,
                items: 16
            }
        );
    }

    #[test]
    fn repeated_request_gets_identical_bytes_from_the_cache() {
        let Some(models) = std::env::var_os("FASTPATH_MODELS") else {
            eprintln!("skipped: FASTPATH_MODELS is not set");
            return;
        };
        let catalog = Catalog::load(Path::new(&models), 2, 400, Some(50), None).unwrap();
        let st = State {
            catalog,
            faults: Faults::new(&FaultConfig::default(), 1).unwrap(),
            stats: Stats::default(),
            seed: 1,
            requests: AtomicU64::new(0),
            cache: Cache::new(),
            encoded: Cache::new(),
            chunked: ChunkMode::Real,
            gzip: true,
            framed_chunked: AtomicU64::new(0),
            framed_gzip: AtomicU64::new(0),
            shards: 16,
            deny_shards: Vec::new(),
            exact_names: false,
            unsorted_log_groups: false,
            ci_prefix: false,
            accepts: AtomicU64::new(0),
            accept_delay: Duration::ZERO,
            throttle: Throttles::new(false, &[]).unwrap(),
        };
        let body = b"Action=ListRoles&Version=2010-05-08";
        let head = signed_form_head("iam.amazonaws.com", "us-east-1", "iam", body);
        let first = handle(&st, &head, body);
        let second = handle(&st, &head, body);
        assert_eq!(
            first.status,
            200,
            "{}",
            String::from_utf8_lossy(&first.body)
        );
        assert!(!first.body.is_empty());
        assert_eq!(first.head(false), second.head(false));
        assert_eq!(first.body, second.body);
        assert_eq!((st.cache.misses(), st.cache.hits()), (1, 1));
        assert_eq!((st.encoded.misses(), st.encoded.hits()), (1, 1));
    }

    /// A signed form POST for `host`, in `region` with SigV4 service `service`.
    fn signed_form_head(host: &str, region: &str, service: &str, body: &[u8]) -> Head {
        Head {
            method: "POST".into(),
            target: "/".into(),
            host: Some(host.into()),
            authorization: Some(format!(
                "AWS4-HMAC-SHA256 Credential=AKIDTEST/20250101/{region}/{service}/aws4_request, \
                 SignedHeaders=host;x-amz-date, Signature={}",
                "0".repeat(64)
            )),
            amz_date: Some("20250101T000000Z".into()),
            content_type: Some("application/x-www-form-urlencoded".into()),
            content_length: body.len(),
            ..Head::default()
        }
    }

    /// The `volumeId` of each volume in a DescribeVolumes body. Attachments carry their own
    /// `volumeId`, which is not the volume's, so attachment sets are skipped.
    fn volume_ids(body: &[u8]) -> Vec<String> {
        let text = String::from_utf8_lossy(body);
        let inside = match (text.find("<volumeSet>"), text.find("</volumeSet>")) {
            (Some(a), Some(b)) if a < b => &text[a..b],
            _ => return Vec::new(),
        };
        let mut flat = String::new();
        let mut rest = inside;
        while let Some(a) = rest.find("<attachmentSet>") {
            flat.push_str(&rest[..a]);
            match rest[a..].find("</attachmentSet>") {
                Some(b) => rest = &rest[a + b + "</attachmentSet>".len()..],
                None => {
                    rest = "";
                    break;
                }
            }
        }
        flat.push_str(rest);
        flat.match_indices("<volumeId>")
            .filter_map(|(i, tag)| {
                let value = &flat[i + tag.len()..];
                value.find("</volumeId>").map(|e| value[..e].to_owned())
            })
            .collect()
    }

    #[test]
    fn filtered_shard_listings_partition_the_unfiltered_one() {
        let Some(models) = std::env::var_os("FASTPATH_MODELS") else {
            eprintln!("skipped: FASTPATH_MODELS is not set");
            return;
        };
        let catalog = Catalog::load(Path::new(&models), 1, 400, None, None).unwrap();
        let st = State {
            catalog,
            faults: Faults::new(&FaultConfig::default(), 1).unwrap(),
            stats: Stats::default(),
            seed: 3,
            requests: AtomicU64::new(0),
            cache: Cache::new(),
            encoded: Cache::new(),
            chunked: ChunkMode::Real,
            gzip: true,
            framed_chunked: AtomicU64::new(0),
            framed_gzip: AtomicU64::new(0),
            shards: 16,
            deny_shards: Vec::new(),
            exact_names: false,
            unsorted_log_groups: false,
            ci_prefix: false,
            accepts: AtomicU64::new(0),
            accept_delay: Duration::ZERO,
            throttle: Throttles::new(false, &[]).unwrap(),
        };
        let list = |body: &str| {
            let head = signed_form_head(
                "ec2.us-east-1.amazonaws.com",
                "us-east-1",
                "ec2",
                body.as_bytes(),
            );
            let answer = handle(&st, &head, body.as_bytes());
            assert_eq!(
                answer.status,
                200,
                "{}",
                String::from_utf8_lossy(&answer.body)
            );
            volume_ids(&answer.body)
        };
        let all = list("Action=DescribeVolumes&Version=2016-11-15");
        assert!(!all.is_empty(), "the region has volumes");
        let parts = fastpath::shard::partition("vol", 16).expect("count");
        let mut union = Vec::new();
        for part in &parts {
            let mut body =
                String::from("Action=DescribeVolumes&Version=2016-11-15&Filter.1.Name=volume-id");
            for (m, value) in part.iter().enumerate() {
                body.push_str(&format!("&Filter.1.Value.{}={}", m + 1, percent(value)));
            }
            let ids = list(&body);
            for id in &ids {
                assert!(
                    part.iter().any(|v| shard::glob(v, id)),
                    "{id} is not in its shard"
                );
            }
            union.extend(ids);
        }
        union.sort();
        let mut expected = all.clone();
        expected.sort();
        assert_eq!(
            union, expected,
            "the shards list exactly the unfiltered volumes"
        );
        assert_eq!(
            st.cache.misses() + st.cache.hits(),
            0,
            "sharded replies are not memoized"
        );
    }

    fn percent(s: &str) -> String {
        s.bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                    char::from(b).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect()
    }

    /// Test one Region without fault injection or real transport.
    fn audit_state(models: &Path, resources: u64) -> State {
        State {
            catalog: Catalog::load(models, 1, resources, None, None).expect("catalog"),
            faults: Faults::new(&FaultConfig::default(), 1).expect("faults"),
            stats: Stats::default(),
            seed: 3,
            requests: AtomicU64::new(0),
            cache: Cache::new(),
            encoded: Cache::new(),
            chunked: ChunkMode::None,
            gzip: false,
            framed_chunked: AtomicU64::new(0),
            framed_gzip: AtomicU64::new(0),
            shards: 16,
            deny_shards: Vec::new(),
            exact_names: false,
            unsorted_log_groups: false,
            ci_prefix: false,
            accepts: AtomicU64::new(0),
            accept_delay: Duration::ZERO,
            throttle: Throttles::new(false, &[]).expect("throttles"),
        }
    }

    fn xml_values<'a>(xml: &'a str, open: &str, close: &str) -> impl Iterator<Item = &'a str> {
        xml.split(open)
            .skip(1)
            .filter_map(move |tail| tail.split_once(close).map(|(value, _)| value))
    }

    fn route_table_ids(st: &State, request: &str) -> Vec<String> {
        let mut ids = Vec::new();
        let mut form = request.to_owned();
        // The fixture fits comfortably within this many pages even without a filter.
        for _ in 0..16 {
            let head = signed_form_head(
                "ec2.us-east-1.amazonaws.com",
                "us-east-1",
                "ec2",
                form.as_bytes(),
            );
            let answer = handle(st, &head, form.as_bytes());
            let text = std::str::from_utf8(&answer.body).expect("XML body");
            assert_eq!(answer.status, 200, "{text}");
            // Associations also carry a routeTableId but are not themselves listed rows.
            let rows = text
                .split("<associationSet>")
                .enumerate()
                .filter_map(|(i, part)| {
                    if i == 0 {
                        Some(part)
                    } else {
                        part.split_once("</associationSet>").map(|(_, after)| after)
                    }
                });
            ids.extend(
                rows.flat_map(|row| xml_values(row, "<routeTableId>", "</routeTableId>"))
                    .map(str::to_owned),
            );
            let Some(token) = xml_values(text, "<nextToken>", "</nextToken>").next() else {
                return ids;
            };
            let mut decoded = Vec::new();
            fastpath::xml::unescape_into(token.as_bytes(), &mut decoded).expect("XML token");
            let token = std::str::from_utf8(&decoded).expect("UTF-8 token");
            form = format!("{request}&NextToken={}", percent(token));
        }
        panic!("route-table listing did not terminate");
    }

    #[test]
    fn filtered_route_table_listings_partition_the_unfiltered_one() {
        use std::fmt::Write as _;

        let Some(models) = std::env::var_os("FASTPATH_MODELS") else {
            eprintln!("skipped: FASTPATH_MODELS is not set");
            return;
        };
        let st = audit_state(Path::new(&models), 15_000);
        let base = "Action=DescribeRouteTables&Version=2016-11-15&MaxResults=100";
        let mut all = route_table_ids(&st, base);
        assert!(all.len() > 100, "the whole listing needs multiple pages");
        all.sort_unstable();
        assert!(all.windows(2).all(|pair| pair[0] != pair[1]));
        let mut union = Vec::new();
        for part in fastpath::shard::partition("rtb", 16).expect("partition") {
            let mut form = format!("{base}&Filter.1.Name=route-table-id");
            for (i, value) in part.iter().enumerate() {
                write!(form, "&Filter.1.Value.{}={}", i + 1, percent(value)).expect("form");
            }
            let ids = route_table_ids(&st, &form);
            assert!(ids.iter().all(|id| part.iter().any(|p| shard::glob(p, id))));
            union.extend(ids);
        }
        union.sort_unstable();
        assert_eq!(union, all, "shards must list each route table exactly once");
    }

    fn lambda_list_head(query: &str) -> Head {
        Head {
            method: "GET".into(),
            target: format!("/2015-03-31/functions?{query}"),
            ..signed_form_head("lambda.us-east-1.amazonaws.com", "us-east-1", "lambda", b"")
        }
    }

    #[test]
    fn lambda_functions_are_served_at_most_fifty_per_page() {
        let Some(models) = std::env::var_os("FASTPATH_MODELS") else {
            eprintln!("skipped: FASTPATH_MODELS is not set");
            return;
        };
        let st = audit_state(Path::new(&models), 3_000);
        let total = st.catalog.expected()["lambda_list_functions"]["us-east-1"]
            .as_u64()
            .expect("expected Lambda rows");
        assert!(total > 100, "the fixture needs more than two Lambda pages");
        let pages = total.div_ceil(50);
        let mut listed = 0;
        let mut query = "MaxItems=10000".to_owned();
        for i in 0..pages {
            let answer = handle(&st, &lambda_list_head(&query), b"");
            assert_eq!(
                answer.status,
                200,
                "{}",
                String::from_utf8_lossy(&answer.body)
            );
            let value: serde_json::Value = serde_json::from_slice(&answer.body).expect("JSON");
            let functions = value["Functions"].as_array().expect("Functions list");
            assert_eq!(functions.len() as u64, (total - listed).min(50));
            listed += functions.len() as u64;
            let marker = value["NextMarker"].as_str();
            if i + 1 < pages {
                query = format!(
                    "MaxItems=10000&Marker={}",
                    percent(marker.expect("next page"))
                );
            } else {
                assert_eq!(marker, None, "last page has no continuation");
            }
        }
        assert_eq!(
            listed, total,
            "pagination preserves the advertised row count"
        );
    }

    #[test]
    fn identity_and_region_bodies_are_whole() {
        let identity = String::from_utf8(caller_identity_body()).unwrap();
        for element in ["<Arn>", "<UserId>", "<Account>123456789012</Account>"] {
            assert!(identity.contains(element), "{element} in {identity}");
        }
        let regions = String::from_utf8(describe_regions_body(&["us-east-1".to_owned()])).unwrap();
        assert!(regions.contains("<regionInfo><item><regionName>us-east-1</regionName>"));
        assert!(regions.ends_with("</DescribeRegionsResponse>"));
    }
}

/// Bind with a deep accept queue: a sweep opens hundreds of connections at once,
/// and an overflowing queue makes the kernel drop SYNs (1 s client retransmit).
fn listen(addr: &str) -> std::io::Result<TcpListener> {
    use std::net::ToSocketAddrs;
    let addr = addr
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| std::io::Error::other("no address"))?;
    let socket = if addr.is_ipv4() {
        tokio::net::TcpSocket::new_v4()?
    } else {
        tokio::net::TcpSocket::new_v6()?
    };
    socket.set_reuseaddr(true)?;
    socket.bind(addr)?;
    socket.listen(4096)
}
