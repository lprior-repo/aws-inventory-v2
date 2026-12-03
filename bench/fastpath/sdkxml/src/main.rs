//! XML head-to-head (IAM ListRoles = awsQuery, EC2 DescribeInstances =
//! ec2Query): generated fast path vs the official Rust SDK, in one binary so
//! both share identical build settings.
//!
//!   sdkxml verify <ep> <outdir>
//!   sdkxml run <fast|sdk> <roles|instances> <items> <concurrency> <requests> <ep> [threads]
//!   sdkxml cpu <fast|sdk> <roles|instances> <items> <iterations>
//!   sdkxml uring <roles|instances> <items> <concurrency> <requests> <ep>   (fast path on io_uring)
//!
//! `ep` is `ip:port` (HTTP) or `https://ip:port` (TLS, trusting $MOCK_CERT).
//!
//! SDK baseline gets a free pass on nested data: it deserializes the full
//! typed response (its real cost) but only writes scalar columns, leaving
//! nested columns NULL instead of serializing them to JSON.

use aws_smithy_types::DateTime;
use fastpath::copy::CopyBuf;
use fastpath::ec2::describe_instances as di;
use fastpath::http::Conn;
use fastpath::iam::list_roles as lr;
use fastpath::sigv4::{self, Signer};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const AKID: &str = "AKIDEXAMPLE";
const SECRET: &str = "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY";
const REGION: &str = "us-east-1";
const FLUSH_BYTES: usize = 128 << 10;
/// Bound on connecting and on each round trip.
const TIMEOUT: Duration = Duration::from_secs(30);
const PG_EPOCH_UNIX: i64 = 946_684_800;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Roles,
    Instances,
}

impl Op {
    fn parse(s: &str) -> Op {
        match s {
            "roles" => Op::Roles,
            "instances" => Op::Instances,
            _ => panic!("op must be roles|instances"),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Op::Roles => "ListRoles",
            Op::Instances => "DescribeInstances",
        }
    }
    fn service(self) -> &'static str {
        match self {
            Op::Roles => "iam",
            Op::Instances => "ec2",
        }
    }
}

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
        for cert in rustls::pki_types::pem::PemObject::pem_slice_iter(&Self::cert_pem()) {
            roots.add(cert.expect("pem")).expect("root");
        }
        fastpath::http::tls_config(roots).expect("tls config")
    }
    async fn connect(&self, cfg: Option<&Arc<rustls::ClientConfig>>) -> Conn {
        match cfg {
            Some(cfg) => Conn::connect_tls(
                self.addr,
                rustls::pki_types::ServerName::IpAddress(self.addr.ip().into()),
                cfg.clone(),
                TIMEOUT,
            )
            .await
            .expect("tls"),
            None => Conn::connect(self.addr, TIMEOUT).await.expect("connect"),
        }
    }
    fn http(&self) -> Option<aws_smithy_runtime_api::client::http::SharedHttpClient> {
        self.tls.then(|| {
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
        })
    }
}

#[derive(Clone)]
enum SdkClient {
    Iam(aws_sdk_iam::Client),
    Ec2(aws_sdk_ec2::Client),
}

fn sdk_client(
    op: Op,
    endpoint: String,
    http: Option<aws_smithy_runtime_api::client::http::SharedHttpClient>,
) -> SdkClient {
    macro_rules! build {
        ($krate:ident) => {{
            use $krate::config::{
                BehaviorVersion, Credentials, Region, StalledStreamProtectionConfig,
                retry::RetryConfig,
            };
            let mut b = $krate::Config::builder()
                .behavior_version(BehaviorVersion::latest())
                .region(Region::new(REGION))
                .credentials_provider(Credentials::new(AKID, SECRET, None, None, "static"))
                .retry_config(RetryConfig::disabled())
                .stalled_stream_protection(StalledStreamProtectionConfig::disabled())
                .endpoint_url(endpoint);
            if let Some(h) = http {
                b = b.http_client(h);
            }
            $krate::Client::from_conf(b.build())
        }};
    }
    match op {
        Op::Roles => SdkClient::Iam(build!(aws_sdk_iam)),
        Op::Instances => SdkClient::Ec2(build!(aws_sdk_ec2)),
    }
}

