//! One (operation, region) chain: it owns one keep-alive connection, follows
//! pagination tokens to the end, retries transient failures, and hands finished
//! row batches to the writer.

use crate::endpoints::{self, Override, Route};
use crate::retry::{self, MAX_ATTEMPTS, Rng, Verdict};
use fastpath::copy::{CopyBuf, row_prefix};
use fastpath::http::Conn;
use fastpath::sigv4::{self, Credentials};
use fastpath::{OpEntry, RequestParts};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{Semaphore, mpsc, watch};

/// A chain hands its rows to the writer once it has this many bytes.
pub const FLUSH_BYTES: usize = 4 << 20;
/// Starting size of a chain's buffer. It grows as needed, so idle chains stay small.
const INITIAL_BUFFER: usize = 64 << 10;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Pages per chain. Stops a server that keeps returning tokens from looping forever.
const MAX_PAGES: u32 = 50_000;
/// Discovered names kept from one response.
const MAX_CAPTURED: usize = 64;
/// Longest next-page token accepted. Tokens are echoed back, so this bounds the request too.
const MAX_TOKEN: usize = 8 << 10;

/// Sweep-wide stop signal. `Deadline` and `Aborted` stop every chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Run,
    Deadline,
    Aborted,
}

/// What a chain reads out of its responses besides rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capture {
    Nothing,
    /// `<regionName>` values from DescribeRegions.
    RegionNames,
    /// `<Account>` from GetCallerIdentity.
    Account,
}

/// Rows of one or more pages, ready for `COPY`. `bytes` starts with the PGCOPY header.
pub struct Batch {
    pub entry: &'static OpEntry,
    pub bytes: Vec<u8>,
    pub rows: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Error,
    Timeout,
    Aborted,
}

impl Status {
    /// Value stored in the `outcomes.status` column.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Error => "error",
            Status::Timeout => "timeout",
            Status::Aborted => "aborted",
        }
    }
}

/// Everything chains share for one sweep. Cheap to clone.
#[derive(Clone)]
pub struct Shared {
    pub sweep_id: i64,
    pub credentials: Arc<Credentials>,
    /// Required when any route uses TLS.
    pub tls: Option<Arc<rustls::ClientConfig>>,
    pub over: Option<Override>,
    pub request_timeout: Duration,
    pub permits: Arc<Semaphore>,
    pub stop: watch::Receiver<Stop>,
    /// Batches for the writer. `None` discards rows (`--no-db`).
    pub sink: Option<mpsc::Sender<Batch>>,
}

pub struct ChainSpec {
    pub entry: &'static OpEntry,
    pub route: Route,
    pub capture: Capture,
    /// Whether rows and the outcome go to the database. Discovery chains for
    /// operations the user did not select set this to false.
    pub record: bool,
}

pub struct ChainResult {
    pub entry: &'static OpEntry,
    pub region: String,
    pub record: bool,
    pub status: Status,
    pub error_code: Option<String>,
    pub requests: u32,
    pub pages: u32,
    pub rows: u64,
    pub bytes: u64,
    pub retries: u32,
    pub elapsed: Duration,
    /// Values read by `ChainSpec::capture`.
    pub captured: Vec<String>,
}

impl ChainResult {
    fn unstarted(spec: &ChainSpec, status: Status) -> Self {
        Self {
            entry: spec.entry,
            region: spec.route.region.clone(),
            record: spec.record,
            status,
            error_code: None,
            requests: 0,
            pages: 0,
            rows: 0,
            bytes: 0,
            retries: 0,
            elapsed: Duration::ZERO,
            captured: Vec::new(),
        }
    }
}

