mod coverage;
use super::{FLUSH_BYTES, Fast, Op, TIMEOUT, cpu_time, now_unix, pct};
use coverage::Coverage;
use fastpath::http::Conn;
use fastpath::sigv4;
use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::{Instant, sleep_until};

const BACKOFF: Duration = Duration::from_millis(500);
const ATTEMPTS_PER_PAGE: u32 = 4;

const GET_CALLER_IDENTITY: fastpath::OpMeta = fastpath::OpMeta {
    operation: "GetCallerIdentity",
    method: "POST",
    path: "/",
    target: None,
    content_type: "application/x-www-form-urlencoded",
    service_endpoint_prefix: "sts",
    signing_name: "sts",
    protocol: "awsQuery",
    paginated: false,
    max_page_size: None,
    table: "sts_get_caller_identity",
    shard: None,
};

#[derive(Clone, Copy)]
enum Call {
    Page(Op),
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

struct Pacer {
    gap: Duration,
    next: Instant,
    cooldown_until: Instant,
}

impl Pacer {
    fn back_off(&mut self) {
        self.back_off_for(BACKOFF);
    }

    fn back_off_for(&mut self, duration: Duration) {
        self.cooldown_until = self.cooldown_until.max(Instant::now() + duration);
    }

    async fn wait(pacer: &Arc<Mutex<Self>>) {
        loop {
            // Claim only a slot that can be used now. A shared throttle can
            // otherwise collapse several pre-booked slots onto the same wake.
            let deadline = {
                let mut p = pacer.lock().expect("pacer");
                let now = Instant::now();
                let deadline = p.next.max(p.cooldown_until);
                if deadline <= now {
                    p.next = now + p.gap;
                    return;
                }
                deadline
            };
            sleep_until(deadline).await;
        }
    }
}

fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn between<'a>(body: &'a [u8], open: &[u8], close: &[u8]) -> Option<&'a [u8]> {
    let start = body.windows(open.len()).position(|w| w == open)? + open.len();
    let len = body[start..]
        .windows(close.len())
        .position(|w| w == close)?;
    Some(&body[start..start + len])
}

struct Worker {
    fast: Fast,
    call: Call,
    items: i64,
    pacer: Arc<Mutex<Pacer>>,
    left: u32,
    attempts_left: u32,
    started: Instant,
    lat: Vec<u64>,
    rows: u64,
    first_page_attempts: u64,
    digest: u64,
    statuses: BTreeMap<u16, u64>,
    undecodable: u64,
    first_error: Option<String>,
    coverage: Option<Coverage>,
}

impl Worker {
    fn new(fast: Fast, call: Call, items: i64, pages: u32, pacer: &Arc<Mutex<Pacer>>) -> Self {
        Self {
            fast,
            call,
            items,
            pacer: pacer.clone(),
            left: pages,
            attempts_left: pages.saturating_mul(ATTEMPTS_PER_PAGE),
            started: Instant::now(),
            lat: Vec::with_capacity(pages as usize),
            rows: 0,
            first_page_attempts: 0,
            digest: 0xcbf2_9ce4_8422_2325,
            statuses: BTreeMap::new(),
            undecodable: 0,
            first_error: None,
            coverage: None,
        }
    }

