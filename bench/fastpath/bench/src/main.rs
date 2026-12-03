//! Head-to-head: generated PGCOPY fast path vs the official Rust SDK.
//!
//!   bench verify <addr> <outdir>
//!   bench run <fast|sdk> <views|resources> <items> <concurrency> <requests> <addr> [runtime-threads]   (0 = current-thread runtime)
//!   bench cpu <fast|sdk> <views|resources> <items> <iterations>
//!   bench uring <views|resources> <items> <concurrency> <requests> <addr>   (fast path on io_uring)
//!   bench live <tokio|uring> <views|resources|identity> <items> <connections> <pages-per-connection> [requests-per-second] [region]   (real AWS)
//!   bench sigv4

mod live;
mod rows;

use aws_sdk_resourceexplorer2::Client;
use aws_sdk_resourceexplorer2::config::{
    BehaviorVersion, Credentials, Region, StalledStreamProtectionConfig, retry::RetryConfig,
};
use fastpath::copy::CopyBuf;
use fastpath::http::Conn;
use fastpath::resource_explorer_2::{list_resources, list_views};
use fastpath::sigv4::{self, Signer};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const AKID: &str = "AKIDEXAMPLE";
const SECRET: &str = "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY";
const REGION: &str = "us-east-1";
/// Copy buffers are handed off (here: reset) once they reach this size.
const FLUSH_BYTES: usize = 128 << 10;
/// Bound on connecting and on each round trip.
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Views,
    Resources,
}

impl Op {
    fn parse(s: &str) -> Op {
        match s {
            "views" => Op::Views,
            "resources" => Op::Resources,
            _ => panic!("op must be views|resources"),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Op::Views => "ListViews",
            Op::Resources => "ListResources",
        }
    }
}

/// `host:port` (plain HTTP) or `https://host:port` (TLS, trusting $MOCK_CERT).
#[derive(Clone)]
struct Endpoint {
    addr: SocketAddr,
    tls: bool,
}

impl Endpoint {
    fn parse(s: &str) -> Endpoint {
        match s.strip_prefix("https://") {
            Some(rest) => Endpoint {
                addr: rest.parse().expect("https://ip:port"),
                tls: true,
            },
            None => Endpoint {
                addr: s.parse().expect("ip:port"),
                tls: false,
            },
        }
    }
    fn url(&self) -> String {
        format!(
            "{}://{}",
            if self.tls { "https" } else { "http" },
            self.addr
        )
    }
    fn cert_pem() -> Vec<u8> {
        std::fs::read(std::env::var("MOCK_CERT").unwrap_or_else(|_| "/tmp/mock-cert.pem".into()))
            .expect("read MOCK_CERT")
    }
    fn tls_config() -> Arc<rustls::ClientConfig> {
        let mut roots = rustls::RootCertStore::empty();
        let pem = Self::cert_pem();
        for cert in rustls::pki_types::pem::PemObject::pem_slice_iter(&pem) {
            roots.add(cert.expect("pem")).expect("root");
        }
        fastpath::http::tls_config(roots).expect("tls config")
    }
    async fn connect(&self, cfg: Option<&Arc<rustls::ClientConfig>>) -> Conn {
        match cfg {
            Some(cfg) => {
                let name = rustls::pki_types::ServerName::IpAddress(self.addr.ip().into());
                Conn::connect_tls(self.addr, name, cfg.clone(), TIMEOUT)
                    .await
                    .expect("tls connect")
            }
            None => Conn::connect(self.addr, TIMEOUT).await.expect("connect"),
        }
    }
    fn sdk(&self) -> Client {
        let http = self.tls.then(|| {
            use aws_smithy_http_client::tls;
            aws_smithy_http_client::Builder::new()
                .tls_provider(tls::Provider::Rustls(
                    tls::rustls_provider::CryptoMode::AwsLc,
                ))
                .tls_context(
                    tls::TlsContext::builder()
                        .with_trust_store(
                            tls::TrustStore::empty().with_pem_certificate(Self::cert_pem()),
                        )
                        .build()
                        .expect("tls ctx"),
                )
                .build_https()
        });
        sdk_client(Some(self.url()), http)
    }
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------- fast path

struct Fast {
    conn: Option<Conn>,
    signer: Signer,
    host: String,
    /// Sent as `x-amz-security-token` when the credentials are temporary.
    session: Option<String>,
    date: [u8; 16],
    body: Vec<u8>,
    token: Vec<u8>,
    copy: CopyBuf,
    flush: bool,
}

impl Fast {
    fn new(conn: Option<Conn>, host: String, flush: bool) -> Self {
        let creds = sigv4::Credentials {
            access_key_id: AKID.into(),
            secret_access_key: SECRET.into(),
            session_token: None,
        };
        let service = fastpath::resource_explorer_2::SIGNING_NAME;
        Self::signed(conn, host, REGION, service, creds, flush)
    }

