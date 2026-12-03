//! `bench live`: the fast path against real AWS, end to end.
//!
//!   bench live <tokio|uring> <views|resources|identity> <items> <connections> <pages-per-connection> [requests-per-second] [region]
//!
//! Real DNS, the system trust store, SigV4 with the caller's credentials
//! (`AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, optional `AWS_SESSION_TOKEN`)
//! and read-only calls only: Resource Explorer `ListViews` / `ListResources`,
//! or STS `GetCallerIdentity`, whose request quota is high enough to run many
//! connections at once.
//!
//! Every connection fetches the same number of pages, paging through the
//! listing and starting over when it ends, and asks again for a page AWS
//! refuses. With a stable listing every connection therefore decodes the same
//! rows, on either transport: `digest` is comparable between runs.
//!
//! `requests-per-second` (0 = unpaced) spaces requests by sleeping on the one
//! thread both transports run their handlers on. A response that arrives
//! during such a sleep is only seen after it, so pacing is refused with more
//! than one connection.

use super::{FLUSH_BYTES, Fast, Op, TIMEOUT, cpu_time, now_unix, pct};
use fastpath::http::Conn;
use fastpath::sigv4;
use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long every connection holds off after AWS refuses a request.
const BACKOFF: Duration = Duration::from_millis(500);
/// Attempts allowed per page wanted, so a run that is refused throughout ends.
const ATTEMPTS_PER_PAGE: u32 = 4;

const GET_CALLER_IDENTITY: fastpath::OpMeta = fastpath::OpMeta {
    operation: "GetCallerIdentity",
    method: "POST",
    path: "/",
    target: None,
    content_type: "application/x-www-form-urlencoded",
};

#[derive(Clone, Copy)]
enum Call {
    /// A page of a Resource Explorer listing.
    Page(Op),
    /// STS `GetCallerIdentity`; its one "row" is the caller's ARN.
    Identity,
}

impl Call {
    fn parse(s: &str) -> Self {
        match s {
            "identity" => Call::Identity,
            op => Call::Page(Op::parse(op)),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Call::Page(op) => op.name(),
            Call::Identity => GET_CALLER_IDENTITY.operation,
        }
    }
    /// Endpoint prefix and SigV4 signing name.
    fn service(self) -> (&'static str, &'static str) {
        match self {
            Call::Page(_) => (
                "resource-explorer-2",
                fastpath::resource_explorer_2::SIGNING_NAME,
            ),
            Call::Identity => ("sts", "sts"),
        }
    }
}

type Tls = (
    Arc<rustls::ClientConfig>,
    rustls::pki_types::ServerName<'static>,
);

struct Target {
    host: String,
    region: String,
    addr: SocketAddr,
    tls: Tls,
}

fn fail(what: &str, why: impl std::fmt::Display) -> ! {
    eprintln!("bench live: {what}: {why}");
    std::process::exit(2);
}

fn credentials() -> sigv4::Credentials {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let need = |name: &str| var(name).unwrap_or_else(|| fail(name, "not set"));
    sigv4::Credentials {
        access_key_id: need("AWS_ACCESS_KEY_ID"),
        secret_access_key: need("AWS_SECRET_ACCESS_KEY"),
        session_token: var("AWS_SESSION_TOKEN"),
    }
}

impl Target {
    fn resolve(call: Call, region: &str) -> Self {
        let host = format!("{}.{region}.amazonaws.com", call.service().0);
        let addr = (host.as_str(), 443)
            .to_socket_addrs()
            .unwrap_or_else(|e| fail("resolve", e))
            .find(SocketAddr::is_ipv4)
            .unwrap_or_else(|| fail("resolve", "no IPv4 address"));
        let mut roots = rustls::RootCertStore::empty();
        let (trusted, _) =
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
        if trusted == 0 {
            fail("trust store", "no usable system root certificates");
        }
        let cfg = fastpath::http::tls_config(roots).unwrap_or_else(|e| fail("tls", e));
        let name = rustls::pki_types::ServerName::try_from(host.clone())
            .unwrap_or_else(|e| fail("server name", e));
        Self {
            host,
            region: region.to_owned(),
            addr,
            tls: (cfg, name),
        }
    }
}