/// Runs one chain to completion, deadline or abort.
pub async fn run(shared: Shared, spec: ChainSpec) -> ChainResult {
    let mut stop = shared.stop.clone();
    let permit = tokio::select! {
        biased;
        s = stopped(&mut stop) => return ChainResult::unstarted(&spec, stop_status(s)),
        p = shared.permits.clone().acquire_owned() => match p {
            Ok(permit) => permit,
            Err(_) => return ChainResult::unstarted(&spec, Status::Aborted),
        },
    };
    let started = Instant::now();
    let mut chain = Run::new(&shared, spec);
    let outcome = tokio::select! {
        biased;
        s = stopped(&mut stop) => Err(s),
        result = chain.pages() => Ok(result),
    };
    match outcome {
        Ok(result) => chain.set_result(result),
        Err(s) => chain.status = stop_status(s),
    }
    chain.close().await;
    drop(permit);
    chain.finish(started.elapsed())
}

fn stop_status(s: Stop) -> Status {
    match s {
        Stop::Deadline => Status::Timeout,
        Stop::Aborted | Stop::Run => Status::Aborted,
    }
}

/// Resolves once the sweep stops. A dropped sender counts as an abort.
pub async fn stopped(rx: &mut watch::Receiver<Stop>) -> Stop {
    match rx.wait_for(|s| *s != Stop::Run).await {
        Ok(s) => *s,
        Err(_) => Stop::Aborted,
    }
}

/// Why a request attempt failed.
#[derive(Debug)]
enum Failure {
    /// Connection or transport problem; the connection is discarded.
    Transport(io::ErrorKind),
    Http {
        status: u16,
        code: String,
    },
    /// A 2xx body that does not decode, or a response too large to read.
    Malformed,
    /// TLS handshake or certificate failure.
    Tls,
}

impl Failure {
    /// Connect errors: a handshake failure (bad certificate) is not retried.
    fn from_connect(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::InvalidData => Failure::Tls,
            kind => Failure::Transport(kind),
        }
    }

    fn from_io(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::InvalidData => Failure::Malformed,
            kind => Failure::Transport(kind),
        }
    }

    fn retryable(&self) -> bool {
        match self {
            Failure::Transport(_) => true,
            Failure::Http { status, code } => retry::classify(*status, code) == Verdict::Retry,
            Failure::Malformed | Failure::Tls => false,
        }
    }

    fn code(&self) -> String {
        match self {
            Failure::Transport(io::ErrorKind::TimedOut) => "RequestTimeout".to_owned(),
            Failure::Transport(_) => "ConnectionError".to_owned(),
            Failure::Http { code, .. } => code.clone(),
            Failure::Malformed => "MalformedResponse".to_owned(),
            Failure::Tls => "TlsError".to_owned(),
        }
    }
}

/// Mutable state of one chain.
struct Run {
    entry: &'static OpEntry,
    route: Route,
    region: String,
    capture: Capture,
    record: bool,
    over: Option<Override>,
    tls: Option<Arc<rustls::ClientConfig>>,
    request_timeout: Duration,
    sink: Option<mpsc::Sender<Batch>>,
    signer: sigv4::Signer,
    session: Option<String>,
    prefix: Vec<u8>,
    rng: Rng,
    conn: Option<Conn>,
    req: RequestParts,
    /// Next-page token; empty when the chain has no more pages.
    token: Vec<u8>,
    /// Scratch the decoder writes the following token into.
    next_token: Vec<u8>,
    buf: CopyBuf,
    status: Status,
    error_code: Option<String>,
    requests: u32,
    pages: u32,
    rows: u64,
    bytes: u64,
    retries: u32,
    captured: Vec<String>,
}