    fn signed(
        conn: Option<Conn>,
        host: String,
        region: &str,
        service: &str,
        creds: sigv4::Credentials,
        flush: bool,
    ) -> Self {
        Self {
            conn,
            session: creds.session_token.clone(),
            signer: Signer::new(creds, region, service),
            host,
            date: sigv4::amz_date(now_unix()),
            body: Vec::with_capacity(1024),
            token: Vec::with_capacity(512),
            copy: CopyBuf::with_capacity(FLUSH_BYTES + (2 << 20)),
            flush,
        }
    }

    /// Encode + sign the next request for the current pagination position.
    #[inline]
    fn prepare(&mut self, op: Op, items: i64, wbuf: &mut Vec<u8>) {
        let token = (!self.token.is_empty()).then_some(self.token.as_slice());
        let meta = match op {
            Op::Views => {
                list_views::encode_body(
                    &list_views::Input {
                        max_results: Some(items),
                        next_token: token,
                    },
                    &mut self.body,
                );
                &list_views::META
            }
            Op::Resources => {
                list_resources::encode_body(
                    &list_resources::Input {
                        max_results: Some(items),
                        next_token: token,
                        ..Default::default()
                    },
                    &mut self.body,
                );
                &list_resources::META
            }
        };
        fastpath::write_request(
            wbuf,
            meta,
            &self.host,
            &self.date,
            &self.body,
            self.session.as_deref(),
            &mut self.signer,
        );
    }

    #[inline]
    fn decode(op: Op, body: &[u8], copy: &mut CopyBuf, token: &mut Vec<u8>) -> fastpath::Page {
        Self::try_decode(op, body, copy, token).expect("decode")
    }

    /// `None` when `body` is not a page of `op`.
    #[inline]
    fn try_decode(
        op: Op,
        body: &[u8],
        copy: &mut CopyBuf,
        token: &mut Vec<u8>,
    ) -> Option<fastpath::Page> {
        match op {
            Op::Views => list_views::decode_page(body, copy, token).ok(),
            Op::Resources => list_resources::decode_page(body, copy, token).ok(),
        }
    }

    async fn step(&mut self, op: Op, items: i64) -> u32 {
        let mut conn = self.conn.take().expect("connected");
        self.prepare(op, items, &mut conn.wbuf);
        let (status, body) = conn.roundtrip().await.expect("roundtrip");
        assert_eq!(status, 200, "fast path got HTTP {status}");
        let page = Self::decode(op, body, &mut self.copy, &mut self.token);
        self.conn = Some(conn);
        if !page.has_token {
            self.token.clear();
        }
        if self.flush && self.copy.buf.len() > FLUSH_BYTES {
            self.copy.reset();
        }
        page.rows
    }
}

// ---------------------------------------------------------------- SDK path

fn sdk_client(
    endpoint: Option<String>,
    http: Option<aws_smithy_runtime_api::client::http::SharedHttpClient>,
) -> Client {
    let mut b = aws_sdk_resourceexplorer2::Config::builder()
        .behavior_version(BehaviorVersion::latest())
        .region(Region::new(REGION))
        .credentials_provider(Credentials::new(AKID, SECRET, None, None, "static"))
        .retry_config(RetryConfig::disabled())
        .stalled_stream_protection(StalledStreamProtectionConfig::disabled());
    if let Some(e) = endpoint {
        b = b.endpoint_url(e);
    }
    if let Some(h) = http {
        b = b.http_client(h);
    }
    Client::from_conf(b.build())
}

struct Sdk {
    client: Client,
    token: Option<String>,
    copy: CopyBuf,
    scratch: Vec<u8>,
    flush: bool,
}

impl Sdk {
    fn new(client: Client, flush: bool) -> Self {
        Self {
            client,
            token: None,
            copy: CopyBuf::with_capacity(FLUSH_BYTES + (2 << 20)),
            scratch: Vec::with_capacity(4096),
            flush,
        }
    }