/// Spaces requests across every connection of a run.
struct Pacer {
    gap: Duration,
    next: Instant,
}

impl Pacer {
    /// Sleep until the next request may go out.
    fn wait(&mut self) {
        let now = Instant::now();
        if self.next > now {
            std::thread::sleep(self.next - now);
        }
        self.next = self.next.max(Instant::now()) + self.gap;
    }

    /// AWS refused a request: nothing goes out for a while.
    fn back_off(&mut self) {
        self.next = self.next.max(Instant::now() + BACKOFF);
    }
}

fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// The text between `open` and `close` in `body`.
fn between<'a>(body: &'a [u8], open: &[u8], close: &[u8]) -> Option<&'a [u8]> {
    let start = body.windows(open.len()).position(|w| w == open)? + open.len();
    let len = body[start..]
        .windows(close.len())
        .position(|w| w == close)?;
    Some(&body[start..start + len])
}

/// One connection's requests and what came back.
struct Worker {
    fast: Fast,
    call: Call,
    items: i64,
    pacer: Arc<Mutex<Pacer>>,
    /// Pages still wanted.
    left: u32,
    attempts_left: u32,
    started: Instant,
    lat: Vec<u64>,
    rows: u64,
    /// FNV-1a of every decoded row, in order.
    digest: u64,
    statuses: BTreeMap<u16, u64>,
    undecodable: u64,
    first_error: Option<String>,
}

impl Worker {
    fn new(target: &Target, call: Call, items: i64, pages: u32, pacer: &Arc<Mutex<Pacer>>) -> Self {
        Self {
            fast: Fast::signed(
                None,
                target.host.clone(),
                &target.region,
                call.service().1,
                credentials(),
                true,
            ),
            call,
            items,
            pacer: pacer.clone(),
            left: pages,
            attempts_left: pages.saturating_mul(ATTEMPTS_PER_PAGE),
            started: Instant::now(),
            lat: Vec::with_capacity(pages as usize),
            rows: 0,
            digest: 0xcbf2_9ce4_8422_2325,
            statuses: BTreeMap::new(),
            undecodable: 0,
            first_error: None,
        }
    }

    fn next(&mut self, wbuf: &mut Vec<u8>) -> bool {
        if self.left == 0 || self.attempts_left == 0 {
            return false;
        }
        self.attempts_left -= 1;
        self.pacer.lock().expect("pacer").wait();
        // A signature is only good for minutes, so it carries the time of
        // sending, not the time the run began.
        self.fast.date = sigv4::amz_date(now_unix());
        match self.call {
            Call::Page(op) => self.fast.prepare(op, self.items, wbuf),
            Call::Identity => fastpath::write_request(
                wbuf,
                &GET_CALLER_IDENTITY,
                &self.fast.host,
                &self.fast.date,
                b"Action=GetCallerIdentity&Version=2011-06-15",
                self.fast.session.as_deref(),
                &mut self.fast.signer,
            ),
        }
        self.started = Instant::now();
        true
    }

    fn note(&mut self, status: u16, body: &[u8]) {
        if self.first_error.is_none() {
            let shown = String::from_utf8_lossy(&body[..body.len().min(200)]);
            self.first_error = Some(format!("HTTP {status}: {shown}"));
        }
    }