impl Run {
    fn new(shared: &Shared, spec: ChainSpec) -> Self {
        let creds = Credentials {
            access_key_id: shared.credentials.access_key_id.clone(),
            secret_access_key: shared.credentials.secret_access_key.clone(),
            session_token: shared.credentials.session_token.clone(),
        };
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
            .unwrap_or(0);
        let entry = spec.entry;
        let record = spec.record;
        let sink = if record { shared.sink.clone() } else { None };
        Self {
            entry,
            region: spec.route.region.clone(),
            capture: spec.capture,
            record,
            over: shared.over.clone(),
            tls: shared.tls.clone(),
            request_timeout: shared.request_timeout,
            sink,
            signer: sigv4::Signer::new(creds, &spec.route.signing_region, entry.meta.signing_name),
            session: shared.credentials.session_token.clone(),
            prefix: row_prefix(shared.sweep_id, &spec.route.region),
            rng: Rng::new(seed),
            conn: None,
            req: RequestParts::default(),
            token: Vec::new(),
            next_token: Vec::new(),
            buf: CopyBuf::with_capacity(INITIAL_BUFFER),
            status: Status::Ok,
            error_code: None,
            requests: 0,
            pages: 0,
            rows: 0,
            bytes: 0,
            retries: 0,
            captured: Vec::new(),
            route: spec.route,
        }
    }

    /// Fetches every page. The result is the chain's outcome.
    async fn pages(&mut self) -> Result<(), String> {
        loop {
            let token = (!self.token.is_empty()).then_some(self.token.as_slice());
            (self.entry.encode_request)(token, &mut self.req);
            let more = self.fetch_page().await.map_err(|f| f.code())?;
            if !more {
                return Ok(());
            }
            if self.pages >= MAX_PAGES {
                return Err("TooManyPages".to_owned());
            }
            if self.buf.buf.len() >= FLUSH_BYTES {
                self.flush().await?;
            }
        }
    }