    async fn step(&mut self, op: Op, items: i64) -> u32 {
        let before = self.copy.rows;
        match op {
            Op::Views => {
                let out = self
                    .client
                    .list_views()
                    .max_results(items as i32)
                    .set_next_token(self.token.take())
                    .send()
                    .await
                    .expect("sdk ListViews");
                rows::views(&mut self.copy, out.views());
                self.token = out.next_token;
            }
            Op::Resources => {
                let out = self
                    .client
                    .list_resources()
                    .max_results(items as i32)
                    .set_next_token(self.token.take())
                    .send()
                    .await
                    .expect("sdk ListResources");
                rows::resources(&mut self.copy, out.resources(), &mut self.scratch);
                self.token = out.next_token;
            }
        }
        let rows = (self.copy.rows - before) as u32;
        if self.flush && self.copy.buf.len() > FLUSH_BYTES {
            self.copy.reset();
        }
        rows
    }
}

enum Worker {
    Fast(Fast),
    Sdk(Sdk),
}

impl Worker {
    async fn step(&mut self, op: Op, items: i64) -> u32 {
        match self {
            Worker::Fast(w) => w.step(op, items).await,
            Worker::Sdk(w) => w.step(op, items).await,
        }
    }
    fn copy(&self) -> &CopyBuf {
        match self {
            Worker::Fast(w) => &w.copy,
            Worker::Sdk(w) => &w.copy,
        }
    }
}

// ---------------------------------------------------------------- measurement

fn cpu_time() -> (Duration, Duration) {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: getrusage writes into the provided struct.
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let tv = |t: libc::timeval| {
        Duration::from_secs(t.tv_sec as u64) + Duration::from_micros(t.tv_usec as u64)
    };
    (tv(ru.ru_utime), tv(ru.ru_stime))
}

fn pct(sorted: &[u64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i] as f64 / 1000.0
}

async fn run(client: &str, op: Op, items: i64, concurrency: usize, requests: u64, ep: Endpoint) {
    let warm = (requests / 4).max(concurrency as u64 * 8);
    let sdk = (client == "sdk").then(|| ep.sdk());
    let tls = ep.tls.then(Endpoint::tls_config);
    let barrier = Arc::new(tokio::sync::Barrier::new(concurrency + 1));
    let warm_left = Arc::new(AtomicU64::new(warm));
    let left = Arc::new(AtomicU64::new(requests));
    let mut tasks = Vec::with_capacity(concurrency);
    for _ in 0..concurrency {
        let (barrier, warm_left, left, sdk, tls, ep) = (
            barrier.clone(),
            warm_left.clone(),
            left.clone(),
            sdk.clone(),
            tls.clone(),
            ep.clone(),
        );
        let host = ep.addr.to_string();
        let is_fast = client == "fast";
        tasks.push(tokio::spawn(async move {
            let mut w = if is_fast {
                Worker::Fast(Fast::new(Some(ep.connect(tls.as_ref()).await), host, true))
            } else {
                Worker::Sdk(Sdk::new(sdk.expect("sdk client"), true))
            };
            while warm_left
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_sub(1))
                .is_ok()
            {
                w.step(op, items).await;
            }
            barrier.wait().await;
            let mut lat = Vec::with_capacity((requests as usize / concurrency) + 64);
            let mut rows = 0u64;
            while left
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_sub(1))
                .is_ok()
            {
                let t = Instant::now();
                rows += u64::from(w.step(op, items).await);
                lat.push(t.elapsed().as_nanos() as u64);
            }
            (lat, rows)
        }));
    }
    barrier.wait().await;
    let (u0, s0) = cpu_time();
    let t0 = Instant::now();
    let mut lat = Vec::with_capacity(requests as usize);
    let mut rows = 0;
    for t in tasks {
        let (l, r) = t.await.expect("task");
        lat.extend(l);
        rows += r;
    }
    let wall = t0.elapsed();
    let (u1, s1) = cpu_time();
    lat.sort_unstable();
    let n = lat.len() as f64;
    let cpu_us = ((u1 - u0) + (s1 - s0)).as_secs_f64() * 1e6;
    println!(
        "{{\"tls\":{},\"client\":\"{client}\",\"op\":\"{}\",\"items\":{items},\"concurrency\":{concurrency},\"requests\":{},\"rows\":{rows},\"wall_s\":{:.4},\"req_per_s\":{:.0},\"rows_per_s\":{:.0},\"cpu_us_per_req\":{:.2},\"user_us_per_req\":{:.2},\"sys_us_per_req\":{:.2},\"cpu_ns_per_row\":{:.1},\"p50_us\":{:.1},\"p95_us\":{:.1},\"p99_us\":{:.1}}}",
        ep.tls,
        op.name(),
        lat.len(),
        wall.as_secs_f64(),
        n / wall.as_secs_f64(),
        rows as f64 / wall.as_secs_f64(),
        cpu_us / n,
        (u1 - u0).as_secs_f64() * 1e6 / n,
        (s1 - s0).as_secs_f64() * 1e6 / n,
        cpu_us * 1000.0 / rows.max(1) as f64,
        pct(&lat, 0.50),
        pct(&lat, 0.95),
        pct(&lat, 0.99),
    );
}