// ---------------------------------------------------------------- row helpers

fn text(out: &mut CopyBuf, v: Option<&str>) {
    match v {
        Some(s) => out.bytes(s.as_bytes()).expect("fits"),
        None => out.null(),
    }
}
fn int8(out: &mut CopyBuf, v: Option<i64>) {
    match v {
        Some(n) => {
            out.buf.extend_from_slice(&8i32.to_be_bytes());
            out.buf.extend_from_slice(&n.to_be_bytes());
        }
        None => out.null(),
    }
}
fn boolean(out: &mut CopyBuf, v: Option<bool>) {
    match v {
        Some(b) => out.buf.extend_from_slice(&[0, 0, 0, 1, b as u8]),
        None => out.null(),
    }
}
fn ts(out: &mut CopyBuf, v: Option<&DateTime>) {
    match v {
        Some(t) => out.timestamptz_us(
            (t.secs() - PG_EPOCH_UNIX) * 1_000_000 + i64::from(t.subsec_nanos() / 1000),
        ),
        None => out.null(),
    }
}
fn joined(mut parts: Vec<String>) -> Option<String> {
    parts.sort_unstable();
    (!parts.is_empty()).then(|| parts.join(";"))
}

// ---------------------------------------------------------------- workers

struct Fast {
    conn: Option<Conn>,
    signer: Signer,
    host: String,
    date: [u8; 16],
    body: Vec<u8>,
    token: Vec<u8>,
    copy: CopyBuf,
    flush: bool,
}