    fn set_result(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => self.status = Status::Ok,
            Err(code) => {
                self.status = Status::Error;
                self.error_code = Some(code);
            }
        }
    }

    /// One page with retries. `Ok(true)` when another page follows.
    async fn fetch_page(&mut self) -> Result<bool, Failure> {
        let mut retries = 0_u32;
        loop {
            match self.attempt().await {
                Ok(more) => return Ok(more),
                Err(failure) => {
                    let attempts_left = retries + 1 < MAX_ATTEMPTS;
                    if !failure.retryable() || !attempts_left {
                        return Err(failure);
                    }
                    retries += 1;
                    self.retries += 1;
                    let ceiling = retry::backoff_ceiling(retries);
                    tokio::time::sleep(retry::jittered(ceiling, self.rng.next_u64())).await;
                }
            }
        }
    }

    /// One signed request and its response.
    async fn attempt(&mut self) -> Result<bool, Failure> {
        self.requests += 1;
        let mut conn = match self.conn.take() {
            Some(conn) => conn,
            None => self.connect().await.map_err(Failure::from_connect)?,
        };
        let amz = sigv4::amz_date(now_unix());
        fastpath::write_parts(
            &mut conn.wbuf,
            &self.entry.meta,
            &self.req,
            &self.route.host,
            &amz,
            self.session.as_deref(),
            &mut self.signer,
        );
        let outcome = match conn.roundtrip().await {
            Ok((status, body)) => self.handle(status, body),
            Err(e) => Err(Failure::from_io(e)),
        };
        if !matches!(outcome, Err(Failure::Transport(_))) {
            self.conn = Some(conn);
        }
        outcome
    }

    fn handle(&mut self, status: u16, body: &[u8]) -> Result<bool, Failure> {
        self.bytes += body.len() as u64;
        if !(200..300).contains(&status) {
            return Err(Failure::Http {
                status,
                code: retry::error_code(status, body),
            });
        }
        let more = self.decode(body)?;
        match self.capture {
            Capture::Nothing => {}
            Capture::RegionNames => {
                capture_all(body, b"<regionName>", b"</regionName>", &mut self.captured);
                self.captured.retain(|r| endpoints::valid_region(r));
            }
            Capture::Account => {
                if let Some(id) = between(body, b"<Account>", b"</Account>")
                    && id.len() == 12
                    && id.bytes().all(|b| b.is_ascii_digit())
                {
                    self.captured.clear();
                    self.captured.push(id.to_owned());
                }
            }
        }
        Ok(more)
    }

    /// Decodes one page into the buffer. A page that fails is removed again, so the buffer
    /// never holds half a page.
    fn decode(&mut self, body: &[u8]) -> Result<bool, Failure> {
        let (bytes_before, rows_before) = (self.buf.buf.len(), self.buf.rows);
        let page =
            (self.entry.decode_page)(body, &mut self.buf, &mut self.next_token, &self.prefix);
        let page = match page {
            Ok(page) => page,
            Err(_) => {
                self.buf.buf.truncate(bytes_before);
                self.buf.rows = rows_before;
                return Err(Failure::Malformed);
            }
        };
        if self.next_token.len() > MAX_TOKEN {
            self.buf.buf.truncate(bytes_before);
            self.buf.rows = rows_before;
            return Err(Failure::Malformed);
        }
        self.pages += 1;
        std::mem::swap(&mut self.token, &mut self.next_token);
        let more = page.has_token && !self.token.is_empty();
        if !more {
            self.token.clear();
        }
        Ok(more)
    }

    async fn connect(&self) -> io::Result<Conn> {
        let authority = endpoints::connect_authority(&self.route, self.over.as_ref());
        let use_tls = self.over.as_ref().is_none_or(|o| o.tls);
        let timeout = self.request_timeout;
        let connect = async {
            let addr = resolve(&authority).await?;
            if use_tls {
                let cfg = self
                    .tls
                    .clone()
                    .ok_or_else(|| io::Error::other("no TLS configuration"))?;
                let name = rustls::pki_types::ServerName::try_from(self.route.host.clone())
                    .map_err(io::Error::other)?;
                Conn::connect_tls(addr, name, cfg, timeout).await
            } else {
                Conn::connect(addr, timeout).await
            }
        };
        match tokio::time::timeout(CONNECT_TIMEOUT, connect).await {
            Ok(result) => result,
            Err(_) => Err(io::ErrorKind::TimedOut.into()),
        }
    }

    /// Hands the buffered rows to the writer. Rows count as sent only once the writer took them.
    async fn flush(&mut self) -> Result<(), String> {
        let rows = self.buf.rows;
        if rows == 0 {
            self.buf.reset();
            return Ok(());
        }
        let full = std::mem::replace(&mut self.buf, CopyBuf::with_capacity(INITIAL_BUFFER));
        if let Some(sink) = &self.sink {
            let batch = Batch {
                entry: self.entry,
                bytes: full.buf,
                rows,
            };
            sink.send(batch)
                .await
                .map_err(|_| "SinkClosed".to_owned())?;
        }
        self.rows += rows;
        Ok(())
    }

    /// Flushes what is left after the page loop ended or was interrupted.
    async fn close(&mut self) {
        self.conn = None;
        if let Err(code) = self.flush().await
            && self.status == Status::Ok
        {
            self.status = Status::Error;
            self.error_code = Some(code);
        }
    }

    fn finish(self, elapsed: Duration) -> ChainResult {
        ChainResult {
            entry: self.entry,
            region: self.region,
            record: self.record,
            status: self.status,
            error_code: self.error_code,
            requests: self.requests,
            pages: self.pages,
            rows: self.rows,
            bytes: self.bytes,
            retries: self.retries,
            elapsed,
            captured: self.captured,
        }
    }
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

/// First address of `authority`, IPv4 preferred.
async fn resolve(authority: &str) -> io::Result<SocketAddr> {
    let addrs: Vec<SocketAddr> = tokio::net::lookup_host(authority).await?.collect();
    addrs
        .iter()
        .find(|a| a.is_ipv4())
        .or(addrs.first())
        .copied()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no address for host"))
}

fn between<'a>(body: &'a [u8], open: &[u8], close: &[u8]) -> Option<&'a str> {
    let start = find(body, open)? + open.len();
    let len = find(&body[start..], close)?;
    std::str::from_utf8(&body[start..start + len]).ok()
}