    /// Decode a 200 response; `false` when it is not what was asked for.
    fn decode(&mut self, body: &[u8]) -> bool {
        let Call::Page(op) = self.call else {
            let arn = between(body, b"<Arn>", b"</Arn>");
            self.rows += u64::from(arn.is_some());
            self.digest = fnv(self.digest, arn.unwrap_or_default());
            return arn.is_some();
        };
        let before = self.fast.copy.buf.len();
        let page = Fast::try_decode(op, body, &mut self.fast.copy, &mut self.fast.token);
        if let Some(page) = &page {
            self.rows += u64::from(page.rows);
            self.digest = fnv(self.digest, &self.fast.copy.buf[before..]);
        }
        if page.as_ref().is_none_or(|p| !p.has_token) {
            self.fast.token.clear();
        }
        if self.fast.copy.buf.len() > FLUSH_BYTES {
            self.fast.copy.reset();
        }
        page.is_some()
    }

    fn done(&mut self, status: u16, body: &[u8]) {
        self.lat.push(self.started.elapsed().as_nanos() as u64);
        *self.statuses.entry(status).or_default() += 1;
        if status != 200 {
            // Refused (throttled, say): everyone holds off, then the same
            // page is asked for again.
            self.pacer.lock().expect("pacer").back_off();
            return self.note(status, body);
        }
        if self.decode(body) {
            self.left -= 1;
        } else {
            self.undecodable += 1;
            self.note(status, body);
        }
    }
}

/// When every connection was established, and the CPU time spent by then.
type Ready = (Instant, (Duration, Duration));

struct Outcome {
    workers: Vec<Worker>,
    ready: Option<Ready>,
    errors: Vec<io::Error>,
}

async fn tokio_run(target: &Target, workers: Vec<Worker>) -> Outcome {
    let connecting: Vec<_> = workers
        .iter()
        .map(|_| {
            let (cfg, name) = target.tls.clone();
            tokio::spawn(Conn::connect_tls(target.addr, name, cfg, TIMEOUT))
        })
        .collect();
    let mut conns = Vec::with_capacity(workers.len());
    for task in connecting {
        match task.await.expect("connect task") {
            Ok(conn) => conns.push(conn),
            Err(e) => {
                return Outcome {
                    workers,
                    ready: None,
                    errors: vec![e],
                };
            }
        }
    }
    let ready = (Instant::now(), cpu_time());
    let serving: Vec<_> = workers
        .into_iter()
        .zip(conns)
        .map(|(mut w, mut conn)| {
            tokio::spawn(async move {
                while w.next(&mut conn.wbuf) {
                    match conn.roundtrip().await {
                        Ok((status, body)) => w.done(status, body),
                        Err(e) => return (w, Some(e)),
                    }
                }
                (w, None)
            })
        })
        .collect();
    let mut out = Outcome {
        workers: Vec::with_capacity(serving.len()),
        ready: Some(ready),
        errors: Vec::new(),
    };
    for task in serving {
        let (w, err) = task.await.expect("request task");
        out.workers.push(w);
        out.errors.extend(err);
    }
    out
}

#[cfg(target_os = "linux")]
fn uring_run(target: &Target, workers: Vec<Worker>) -> Outcome {
    struct Run(Vec<Worker>);
    impl fastpath::uring::Handler for Run {
        fn request(&mut self, conn: usize, wbuf: &mut Vec<u8>) -> bool {
            self.0[conn].next(wbuf)
        }
        fn response(&mut self, conn: usize, status: u16, body: &[u8]) {
            self.0[conn].done(status, body);
        }
    }
    let ready = std::cell::Cell::new(None);
    let mut run = Run(workers);
    let result = fastpath::uring::run(
        target.addr,
        run.0.len(),
        Some(target.tls.clone()),
        TIMEOUT,
        &mut run,
        || ready.set(Some((Instant::now(), cpu_time()))),
    );
    Outcome {
        workers: run.0,
        ready: ready.get(),
        errors: result.err().into_iter().collect(),
    }
}

#[cfg(not(target_os = "linux"))]
fn uring_run(_: &Target, _: Vec<Worker>) -> Outcome {
    fail("uring", "io_uring is Linux-only");
}