impl Fast {
    fn new(op: Op, conn: Option<Conn>, host: String, flush: bool) -> Self {
        let creds = sigv4::Credentials {
            access_key_id: AKID.into(),
            secret_access_key: SECRET.into(),
            session_token: None,
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Self {
            conn,
            signer: Signer::new(creds, REGION, op.service()),
            host,
            date: sigv4::amz_date(now),
            body: Vec::with_capacity(1024),
            token: Vec::with_capacity(512),
            copy: CopyBuf::with_capacity(FLUSH_BYTES + (4 << 20)),
            flush,
        }
    }

    #[inline]
    fn prepare(&mut self, op: Op, items: i64, wbuf: &mut Vec<u8>) {
        let token = (!self.token.is_empty()).then_some(self.token.as_slice());
        let meta = match op {
            Op::Roles => {
                lr::encode_body(
                    &lr::Input {
                        max_items: Some(items),
                        marker: token,
                        ..Default::default()
                    },
                    &mut self.body,
                );
                &lr::META
            }
            Op::Instances => {
                di::encode_body(
                    &di::Input {
                        max_results: Some(items),
                        next_token: token,
                        ..Default::default()
                    },
                    &mut self.body,
                );
                &di::META
            }
        };
        fastpath::write_request(
            wbuf,
            meta,
            &self.host,
            &self.date,
            &self.body,
            None,
            &mut self.signer,
        );
    }

    #[inline]
    fn decode(op: Op, body: &[u8], copy: &mut CopyBuf, token: &mut Vec<u8>) -> fastpath::Page {
        match op {
            Op::Roles => lr::decode_page(body, copy, token),
            Op::Instances => di::decode_page(body, copy, token),
        }
        .expect("decode")
    }

    async fn step(&mut self, op: Op, items: i64) -> u32 {
        let mut conn = self.conn.take().expect("connected");
        self.prepare(op, items, &mut conn.wbuf);
        let (status, body) = conn.roundtrip().await.expect("roundtrip");
        assert_eq!(status, 200);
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

struct Sdk {
    client: SdkClient,
    token: Option<String>,
    copy: CopyBuf,
    /// Verification projection (only filled when `check` is set).
    check: Option<CopyBuf>,
    flush: bool,
}

impl Sdk {
    fn new(client: SdkClient, flush: bool, check: bool) -> Self {
        Self {
            client,
            token: None,
            copy: CopyBuf::with_capacity(FLUSH_BYTES + (4 << 20)),
            check: check.then(|| CopyBuf::with_capacity(1 << 20)),
            flush,
        }
    }

    async fn step(&mut self, items: i64) -> u32 {
        let before = self.copy.rows;
        match &self.client {
            SdkClient::Iam(c) => {
                let out = c
                    .list_roles()
                    .max_items(items as i32)
                    .set_marker(self.token.take())
                    .send()
                    .await
                    .expect("sdk ListRoles");
                for r in out.roles() {
                    let o = &mut self.copy;
                    o.begin_row(13);
                    text(o, Some(r.path()));
                    text(o, Some(r.role_name()));
                    text(o, Some(r.role_id()));
                    text(o, Some(r.arn()));
                    ts(o, Some(r.create_date()));
                    text(o, r.assume_role_policy_document());
                    text(o, r.description());
                    int8(o, r.max_session_duration().map(i64::from));
                    int8(o, r.max_signin_session_duration().map(i64::from));
                    for _ in 0..4 {
                        o.null(); // nested columns: free pass
                    }
                    if let Some(k) = &mut self.check {
                        k.begin_row(13);
                        text(k, Some(r.path()));
                        text(k, Some(r.role_name()));
                        text(k, Some(r.role_id()));
                        text(k, Some(r.arn()));
                        ts(k, Some(r.create_date()));
                        text(k, r.assume_role_policy_document());
                        text(k, r.description());
                        int8(k, r.max_session_duration().map(i64::from));
                        text(
                            k,
                            joined(
                                r.tags()
                                    .iter()
                                    .map(|t| format!("{}={}", t.key(), t.value()))
                                    .collect(),
                            )
                            .as_deref(),
                        );
                        let pb = r.permissions_boundary();
                        text(
                            k,
                            pb.and_then(|p| p.permissions_boundary_type())
                                .map(|t| t.as_str()),
                        );
                        text(k, pb.and_then(|p| p.permissions_boundary_arn()));
                        let lu = r.role_last_used();
                        ts(k, lu.and_then(|l| l.last_used_date()));
                        text(k, lu.and_then(|l| l.region()));
                    }
                }
                self.token = if out.is_truncated() {
                    out.marker().map(str::to_owned)
                } else {
                    None
                };
            }
            SdkClient::Ec2(c) => {
                let out = c
                    .describe_instances()
                    .max_results(items as i32)
                    .set_next_token(self.token.take())
                    .send()
                    .await
                    .expect("sdk DescribeInstances");
                for r in out.reservations() {
                    let o = &mut self.copy;
                    o.begin_row(5);
                    text(o, r.reservation_id());
                    text(o, r.owner_id());
                    text(o, r.requester_id());
                    o.null(); // groups: free pass
                    o.null(); // instances: free pass
                    if let Some(k) = &mut self.check {
                        for i in r.instances() {
                            k.begin_row(25);
                            text(k, r.reservation_id());
                            text(k, r.owner_id());
                            text(k, r.requester_id());
                            text(k, i.instance_id());
                            text(k, i.image_id());
                            int8(k, i.state().and_then(|s| s.code()).map(i64::from));
                            text(k, i.state().and_then(|s| s.name()).map(|n| n.as_str()));
                            text(k, i.instance_type().map(|t| t.as_str()));
                            ts(k, i.launch_time());
                            text(k, i.private_ip_address());
                            text(k, i.public_ip_address());
                            text(k, i.subnet_id());
                            text(k, i.vpc_id());
                            text(k, i.placement().and_then(|p| p.availability_zone()));
                            boolean(k, i.ebs_optimized());
                            int8(
                                k,
                                i.cpu_options().and_then(|c| c.core_count()).map(i64::from),
                            );
                            text(
                                k,
                                i.metadata_options()
                                    .and_then(|m| m.http_tokens())
                                    .map(|t| t.as_str()),
                            );
                            text(k, i.state_transition_reason());
                            text(k, i.public_dns_name());
                            text(
                                k,
                                joined(
                                    i.tags()
                                        .iter()
                                        .map(|t| {
                                            format!(
                                                "{}={}",
                                                t.key().unwrap_or(""),
                                                t.value().unwrap_or("")
                                            )
                                        })
                                        .collect(),
                                )
                                .as_deref(),
                            );
                            text(
                                k,
                                joined(
                                    i.security_groups()
                                        .iter()
                                        .map(|g| {
                                            format!(
                                                "{}={}",
                                                g.group_id().unwrap_or(""),
                                                g.group_name().unwrap_or("")
                                            )
                                        })
                                        .collect(),
                                )
                                .as_deref(),
                            );
                            text(
                                k,
                                joined(
                                    i.network_interfaces()
                                        .iter()
                                        .flat_map(|n| {
                                            n.private_ip_addresses().iter().filter_map(|a| {
                                                a.private_ip_address().map(str::to_owned)
                                            })
                                        })
                                        .collect(),
                                )
                                .as_deref(),
                            );
                            text(
                                k,
                                joined(
                                    i.block_device_mappings()
                                        .iter()
                                        .filter_map(|b| {
                                            b.ebs().and_then(|e| e.volume_id()).map(str::to_owned)
                                        })
                                        .collect(),
                                )
                                .as_deref(),
                            );
                            ts(
                                k,
                                i.network_interfaces()
                                    .first()
                                    .and_then(|n| n.attachment())
                                    .and_then(|a| a.attach_time()),
                            );
                            int8(k, Some(i.product_codes().len() as i64));
                        }
                    }
                }
                self.token = out
                    .next_token()
                    .filter(|t| !t.is_empty())
                    .map(str::to_owned);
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
            Worker::Sdk(w) => w.step(items).await,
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
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize] as f64 / 1000.0
}

async fn run(client: &str, op: Op, items: i64, concurrency: usize, requests: u64, ep: Endpoint) {
    let warm = (requests / 4).max(concurrency as u64 * 8);
    let sdk = (client == "sdk").then(|| sdk_client(op, ep.url(), ep.http()));
    let tls = ep.tls.then(Endpoint::tls_config);
    let barrier = Arc::new(tokio::sync::Barrier::new(concurrency + 1));
    let warm_left = Arc::new(AtomicU64::new(warm));
    let left = Arc::new(AtomicU64::new(requests));
    let mut tasks = Vec::new();
    for _ in 0..concurrency {
        let (barrier, warm_left, left, sdk, tls, ep) = (
            barrier.clone(),
            warm_left.clone(),
            left.clone(),
            sdk.clone(),
            tls.clone(),
            ep.clone(),
        );
        let is_fast = client == "fast";
        tasks.push(tokio::spawn(async move {
            let mut w = if is_fast {
                Worker::Fast(Fast::new(
                    op,
                    Some(ep.connect(tls.as_ref()).await),
                    ep.addr.to_string(),
                    true,
                ))
            } else {
                Worker::Sdk(Sdk::new(sdk.expect("sdk"), true, false))
            };
            while warm_left
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_sub(1))
                .is_ok()
            {
                w.step(op, items).await;
            }
            barrier.wait().await;
            let mut lat = Vec::with_capacity(requests as usize / concurrency + 64);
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
    let mut lat = Vec::new();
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
        "{{\"tls\":{},\"client\":\"{client}\",\"op\":\"{}\",\"items\":{items},\"concurrency\":{concurrency},\"requests\":{},\"rows\":{rows},\"wall_s\":{:.4},\"req_per_s\":{:.0},\"cpu_us_per_req\":{:.2},\"user_us_per_req\":{:.2},\"sys_us_per_req\":{:.2},\"p50_us\":{:.1},\"p95_us\":{:.1},\"p99_us\":{:.1}}}",
        ep.tls,
        op.name(),
        lat.len(),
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
    t0: Option<(Instant, (Duration, Duration))>,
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
            self.t0 = Some((Instant::now(), cpu_time()));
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
            .map(|_| Fast::new(op, None, ep.addr.to_string(), true))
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
    let (t0, (u0, s0)) = h.t0.expect("warmup finished");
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

mod body {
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

fn page_of_form(body: &[u8]) -> usize {
    let tok = body.split(|&c| c == b'&').find_map(|kv| {
        kv.strip_prefix(b"Marker=")
            .or_else(|| kv.strip_prefix(b"NextToken="))
    });
    fixtures::page_of(tok)
}

async fn cpu(client: &str, op: Op, items: i64, iters: u64) {
    let bodies: Vec<Vec<u8>> = (0..fixtures::PAGES)
        .map(|p| {
            fixtures::xml_body(op.name(), items as usize, p)
                .unwrap()
                .into_bytes()
        })
        .collect();
    let bytes_per_page = bodies[1].len();
    let (u0, s0) = cpu_time();
    let t0 = Instant::now();
    let mut rows = 0u64;
    if client == "fast" {
        let mut w = Fast::new(op, None, format!("{}.amazonaws.com", op.service()), true);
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
        let bodies: Arc<Vec<body::Body>> =
            Arc::new(bodies.into_iter().map(body::Body::new).collect());
        let http = aws_smithy_http_client::test_util::infallible_client_fn(
            move |req: http::Request<aws_smithy_types::body::SdkBody>| {
                let page = page_of_form(req.body().bytes().unwrap_or_default());
                http::Response::builder()
                    .status(200)
                    .header("content-type", "text/xml")
                    .body(bodies[page].sdk())
                    .unwrap()
            },
        );
        let mut w = Sdk::new(
            sdk_client(
                op,
                format!("https://{}.amazonaws.com", op.service()),
                Some(http),
            ),
            true,
            false,
        );
        for _ in 0..iters {
            rows += u64::from(w.step(items).await);
        }
    }
    let wall = t0.elapsed();
    let (u1, s1) = cpu_time();
    let cpu_ns = ((u1 - u0) + (s1 - s0)).as_secs_f64() * 1e9;
    println!(
        "{{\"mode\":\"cpu\",\"client\":\"{client}\",\"op\":\"{}\",\"items\":{items},\"iters\":{iters},\"rows\":{rows},\"page_bytes\":{bytes_per_page},\"ns_per_req\":{:.0},\"wall_ns_per_req\":{:.0},\"ns_per_row\":{:.1},\"gb_per_s\":{:.2}}}",
        op.name(),
        cpu_ns / iters as f64,
        wall.as_nanos() as f64 / iters as f64,
        cpu_ns / rows.max(1) as f64,
        bytes_per_page as f64 / (cpu_ns / iters as f64),
    );
}

/// Full pagination chains through both clients. The fast rows land in the
/// generated table; the SDK writes a projection of every scalar and nested
/// path we check, and SQL over the fast jsonb must reproduce it exactly.
async fn verify(ep: Endpoint, outdir: &str) {
    std::fs::create_dir_all(outdir).unwrap();
    let tls = ep.tls.then(Endpoint::tls_config);
    let mut sql = String::new();
    for op in [Op::Roles, Op::Instances] {
        for items in [1i64, 16, 100] {
            let base = format!("{}_{}", op.name().to_lowercase(), items);
            // fast
            let mut f = Fast::new(
                op,
                Some(ep.connect(tls.as_ref()).await),
                ep.addr.to_string(),
                false,
            );
            let mut pages = 0;
            loop {
                f.step(op, items).await;
                pages += 1;
                if f.token.is_empty() {
                    break;
                }
            }
            assert_eq!(pages, fixtures::PAGES, "fast followed every token");
            std::fs::write(format!("{outdir}/{base}_fast.pgcopy"), f.copy.finished()).unwrap();
            // sdk
            let mut s = Sdk::new(sdk_client(op, ep.url(), ep.http()), false, true);
            let mut spages = 0;
            loop {
                s.step(items).await;
                spages += 1;
                if s.token.is_none() {
                    break;
                }
            }
            assert_eq!(spages, fixtures::PAGES, "sdk followed every token");
            assert_eq!(f.copy.rows, s.copy.rows, "row counts");
            let check = s.check.as_ref().unwrap();
            std::fs::write(format!("{outdir}/{base}_sdk.pgcopy"), check.finished()).unwrap();
            println!(
                "verify {} items={items}: fast rows={} sdk rows={} sdk check rows={}",
                op.name(),
                f.copy.rows,
                s.copy.rows,
                check.rows
            );
            let (create, check_cols, projection) = match op {
                Op::Roles => (
                    lr::create_table(&format!("{base}_fast")),
                    "path text, role_name text, role_id text, arn text, create_date timestamptz, assume_role_policy_document text, description text, max_session_duration bigint, tag_pairs text, boundary_type text, boundary_arn text, last_used_date timestamptz, last_used_region text",
                    format!(
                        "SELECT path, role_name, role_id, arn, create_date, assume_role_policy_document, description, max_session_duration, \
                         (SELECT string_agg((t->>'Key')||'='||(t->>'Value'), ';' ORDER BY (t->>'Key')||'='||(t->>'Value') COLLATE \"C\") FROM jsonb_array_elements(tags) t), \
                         permissions_boundary->>'PermissionsBoundaryType', permissions_boundary->>'PermissionsBoundaryArn', \
                         (role_last_used->>'LastUsedDate')::timestamptz, role_last_used->>'Region' FROM {base}_fast"
                    ),
                ),
                Op::Instances => (
                    di::create_table(&format!("{base}_fast")),
                    "reservation_id text, owner_id text, requester_id text, instance_id text, image_id text, state_code bigint, state_name text, instance_type text, launch_time timestamptz, private_ip text, public_ip text, subnet_id text, vpc_id text, az text, ebs_optimized boolean, core_count bigint, http_tokens text, reason text, public_dns text, tag_pairs text, sg_pairs text, private_ips text, volume_ids text, nic0_attach timestamptz, product_codes bigint",
                    format!(
                        "SELECT r.reservation_id, r.owner_id, r.requester_id, i->>'InstanceId', i->>'ImageId', (i->'State'->>'Code')::bigint, i->'State'->>'Name', i->>'InstanceType', \
                         (i->>'LaunchTime')::timestamptz, i->>'PrivateIpAddress', i->>'PublicIpAddress', i->>'SubnetId', i->>'VpcId', i->'Placement'->>'AvailabilityZone', \
                         (i->>'EbsOptimized')::boolean, (i->'CpuOptions'->>'CoreCount')::bigint, i->'MetadataOptions'->>'HttpTokens', i->>'StateTransitionReason', i->>'PublicDnsName', \
                         (SELECT string_agg((t->>'Key')||'='||(t->>'Value'), ';' ORDER BY (t->>'Key')||'='||(t->>'Value') COLLATE \"C\") FROM jsonb_array_elements(i->'Tags') t), \
                         (SELECT string_agg((g->>'GroupId')||'='||(g->>'GroupName'), ';' ORDER BY (g->>'GroupId')||'='||(g->>'GroupName') COLLATE \"C\") FROM jsonb_array_elements(i->'SecurityGroups') g), \
                         (SELECT string_agg(a->>'PrivateIpAddress', ';' ORDER BY a->>'PrivateIpAddress' COLLATE \"C\") FROM jsonb_array_elements(i->'NetworkInterfaces') n, jsonb_array_elements(n->'PrivateIpAddresses') a), \
                         (SELECT string_agg(b->'Ebs'->>'VolumeId', ';' ORDER BY b->'Ebs'->>'VolumeId' COLLATE \"C\") FROM jsonb_array_elements(i->'BlockDeviceMappings') b), \
                         (i->'NetworkInterfaces'->0->'Attachment'->>'AttachTime')::timestamptz, jsonb_array_length(i->'ProductCodes') \
                         FROM {base}_fast r, jsonb_array_elements(r.instances) i"
                    ),
                ),
            };
            sql.push_str(&format!(
                "DROP TABLE IF EXISTS {base}_fast, {base}_sdk;\n{create};\n\\copy {base}_fast FROM '{outdir}/{base}_fast.pgcopy' WITH (FORMAT binary)\n\
                 CREATE TABLE {base}_sdk ({check_cols});\n\\copy {base}_sdk FROM '{outdir}/{base}_sdk.pgcopy' WITH (FORMAT binary)\n\
                 SELECT '{base}' AS case, (SELECT count(*) FROM {base}_sdk) AS checked_rows, \
                 (SELECT count(*) FROM (({projection}) EXCEPT ALL (SELECT * FROM {base}_sdk)) x) AS fast_not_in_sdk, \
                 (SELECT count(*) FROM ((SELECT * FROM {base}_sdk) EXCEPT ALL ({projection})) x) AS sdk_not_in_fast;\n"
            ));
        }
    }
    std::fs::write(format!("{outdir}/check.sql"), sql).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match a(0) {
        "verify" => {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(verify(Endpoint::parse(a(1)), a(2)));
        }
        "run" => {
            let threads: usize = args.get(7).and_then(|t| t.parse().ok()).unwrap_or(1);
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(threads)
                .enable_all()
                .build()
                .unwrap();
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
        _ => eprintln!("usage: sdkxml verify|run|cpu ..."),
    }
}