/// io_uring driver: one thread, `concurrency` connections, batched submission.
#[cfg(target_os = "linux")]
struct UringBench {
    op: Op,
    items: i64,
    workers: Vec<Fast>,
    warm: u64,
    issued: u64,
    total: u64,
    completed: u64,
    started: Vec<Instant>,
    lat: Vec<u64>,
    rows: u64,
    t0: Option<(Instant, (Duration, Duration), u64)>,
}

#[cfg(target_os = "linux")]
impl fastpath::uring::Handler for UringBench {
    fn request(&mut self, conn: usize, wbuf: &mut Vec<u8>) -> bool {
        if self.issued == self.total {
            return false;
        }
        self.issued += 1;
        self.workers[conn].prepare(self.op, self.items, wbuf);
        self.started[conn] = Instant::now();
        true
    }
    fn response(&mut self, conn: usize, status: u16, body: &[u8]) {
        assert_eq!(status, 200);
        let w = &mut self.workers[conn];
        let p = Fast::decode(self.op, body, &mut w.copy, &mut w.token);
        if !p.has_token {
            w.token.clear();
        }
        if w.copy.buf.len() > FLUSH_BYTES {
            w.copy.reset();
        }
        self.completed += 1;
        if self.completed > self.warm {
            self.rows += u64::from(p.rows);
            self.lat
                .push(self.started[conn].elapsed().as_nanos() as u64);
        } else if self.completed == self.warm {
            self.t0 = Some((Instant::now(), cpu_time(), 0));
        }
    }
}