fn report(io: &str, target: &Target, call: Call, started: Instant, out: Outcome) {
    let ended = (Instant::now(), cpu_time());
    let (ready_at, (u0, s0)) = out.ready.unwrap_or(ended);
    let wall = ended.0 - ready_at;
    let cpu = (ended.1.0 - u0) + (ended.1.1 - s0);
    let mut lat = Vec::new();
    let mut statuses = BTreeMap::new();
    let (mut rows, mut undecodable, mut unfinished) = (0, 0, 0);
    for w in &out.workers {
        lat.extend_from_slice(&w.lat);
        rows += w.rows;
        undecodable += w.undecodable;
        unfinished += u64::from(w.left);
        for (status, n) in &w.statuses {
            *statuses.entry(*status).or_insert(0u64) += n;
        }
    }
    lat.sort_unstable();
    let n = lat.len().max(1) as f64;
    let digest = out.workers.first().map_or(0, |w| w.digest);
    let statuses: Vec<_> = statuses
        .iter()
        .map(|(status, n)| format!("\"{status}\":{n}"))
        .collect();
    let first_error = out.workers.iter().find_map(|w| w.first_error.as_deref());
    let errors: Vec<_> = out
        .errors
        .iter()
        .map(|e| format!("{:?}", e.to_string()))
        .collect();
    println!(
        "{{\"io\":\"{io}\",\"host\":\"{}\",\"ip\":\"{}\",\"op\":\"{}\",\"connections\":{},\"responses\":{},\"statuses\":{{{}}},\"pages_missing\":{unfinished},\"undecodable\":{undecodable},\"rows\":{rows},\"digest\":\"{digest:016x}\",\"digests_agree\":{},\"connect_s\":{:.3},\"wall_s\":{:.3},\"req_per_s\":{:.1},\"cpu_us_per_req\":{:.1},\"p50_ms\":{:.1},\"p95_ms\":{:.1},\"p99_ms\":{:.1},\"transport_errors\":[{}],\"first_error\":{:?}}}",
        target.host,
        target.addr.ip(),
        call.name(),
        out.workers.len(),
        lat.len(),
        statuses.join(","),
        out.workers.iter().all(|w| w.digest == digest),
        (ready_at - started).as_secs_f64(),
        wall.as_secs_f64(),
        lat.len() as f64 / wall.as_secs_f64().max(1e-9),
        cpu.as_secs_f64() * 1e6 / n,
        pct(&lat, 0.50) / 1000.0,
        pct(&lat, 0.95) / 1000.0,
        pct(&lat, 0.99) / 1000.0,
        errors.join(","),
        first_error.unwrap_or(""),
    );
    if !out.errors.is_empty() || unfinished > 0 || undecodable > 0 {
        std::process::exit(1);
    }
}

pub fn main(args: &[String]) {
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let num = |i: usize, what: &str| arg(i).parse::<u32>().unwrap_or_else(|e| fail(what, e));
    let call = Call::parse(arg(1));
    let items = i64::from(num(2, "items"));
    let (conns, pages) = (num(3, "connections"), num(4, "pages-per-connection"));
    let rate = args.get(5).map_or(0, |_| num(5, "requests-per-second"));
    if rate > 0 && conns > 1 {
        fail(
            "requests-per-second",
            "pacing sleeps on the transport's thread, so it takes exactly one connection",
        );
    }
    let target = Target::resolve(call, args.get(6).map_or("us-east-1", String::as_str));
    let pacer = Arc::new(Mutex::new(Pacer {
        gap: Duration::from_secs(1)
            .checked_div(rate)
            .unwrap_or(Duration::ZERO),
        next: Instant::now(),
    }));
    let workers: Vec<_> = (0..conns)
        .map(|_| Worker::new(&target, call, items, pages, &pacer))
        .collect();
    let started = Instant::now();
    let out = match arg(0) {
        "tokio" => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap_or_else(|e| fail("runtime", e))
            .block_on(tokio_run(&target, workers)),
        "uring" => uring_run(&target, workers),
        other => fail("transport must be tokio|uring, got", format!("{other:?}")),
    };
    report(arg(0), &target, call, started, out);
}