fn capture_all(body: &[u8], open: &[u8], close: &[u8], out: &mut Vec<String>) {
    let mut rest = body;
    while out.len() < MAX_CAPTURED {
        let Some(start) = find(rest, open) else { break };
        let after = &rest[start + open.len()..];
        let Some(len) = find(after, close) else { break };
        if let Ok(value) = std::str::from_utf8(&after[..len]) {
            out.push(value.trim().to_owned());
        }
        rest = &after[len + close.len()..];
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fastpath::copy::HEADER;
    use std::net::SocketAddr;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    const PAGE_1: &str = r#"{"repositories":[{"repositoryArn":"arn:aws:ecr:us-east-1:123456789012:repository/a","registryId":"123456789012","repositoryName":"a","repositoryUri":"x/a","createdAt":1700000000.5,"imageTagMutability":"MUTABLE"},{"repositoryName":"b\"q\\","createdAt":1700000001}],"nextToken":"tok1"}"#;
    const PAGE_2: &str = r#"{"repositories":[{"repositoryName":"c"}]}"#;
    const THROTTLED: &str = r#"{"__type":"ServiceUnavailable","message":"busy"}"#;
    const DENIED: &str = r#"{"__type":"AccessDeniedException","message":"no"}"#;

    fn ecr_describe() -> &'static OpEntry {
        fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| {
                e.meta.operation == "DescribeRepositories"
                    && e.meta.service_endpoint_prefix == "api.ecr"
            })
            .expect("ecr DescribeRepositories")
    }

    fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
        hay.windows(needle.len()).position(|w| w == needle)
    }

    /// Reads one request (head and Content-Length body) from a keep-alive connection.
    async fn read_request(sock: &mut TcpStream, buf: &mut Vec<u8>) -> Vec<u8> {
        loop {
            if let Some(end) = find(buf, b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..end]).to_ascii_lowercase();
                let len = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if buf.len() >= end + 4 + len {
                    let body = buf[end + 4..end + 4 + len].to_vec();
                    buf.drain(..end + 4 + len);
                    return body;
                }
            }
            let mut chunk = [0_u8; 4096];
            let n = sock.read(&mut chunk).await.expect("read");
            assert!(n > 0, "client closed early");
            buf.extend_from_slice(&chunk[..n]);
        }
    }

    /// Serves `script` in order on one connection and returns the request bodies it saw.
    async fn serve(listener: TcpListener, script: Vec<(u16, &'static str)>) -> Vec<String> {
        let (mut sock, _) = listener.accept().await.expect("accept");
        let mut buf = Vec::new();
        let mut seen = Vec::new();
        for (status, body) in script {
            let request = read_request(&mut sock, &mut buf).await;
            seen.push(String::from_utf8_lossy(&request).into_owned());
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            sock.write_all(head.as_bytes()).await.expect("write head");
            sock.write_all(body.as_bytes()).await.expect("write body");
        }
        seen
    }

    fn shared(
        addr: SocketAddr,
        stop: watch::Receiver<Stop>,
        sink: Option<mpsc::Sender<Batch>>,
    ) -> Shared {
        Shared {
            sweep_id: 9,
            credentials: Arc::new(Credentials {
                access_key_id: "AKIDEXAMPLE".into(),
                secret_access_key: "secret".into(),
                session_token: None,
            }),
            tls: None,
            over: Some(Override {
                tls: false,
                authority: addr.to_string(),
            }),
            request_timeout: Duration::from_secs(5),
            permits: Arc::new(Semaphore::new(4)),
            stop,
            sink,
        }
    }

    fn spec(entry: &'static OpEntry) -> ChainSpec {
        ChainSpec {
            entry,
            route: endpoints::routes(&entry.meta, &["us-east-1".to_owned()]).remove(0),
            capture: Capture::Nothing,
            record: true,
        }
    }

    #[tokio::test]
    async fn pages_follow_the_token_and_a_503_is_retried_once() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(
            listener,
            vec![(503, THROTTLED), (200, PAGE_1), (200, PAGE_2)],
        ));
        let (tx, mut rx) = mpsc::channel(8);
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let result = run(shared(addr, stop_rx, Some(tx)), spec(ecr_describe())).await;

        assert_eq!(result.status, Status::Ok, "{:?}", result.error_code);
        assert_eq!(result.pages, 2);
        assert_eq!(result.retries, 1);
        assert_eq!(result.requests, 3);
        assert_eq!(result.rows, 3);
        assert!(result.bytes > 0);

        let batch = rx.recv().await.expect("one batch for the chain");
        assert_eq!(batch.rows, 3);
        assert!(
            batch.bytes.starts_with(HEADER),
            "batch starts with the PGCOPY header"
        );
        assert!(rx.recv().await.is_none(), "the chain sent one batch");

        let seen = server.await.expect("server");
        assert_eq!(seen.len(), 3);
        assert!(
            seen[1].contains("\"nextToken\":\"tok1\"")
                || seen[2].contains("\"nextToken\":\"tok1\""),
            "{seen:?}"
        );
        assert!(
            !seen[0].contains("nextToken"),
            "first page has no token: {}",
            seen[0]
        );
    }

    #[tokio::test]
    async fn a_non_retryable_error_ends_the_chain_with_its_code() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(listener, vec![(400, DENIED)]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let result = run(shared(addr, stop_rx, None), spec(ecr_describe())).await;

        assert_eq!(result.status, Status::Error);
        assert_eq!(result.error_code.as_deref(), Some("AccessDeniedException"));
        assert_eq!(result.requests, 1);
        assert_eq!(result.retries, 0);
        assert_eq!(result.rows, 0);
        server.await.expect("server");
    }

    #[tokio::test]
    async fn the_deadline_ends_a_silent_chain_as_a_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        // Accepts and reads the request, then never answers.
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut buf = Vec::new();
            let _ = read_request(&mut sock, &mut buf).await;
            tokio::time::sleep(Duration::from_secs(5)).await;
        });
        let (stop_tx, stop_rx) = watch::channel(Stop::Run);
        let (tx, mut rx) = mpsc::channel(8);
        let chain = tokio::spawn(run(shared(addr, stop_rx, Some(tx)), spec(ecr_describe())));
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop_tx.send(Stop::Deadline).expect("send");
        let result = chain.await.expect("chain");
        assert_eq!(result.status, Status::Timeout);
        assert_eq!(result.rows, 0);
        assert!(
            rx.recv().await.is_none(),
            "nothing was decoded, so nothing was sent"
        );
        server.abort();
    }

    #[test]
    fn region_names_and_account_are_read_from_responses() {
        let mut regions = Vec::new();
        capture_all(
            b"<DescribeRegionsResponse><regionInfo><item><regionName>us-east-1</regionName></item><item><regionName>eu-west-1 </regionName></item><item><regionName>BAD NAME</regionName></item></regionInfo></DescribeRegionsResponse>",
            b"<regionName>",
            b"</regionName>",
            &mut regions,
        );
        regions.retain(|r| endpoints::valid_region(r));
        assert_eq!(regions, ["us-east-1", "eu-west-1"]);
        assert_eq!(
            between(b"<GetCallerIdentityResponse><Account>123456789012</Account></GetCallerIdentityResponse>", b"<Account>", b"</Account>"),
            Some("123456789012")
        );
    }

    #[test]
    fn a_failed_decode_leaves_no_partial_row_in_the_buffer() {
        let entry = ecr_describe();
        let mut run = Run::new(
            &shared(
                "127.0.0.1:9".parse().expect("addr"),
                watch::channel(Stop::Run).1,
                None,
            ),
            spec(entry),
        );
        let before = run.buf.buf.len();
        let err = run.decode(br#"{"repositories":[{"repositoryName":"ok"}"#);
        assert!(matches!(err, Err(Failure::Malformed)));
        assert_eq!(run.buf.buf.len(), before);
        assert_eq!(run.buf.rows, 0);
    }
}