#[cfg(target_os = "linux")]
fn run_uring(op: Op, items: i64, concurrency: usize, requests: u64, ep: Endpoint) {
    let warm = (requests / 4).max(concurrency as u64 * 8);
    let mut h = UringBench {
        op,
        items,
        workers: (0..concurrency)
            .map(|_| Fast::new(None, ep.addr.to_string(), true))
            .collect(),
        warm,
        issued: 0,
        total: warm + requests,
        completed: 0,
        started: vec![Instant::now(); concurrency],
        lat: Vec::with_capacity(requests as usize),
        rows: 0,
        t0: None,
    };
    let tls = ep.tls.then(|| {
        (
            Endpoint::tls_config(),
            rustls::pki_types::ServerName::IpAddress(ep.addr.ip().into()),
        )
    });
    if let Err(e) = fastpath::uring::run(ep.addr, concurrency, tls, TIMEOUT, &mut h, || {}) {
        eprintln!("uring run: {e}");
        std::process::exit(1);
    }
    let (u1, s1) = cpu_time();
    let (t0, (u0, s0), _) = h.t0.expect("warmup finished");
    let wall = t0.elapsed();
    let mut lat = std::mem::take(&mut h.lat);
    lat.sort_unstable();
    let n = lat.len() as f64;
    let cpu_us = ((u1 - u0) + (s1 - s0)).as_secs_f64() * 1e6;
    println!(
        "{{\"io\":\"uring\",\"tls\":{},\"client\":\"fast\",\"op\":\"{}\",\"items\":{items},\"concurrency\":{concurrency},\"requests\":{},\"rows\":{},\"wall_s\":{:.4},\"req_per_s\":{:.0},\"cpu_us_per_req\":{:.2},\"user_us_per_req\":{:.2},\"sys_us_per_req\":{:.2},\"p50_us\":{:.1},\"p95_us\":{:.1},\"p99_us\":{:.1}}}",
        ep.tls,
        op.name(),
        lat.len(),
        h.rows,
        wall.as_secs_f64(),
        n / wall.as_secs_f64(),
        cpu_us / n,
        (u1 - u0).as_secs_f64() * 1e6 / n,
        (s1 - s0).as_secs_f64() * 1e6 / n,
        pct(&lat, 0.50),
        pct(&lat, 0.95),
        pct(&lat, 0.99),
    );
}

/// In-process client CPU with no network: everything the client does per
/// request (encode, sign, frame, decode, rows) against a canned response.
async fn cpu(client: &str, op: Op, items: i64, iters: u64) {
    let bodies: Vec<Vec<u8>> = (0..fixtures::PAGES)
        .map(|p| {
            fixtures::body(op.name(), items as usize, p)
                .unwrap()
                .into_bytes()
        })
        .collect();
    let (u0, s0) = cpu_time();
    let t0 = Instant::now();
    let mut rows = 0u64;
    if client == "fast" {
        let mut w = Fast::new(
            None,
            "resource-explorer-2.us-east-1.amazonaws.com".into(),
            true,
        );
        let mut wbuf = Vec::with_capacity(4096);
        let mut page = 0usize;
        for _ in 0..iters {
            w.prepare(op, items, &mut wbuf);
            std::hint::black_box(&wbuf);
            let p = Fast::decode(op, &bodies[page], &mut w.copy, &mut w.token);
            rows += u64::from(p.rows);
            page = if p.has_token { page + 1 } else { 0 };
            if !p.has_token {
                w.token.clear();
            }
            if w.copy.buf.len() > FLUSH_BYTES {
                w.copy.reset();
            }
        }
    } else {
        let bodies: Arc<Vec<bytes_body::Body>> =
            Arc::new(bodies.into_iter().map(bytes_body::Body::new).collect());
        let http = aws_smithy_http_client::test_util::infallible_client_fn(
            move |req: http::Request<aws_smithy_types::body::SdkBody>| {
                let body = req.body().bytes().unwrap_or_default();
                let page = fixtures::page_of(find_token(body));
                http::Response::builder()
                    .status(200)
                    .header("content-type", "application/json")
                    .body(bodies[page].sdk())
                    .unwrap()
            },
        );
        let mut w = Sdk::new(
            sdk_client(
                Some("https://resource-explorer-2.us-east-1.amazonaws.com".into()),
                Some(http),
            ),
            true,
        );
        for _ in 0..iters {
            rows += u64::from(w.step(op, items).await);
        }
    }
    let wall = t0.elapsed();
    let (u1, s1) = cpu_time();
    let cpu_ns = ((u1 - u0) + (s1 - s0)).as_secs_f64() * 1e9;
    println!(
        "{{\"mode\":\"cpu\",\"client\":\"{client}\",\"op\":\"{}\",\"items\":{items},\"iters\":{iters},\"rows\":{rows},\"ns_per_req\":{:.0},\"wall_ns_per_req\":{:.0},\"ns_per_row\":{:.1},\"req_per_s_per_core\":{:.0}}}",
        op.name(),
        cpu_ns / iters as f64,
        wall.as_nanos() as f64 / iters as f64,
        cpu_ns / rows.max(1) as f64,
        iters as f64 / (cpu_ns / 1e9),
    );
}