    async fn next(&mut self, wbuf: &mut Vec<u8>) -> bool {
        if self.left == 0 || self.attempts_left == 0 {
            return false;
        }
        self.attempts_left -= 1;
        Pacer::wait(&self.pacer).await;
        self.fast.date = sigv4::amz_date(now_unix());
        match self.call {
            Call::Page(op) => {
                if self.fast.token.is_empty() {
                    self.first_page_attempts = self.first_page_attempts.saturating_add(1);
                }
                self.fast.prepare(op, self.items, wbuf);
            }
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

    fn decode(&mut self, body: &[u8]) -> bool {
        let Call::Page(op) = self.call else {
            let arn = between(body, b"<Arn>", b"</Arn>");
            self.rows += u64::from(arn.is_some());
            self.digest = fnv(self.digest, arn.unwrap_or_default());
            return arn.is_some();
        };
        let before = self.fast.copy.buf.len();
        let page = Fast::try_decode(
            op,
            body,
            &mut self.fast.copy,
            &mut self.fast.token,
            &self.fast.prefix,
        );
        if let Some(coverage) = &mut self.coverage {
            let Some(decoded) = &page else {
                self.attempts_left = 0;
                return false;
            };
            if coverage
                .observe(&self.fast.copy.buf[before..], decoded.rows)
                .is_none()
                || (decoded.has_token && self.fast.token.is_empty())
            {
                self.attempts_left = 0;
                return false;
            }
            coverage.terminal = !decoded.has_token;
        }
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
            self.pacer.lock().expect("pacer").back_off();
            return self.note(status, body);
        }
        if self.decode(body) {
            self.left -= 1;
            if self.coverage.as_ref().is_some_and(|c| c.terminal) {
                self.left = 0;
            }
        } else {
            self.undecodable += 1;
            self.note(status, body);
        }
    }
}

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
                while w.next(&mut conn.wbuf).await {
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

fn report(target: &Target, call: Call, started: Instant, out: Outcome) {
    let ended = (Instant::now(), cpu_time());
    let (ready_at, (u0, s0)) = out.ready.unwrap_or(ended);
    let wall = ended.0 - ready_at;
    let cpu = (ended.1.0 - u0) + (ended.1.1 - s0);
    let mut lat = Vec::new();
    let mut statuses = BTreeMap::new();
    let (mut rows, mut undecodable, mut unfinished) = (0, 0, 0);
    let mut first_page_attempts = 0_u64;
    for w in &out.workers {
        lat.extend_from_slice(&w.lat);
        rows += w.rows;
        first_page_attempts = first_page_attempts.saturating_add(w.first_page_attempts);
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
    let coverage = out.workers.first().and_then(|w| w.coverage.as_ref());
    let verified =
        coverage.is_some_and(Coverage::verified) && out.errors.is_empty() && undecodable == 0;
    let mode = coverage.map_or_else(
        || r#""sampling_mode":"fixed_responses","unique_coverage_verified":false"#.to_owned(),
        |c| format!(r#""sampling_mode":"coverage","unique_coverage_verified":{verified},"terminal":{},"missing":{},"duplicates":{},"unexpected":{}"#, c.terminal, c.missing, c.duplicates, c.unexpected),
    );
    println!(
        "{{\"host\":\"{}\",\"ip\":\"{}\",\"op\":\"{}\",\"connections\":{},\"responses\":{},\"statuses\":{{{}}},\"pages_missing\":{unfinished},\"undecodable\":{undecodable},\"rows\":{rows},{mode},\"first_page_attempts\":{first_page_attempts},\"digest\":\"{digest:016x}\",\"digests_agree\":{},\"connect_s\":{:.3},\"wall_s\":{:.3},\"req_per_s\":{:.1},\"cpu_us_per_req\":{:.1},\"p50_ms\":{:.1},\"p95_ms\":{:.1},\"p99_ms\":{:.1},\"transport_errors\":[{}],\"first_error\":{:?}}}",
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
    if !out.errors.is_empty()
        || unfinished > 0
        || undecodable > 0
        || (coverage.is_some() && !verified)
    {
        std::process::exit(1);
    }
}

pub fn main(args: &[String]) {
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let num = |i: usize, what: &str| arg(i).parse::<u32>().unwrap_or_else(|e| fail(what, e));
    let call = Call::parse(arg(0));
    let items = i64::from(num(1, "items"));
    let (conns, pages) = (num(2, "connections"), num(3, "pages-per-connection"));
    let rate = args.get(4).map_or(0, |_| num(4, "requests-per-second"));
    let region = args.get(5).map_or("us-east-1", String::as_str);
    let mut coverage = if args.len() > 6 {
        if args.len() != 8
            || arg(6) != "--coverage"
            || conns != 1
            || !(1..=100_000).contains(&pages)
            || !matches!(call, Call::Page(Op::Resources))
        {
            fail(
                "coverage",
                "expected resources ITEMS 1 PAGE_CAP RATE REGION --coverage PATH",
            );
        }
        Some(Coverage::load(arg(7), region).unwrap_or_else(|e| fail("coverage", e)))
    } else {
        None
    };
    let target = Target::resolve(call, region);
    let now = Instant::now();
    let pacer = Arc::new(Mutex::new(Pacer {
        gap: Duration::from_secs(1)
            .checked_div(rate)
            .unwrap_or(Duration::ZERO),
        next: now,
        cooldown_until: now,
    }));
    let workers: Vec<_> = (0..conns)
        .map(|_| {
            let fast = Fast::signed(
                None,
                target.host.clone(),
                &target.region,
                call.service().1,
                credentials(),
                true,
            );
            let mut worker = Worker::new(fast, call, items, pages, &pacer);
            worker.coverage = coverage.take();
            worker
        })
        .collect();
    let started = Instant::now();
    let out = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|e| fail("runtime", e))
        .block_on(tokio_run(&target, workers));
    report(&target, call, started, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn coverage_requires_exact_identities_and_stops_at_terminal() {
        let pacer = Arc::new(Mutex::new(Pacer {
            gap: Duration::ZERO,
            next: Instant::now(),
            cooldown_until: Instant::now(),
        }));
        let manifest = "ListResources\twest\tunfiltered\n1\twest\tarn:a\n2\teast\tarn:b";
        assert!(Coverage::parse(manifest, "wrong").is_err());
        assert!(Coverage::parse(&format!("{manifest}\n2\teast\tarn:b"), "west").is_err());
        let mut req = Vec::new();
        for first in ["arn:a", "arn:c", "arn:b", "terminal"] {
            let fast = Fast::new(None, "127.0.0.1".to_owned(), true);
            let mut worker = Worker::new(fast, Call::Page(Op::Resources), 1, 3, &pacer);
            worker.coverage = Some(Coverage::parse(manifest, "west").unwrap());
            if first != "terminal" {
                let (owner, region) = if first == "arn:b" {
                    ("2", "east")
                } else {
                    ("1", "west")
                };
                let page = format!(
                    r#"{{"Resources":[{{"Arn":"{first}","OwningAccountId":"{owner}","Region":"{region}"}}],"NextToken":"more"}}"#
                );
                assert!(worker.next(&mut req).await);
                worker.done(200, page.as_bytes());
                assert!(!worker.coverage.as_ref().unwrap().verified());
            }
            assert!(worker.next(&mut req).await);
            worker.done(
                200,
                br#"{"Resources":[{"Arn":"arn:b","OwningAccountId":"2","Region":"east"}]}"#,
            );
            assert!(!worker.next(&mut req).await);
            assert_eq!(worker.first_page_attempts, 1);
            let c = worker.coverage.unwrap();
            assert!(c.terminal);
            assert_eq!(c.verified(), first == "arn:a");
            assert_eq!(c.missing, usize::from(first != "arn:a"));
            assert_eq!(c.duplicates, u64::from(first == "arn:b"));
            assert_eq!(c.unexpected, u64::from(first == "arn:c"));
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn fixed_response_sampling_restarts_without_claiming_unique_coverage() {
        let pacer = Arc::new(Mutex::new(Pacer {
            gap: Duration::ZERO,
            next: Instant::now(),
            cooldown_until: Instant::now(),
        }));
        let fast = Fast::new(None, "127.0.0.1".to_owned(), true);
        let mut worker = Worker::new(fast, Call::Page(Op::Resources), 1, 3, &pacer);
        let mut request = Vec::new();

        assert!(worker.next(&mut request).await);
        let first_body = worker.fast.body.clone();
        worker.done(200, fixtures::list_resources(1, 0).as_bytes());
        assert_eq!(worker.first_page_attempts, 1);
        assert!(!worker.fast.token.is_empty());

        assert!(worker.next(&mut request).await);
        assert_ne!(worker.fast.body, first_body);
        worker.done(
            200,
            fixtures::list_resources(1, fixtures::PAGES - 1).as_bytes(),
        );
        assert_eq!(worker.first_page_attempts, 1);
        assert!(worker.fast.token.is_empty());

        assert!(worker.next(&mut request).await);
        assert_eq!(worker.fast.body, first_body);
        assert_eq!(worker.first_page_attempts, 2);
        worker.done(200, fixtures::list_resources(1, 0).as_bytes());
        assert_eq!(worker.rows, 3);
        assert_eq!(worker.undecodable, 0);
        assert!(!worker.next(&mut request).await);
    }

    #[tokio::test(start_paused = true)]
    async fn zero_rate_wait_is_unpaced_and_does_not_block_executor_progress() {
        let now = Instant::now();
        let pacer = Arc::new(Mutex::new(Pacer {
            gap: Duration::ZERO,
            next: now,
            cooldown_until: now,
        }));
        let started = Instant::now();
        Pacer::wait(&pacer).await;
        assert!(started.elapsed() < Duration::from_millis(20));
        assert_eq!(pacer.lock().expect("pacer").gap, Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn timer_wait_yields_and_rechecks_a_throttle_added_while_waiting() {
        let now = Instant::now();
        let pacer = Arc::new(Mutex::new(Pacer {
            gap: Duration::from_millis(20),
            next: now,
            cooldown_until: now,
        }));
        let started = Instant::now();
        Pacer::wait(&pacer).await; // The first request is immediately eligible.
        let waiting = Pacer::wait(&pacer);
        tokio::pin!(waiting);
        tokio::select! {
            () = &mut waiting => panic!("paced request skipped its slot"),
            () = tokio::time::sleep(Duration::from_millis(2)) => {}
        }
        let extended_at = Instant::now();
        pacer
            .lock()
            .expect("pacer")
            .back_off_for(Duration::from_millis(40));
        waiting.await;
        assert!(started.elapsed() >= Duration::from_millis(35));
        assert!(pacer.lock().expect("pacer").cooldown_until <= Instant::now());
        assert!(extended_at.elapsed() < Duration::from_millis(200));
    }

    #[tokio::test(start_paused = true)]
    async fn shared_cooldown_does_not_release_a_burst() {
        let now = Instant::now();
        let pacer = Arc::new(Mutex::new(Pacer {
            gap: Duration::from_millis(20),
            next: now,
            cooldown_until: now + Duration::from_millis(100),
        }));
        tokio::join!(
            Pacer::wait(&pacer),
            Pacer::wait(&pacer),
            Pacer::wait(&pacer)
        );
        assert!(now.elapsed() >= Duration::from_millis(140));
    }

    #[test]
    fn concurrent_backoffs_only_extend_the_shared_cooldown() {
        let now = Instant::now();
        let mut pacer = Pacer {
            gap: Duration::ZERO,
            next: now,
            cooldown_until: now,
        };
        pacer.back_off_for(Duration::from_millis(30));
        let first = pacer.cooldown_until;
        pacer.back_off_for(Duration::from_millis(5));
        assert_eq!(pacer.cooldown_until, first);
        pacer.back_off_for(Duration::from_millis(60));
        assert!(pacer.cooldown_until > first);
    }
}