mod bytes_body {
    /// Response body shared across calls without re-allocating per request.
    pub struct Body(bytes::Bytes);
    impl Body {
        pub fn new(v: Vec<u8>) -> Self {
            Self(bytes::Bytes::from(v))
        }
        pub fn sdk(&self) -> aws_smithy_types::body::SdkBody {
            aws_smithy_types::body::SdkBody::from(self.0.clone())
        }
    }
}

fn find_token(body: &[u8]) -> Option<&[u8]> {
    let key = b"\"NextToken\":\"";
    let at = body.windows(key.len()).position(|w| w == key)? + key.len();
    let end = body[at..].iter().position(|&c| c == b'"')?;
    Some(&body[at..at + end])
}

/// One full pagination chain per (op, items) through both clients; writes the
/// COPY streams for PostgreSQL comparison and checks byte equality.
async fn verify(ep: Endpoint, outdir: &str) {
    let tls = ep.tls.then(Endpoint::tls_config);
    std::fs::create_dir_all(outdir).unwrap();
    let expected_cols = [
        "arn",
        "owning_account_id",
        "region",
        "resource_type",
        "service",
        "cfn_resource_type",
        "last_reported_at",
        "properties",
    ];
    let cols: Vec<&str> = list_resources::COLUMNS.iter().map(|c| c.0).collect();
    assert_eq!(
        cols, expected_cols,
        "SDK adapter column order must match generated COLUMNS"
    );
    let mut ddl = String::new();
    for op in [Op::Views, Op::Resources] {
        for items in [1i64, 16, 100, 1000] {
            let mut outputs = Vec::new();
            for client in ["fast", "sdk"] {
                let mut w = if client == "fast" {
                    Worker::Fast(Fast::new(
                        Some(ep.connect(tls.as_ref()).await),
                        ep.addr.to_string(),
                        false,
                    ))
                } else {
                    Worker::Sdk(Sdk::new(ep.sdk(), false))
                };
                let mut pages = 0;
                loop {
                    w.step(op, items).await;
                    pages += 1;
                    let done = match &w {
                        Worker::Fast(f) => f.token.is_empty(),
                        Worker::Sdk(s) => s.token.is_none(),
                    };
                    if done {
                        break;
                    }
                }
                assert_eq!(
                    pages,
                    fixtures::PAGES,
                    "{client} followed every continuation token"
                );
                let table = format!("{}_{}_{}", op.name().to_lowercase(), items, client);
                std::fs::write(format!("{outdir}/{table}.pgcopy"), w.copy().finished()).unwrap();
                let create = match op {
                    Op::Views => list_views::create_table(&table),
                    Op::Resources => list_resources::create_table(&table),
                };
                ddl.push_str(&format!("DROP TABLE IF EXISTS {table};\n{create};\n\\copy {table} FROM '{outdir}/{table}.pgcopy' WITH (FORMAT binary)\n"));
                outputs.push((w.copy().rows, w.copy().tuples().to_vec()));
            }
            let identical = outputs[0].1 == outputs[1].1;
            println!(
                "verify {} items={items}: rows fast={} sdk={} bytes fast={} sdk={} byte_identical={identical}",
                op.name(),
                outputs[0].0,
                outputs[1].0,
                outputs[0].1.len(),
                outputs[1].1.len()
            );
            assert_eq!(outputs[0].0, outputs[1].0, "row counts must match");
            assert_eq!(outputs[0].0 as usize, items as usize * fixtures::PAGES);
        }
    }
    std::fs::write(format!("{outdir}/load.sql"), ddl).unwrap();
}

fn sigv4_check() {
    use aws_sigv4::http_request::{SignableBody, SignableRequest, SigningSettings, sign};
    use aws_sigv4::sign::v4;
    let body = br#"{"MaxResults":16,"NextToken":"p1.abc+/=="}"#;
    let t = 1_796_042_096i64;
    let identity = aws_credential_types::Credentials::new(AKID, SECRET, None, None, "x").into();
    let params = v4::SigningParams::builder()
        .identity(&identity)
        .region(REGION)
        .name("resource-explorer-2")
        .time(std::time::UNIX_EPOCH + Duration::from_secs(t as u64))
        .settings(SigningSettings::default())
        .build()
        .unwrap()
        .into();
    let req = SignableRequest::new(
        "POST",
        "http://127.0.0.1:18080/ListResources",
        [
            ("content-type", "application/json"),
            ("host", "127.0.0.1:18080"),
        ]
        .into_iter(),
        SignableBody::Bytes(body),
    )
    .unwrap();
    let (instructions, _) = sign(req, &params).unwrap().into_parts();
    let theirs = instructions
        .headers()
        .find(|(k, _)| k.eq_ignore_ascii_case("authorization"))
        .map(|(_, v)| v.to_owned())
        .unwrap();
    let mut signer = Signer::new(
        sigv4::Credentials {
            access_key_id: AKID.into(),
            secret_access_key: SECRET.into(),
            session_token: None,
        },
        REGION,
        "resource-explorer-2",
    );
    let mut wire = Vec::new();
    fastpath::write_request(
        &mut wire,
        &list_resources::META,
        "127.0.0.1:18080",
        &sigv4::amz_date(t),
        body,
        None,
        &mut signer,
    );
    let text = String::from_utf8(wire).unwrap();
    let ours = text
        .lines()
        .find_map(|l| l.strip_prefix("authorization: "))
        .unwrap()
        .to_owned();
    println!(
        "aws-sigv4: {theirs}\nfastpath : {ours}\nmatch={}",
        theirs == ours
    );
    assert_eq!(theirs, ours);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match a(0) {
        "sigv4" => sigv4_check(),
        "verify" => {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(verify(Endpoint::parse(a(1)), a(2)));
        }
        "run" => {
            // `threads` 0 selects the current-thread runtime, the like-for-like
            // comparison with the single-threaded io_uring driver.
            let threads: usize = args.get(7).and_then(|t| t.parse().ok()).unwrap_or(1);
            let mut builder = if threads == 0 {
                tokio::runtime::Builder::new_current_thread()
            } else {
                let mut b = tokio::runtime::Builder::new_multi_thread();
                b.worker_threads(threads);
                b
            };
            let rt = builder.enable_all().build().unwrap();
            rt.block_on(run(
                a(1),
                Op::parse(a(2)),
                a(3).parse().unwrap(),
                a(4).parse().unwrap(),
                a(5).parse().unwrap(),
                Endpoint::parse(a(6)),
            ));
        }
        #[cfg(target_os = "linux")]
        "uring" => run_uring(
            Op::parse(a(1)),
            a(2).parse().unwrap(),
            a(3).parse().unwrap(),
            a(4).parse().unwrap(),
            Endpoint::parse(a(5)),
        ),
        "live" => live::main(args.get(1..).unwrap_or_default()),
        "cpu" => {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(cpu(
                a(1),
                Op::parse(a(2)),
                a(3).parse().unwrap(),
                a(4).parse().unwrap(),
            ));
        }
        _ => eprintln!("usage: bench verify|run|uring|live|cpu|sigv4 ..."),
    }
}

#[cfg(test)]
mod size {
    #[test]
    fn bytes_per_row() {
        for (op, n) in [
            ("ListViews", 16),
            ("ListResources", 16),
            ("ListResources", 1000),
        ] {
            let b = fixtures::body(op, n, 1).unwrap();
            println!(
                "{op} {n}: body={} bytes, {:.0} bytes/row",
                b.len(),
                b.len() as f64 / n as f64
            );
        }
    }
}
