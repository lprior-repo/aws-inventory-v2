//! One (operation, region) chain: it owns one keep-alive connection, follows
//! pagination tokens to the end, retries transient failures, and hands finished
//! row batches to the writer.

use crate::creds::now_unix;
use crate::endpoints::{self, Override, Route};
use crate::lane::{Admission, Lane, Lanes};
use crate::pool::{Checkout, ConnPool, CreditedConn, HostKey};
use crate::retry::{self, MAX_ATTEMPTS, Rng, Verdict};
use crate::shard::{Narrow, Slice, apply_narrow};
use crate::verify::{Seen, VerifierBudget, Verify};
use fastpath::copy::{CopyBuf, HEADER, any_tuple_field_greater, retain_tuples_where, row_prefix};
use fastpath::http::Conn;
use fastpath::sigv4::{self, Credentials};
use fastpath::{OpEntry, RequestParts};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
#[cfg(test)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{OnceCell, OwnedSemaphorePermit, Semaphore, watch};

/// Budget is taken in steps of this many units (256 KiB), so chains do not contend per page.
const RESERVE_STEP_UNITS: usize = 256;
/// Total size of next-page tokens one chain remembers for repeat detection.
const TOKEN_HISTORY_BYTES: usize = 32 << 20;
/// Failure code of a chain stopped by the sweep. Its outcome comes from the stop signal.
const STOPPED: &str = "Stopped";

/// A chain hands its rows to the writer once its buffer reaches this size.
pub const FLUSH_BYTES: usize = 1 << 20;
/// Starting capacity of a chain's buffer. Buffers come from the pool when one is free.
const INITIAL_BUFFER: usize = 64 << 10;
/// Buffers kept for reuse.
const POOL_MAX: usize = 64;
/// Budget accounting unit: budget permits are KiB.
const BUDGET_UNIT: usize = 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a page waits for refreshed credentials after they were refused as expired.
const CREDS_REFRESH_WAIT: Duration = Duration::from_secs(30);
/// One name lookup, including its own retries, is bounded by this.
const DNS_TIMEOUT: Duration = Duration::from_secs(5);
/// Failure code of a chain whose host name does not exist: the service is not offered there.
/// Its outcome is `unavailable`, which counts as a complete scope with no rows.
pub const NOT_OFFERED: &str = "DnsNotFound";
/// Error code of a chain stopped by its wall-clock budget.
pub const CHAIN_BUDGET: &str = "ChainBudget";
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
    /// Held until the writer has finished this batch, so the budget counts memory in flight.
    pub budget: Option<OwnedSemaphorePermit>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Error,
    Timeout,
    Aborted,
    /// The service is not offered in this region (the endpoint does not exist).
    /// Not a failure: the scope is complete and has no rows.
    Unavailable,
}

impl Status {
    /// Value stored in the `outcomes.status` column.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Error => "error",
            Status::Timeout => "timeout",
            Status::Aborted => "aborted",
            Status::Unavailable => "unavailable",
        }
    }

    /// Whether the chain's scope is complete: its rows (possibly none) are current.
    pub fn scope_complete(self) -> bool {
        matches!(self, Status::Ok | Status::Unavailable)
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A poisoned lock still holds plain data; keep using it rather than panic.
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Reusable row buffers. Writers return buffers after their COPY completes.
#[derive(Default)]
pub struct BufferPool {
    free: Mutex<Vec<Vec<u8>>>,
}

impl BufferPool {
    /// An empty buffer that starts with the PGCOPY header.
    pub fn take(&self) -> CopyBuf {
        let mut buf = lock(&self.free)
            .pop()
            .unwrap_or_else(|| Vec::with_capacity(INITIAL_BUFFER));
        buf.clear();
        buf.extend_from_slice(HEADER);
        CopyBuf { buf, rows: 0 }
    }

    /// Returns a buffer for reuse. Buffers beyond the pool size are dropped.
    pub fn give(&self, mut buf: Vec<u8>) {
        buf.clear();
        let mut free = lock(&self.free);
        if free.len() < POOL_MAX {
            free.push(buf);
        }
    }
}

/// What a lookup established.
#[derive(Clone, Copy, Debug)]
enum Resolved {
    Addr(SocketAddr),
    /// The resolver confirmed the name does not exist.
    Absent,
    /// The final attempt failed for a reason that may pass. Never cached: the next
    /// chain that needs the host looks it up again.
    Failed(io::ErrorKind),
}

/// Why a chain could not resolve its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsError {
    NotFound,
    /// Resolver trouble that survived every attempt (SERVFAIL, EAI_AGAIN, a timeout).
    Transient(io::ErrorKind),
}

/// Resolved addresses for each authority, looked up once per sweep. A transient
/// failure is retried up to [`retry::DNS_ATTEMPTS`] times inside the lookup. Only the
/// answers (an address, or NXDOMAIN) are cached for the sweep; a failed lookup is not,
/// so a later chain tries again. Concurrent callers for one name wait for a single lookup.
#[derive(Default)]
pub struct DnsCache {
    cells: Mutex<HashMap<String, Arc<OnceCell<Resolved>>>>,
    /// Test hook: the next lookups fail transiently.
    #[cfg(test)]
    fail_next: AtomicUsize,
    /// Test hook: inject a confirmed NXDOMAIN answer without consulting the host resolver.
    #[cfg(test)]
    absent_next: AtomicUsize,
    /// Test hook: lookups performed.
    #[cfg(test)]
    lookups: AtomicUsize,
}

impl DnsCache {
    /// IPv4 preferred.
    pub async fn resolve(&self, authority: &str) -> Result<SocketAddr, DnsError> {
        let cell = lock(&self.cells)
            .entry(authority.to_owned())
            .or_default()
            .clone();
        let resolved = cell
            .get_or_init(|| self.lookup_with_retries(authority))
            .await;
        match *resolved {
            Resolved::Addr(addr) => Ok(addr),
            Resolved::Absent => Err(DnsError::NotFound),
            Resolved::Failed(kind) => {
                // Only NXDOMAIN is kept for the sweep. Drop this failed cell so the
                // next caller starts a fresh lookup.
                let mut cells = lock(&self.cells);
                if cells.get(authority).is_some_and(|c| Arc::ptr_eq(c, &cell)) {
                    cells.remove(authority);
                }
                Err(DnsError::Transient(kind))
            }
        }
    }

    async fn lookup_with_retries(&self, authority: &str) -> Resolved {
        let mut attempt = 1_u32;
        loop {
            let result = match self.lookup_hook() {
                Some(result) => result,
                None => lookup(authority).await,
            };
            match result {
                Ok(resolved) => return resolved,
                Err(kind) if attempt >= retry::DNS_ATTEMPTS => return Resolved::Failed(kind),
                Err(_) => {
                    tokio::time::sleep(retry::backoff_ceiling(attempt)).await;
                    attempt += 1;
                }
            }
        }
    }

    fn lookup_hook(&self) -> Option<Result<Resolved, io::ErrorKind>> {
        #[cfg(test)]
        {
            self.lookups.fetch_add(1, Ordering::SeqCst);
            if self.fail_next.load(Ordering::SeqCst) > 0 {
                self.fail_next.fetch_sub(1, Ordering::SeqCst);
                return Some(Err(io::ErrorKind::TimedOut));
            }
            if self.absent_next.load(Ordering::SeqCst) > 0 {
                self.absent_next.fetch_sub(1, Ordering::SeqCst);
                return Some(Ok(Resolved::Absent));
            }
        }
        None
    }
}

/// One lookup. `Err` means transient: the caller may try again.
async fn lookup(authority: &str) -> Result<Resolved, io::ErrorKind> {
    let addrs = match tokio::time::timeout(DNS_TIMEOUT, tokio::net::lookup_host(authority)).await {
        Err(_) => return Err(io::ErrorKind::TimedOut),
        Ok(Ok(addrs)) => addrs.collect::<Vec<SocketAddr>>(),
        Ok(Err(e)) if is_not_found(&e) => return Ok(Resolved::Absent),
        Ok(Err(e)) => return Err(e.kind()),
    };
    let preferred = addrs
        .iter()
        .find(|a| a.is_ipv4())
        .or(addrs.first())
        .copied();
    Ok(preferred.map_or(Resolved::Absent, Resolved::Addr))
}

/// Resolver errors that mean the name does not exist (getaddrinfo wording on
/// glibc and macOS). Anything else, such as a temporary resolver failure, is transient.
fn is_not_found(e: &io::Error) -> bool {
    if e.kind() == io::ErrorKind::NotFound {
        return true;
    }
    let text = e.to_string().to_ascii_lowercase();
    [
        "name or service not known",
        "no such host",
        "nodename nor servname",
        "unknown host",
    ]
    .iter()
    .any(|m| text.contains(m))
}

/// The credentials a chain signs one request with, and the generation they belong to.
pub struct Live {
    pub generation: u64,
    pub credentials: Arc<Credentials>,
    /// Unix seconds at which the credentials expire, when they do.
    pub expires_at: Option<i64>,
}

/// Where chains read their credentials. Production uses the refreshing handle of
/// `creds::open`; tests use fixed or scripted credentials.
pub trait CredentialSource: Send + Sync {
    /// The credentials to sign the next request with.
    fn current(&self) -> Live;
    /// Reports that the credentials of `generation` were refused as expired.
    fn report_expired(&self, generation: u64);
    /// Resolves to `true` once a generation newer than `seen` is in place, and to `false`
    /// when no refresh can come.
    fn refreshed_after(&self, seen: u64) -> Pin<Box<dyn Future<Output = bool> + Send + '_>>;
}

/// Everything chains share for one sweep. Cheap to clone.
#[derive(Clone)]
pub struct Shared {
    pub sweep_id: i64,
    /// Sweep start; chain offsets in the report count from here.
    pub t0: Instant,
    pub creds: Arc<dyn CredentialSource>,
    /// Account established by GetCallerIdentity. Refresh validation reads this binding.
    pub identity: Arc<std::sync::OnceLock<String>>,
    /// Required when any route uses TLS.
    pub tls: Option<Arc<rustls::ClientConfig>>,
    pub over: Option<Override>,
    pub request_timeout: Duration,
    /// Wall-clock budget of each chain, retries included.
    pub chain_budget: Duration,
    pub permits: Arc<Semaphore>,
    pub stop: watch::Receiver<Stop>,
    /// Batches for the writer. `None` discards rows (`--no-db`).
    pub sink: Option<async_channel::Sender<Batch>>,
    /// In-flight batch memory, in KiB permits.
    pub budget: Arc<Semaphore>,
    /// Total budget permits; one batch never asks for more than this.
    pub budget_units: usize,
    pub pool: Arc<BufferPool>,
    /// Idle connections chains hand to the next chain to the same host.
    pub conns: Arc<ConnPool>,
    pub dns: Arc<DnsCache>,
    pub verifier_budget: Option<Arc<VerifierBudget>>,
    /// The rate-limit lanes of the sweep, see [`crate::lane`].
    pub lanes: Arc<Lanes>,
}

pub struct ChainSpec {
    pub entry: &'static OpEntry,
    pub route: Route,
    pub capture: Capture,
    /// Whether rows and the outcome go to the database. Discovery chains for
    /// operations the user did not select set this to false.
    pub record: bool,
    /// The slice of a sharded scope this chain lists. `None` for an unsharded scope.
    pub shard: Option<Slice>,
    /// An unsharded chain of a reconcile sweep, where the scope would otherwise be sharded.
    pub reconcile: bool,
    /// The name checks of a name shard, see [`crate::verify`]. `None` when not checked by name.
    pub verify: Option<Verify>,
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
    /// Rate-limit responses the chain received, each paced by its lane.
    pub throttles: u32,
    /// Index of the shard this chain listed. `None` for an unsharded scope.
    pub shard: Option<usize>,
    /// How the chain was listed, recorded as the outcome's `shard_kind`: `None` for a whole scope.
    pub kind: Option<&'static str>,
    /// Start and end, as offsets from the sweep start.
    pub start: Duration,
    pub end: Duration,
    /// Values read by `ChainSpec::capture`.
    pub captured: Vec<String>,
}

impl ChainResult {
    pub fn elapsed(&self) -> Duration {
        self.end.saturating_sub(self.start)
    }

    fn unstarted(shared: &Shared, spec: &ChainSpec, status: Status) -> Self {
        let now = Instant::now().saturating_duration_since(shared.t0);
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
            throttles: 0,
            shard: spec.shard.as_ref().map(|s| s.index),
            kind: kind_of(spec),
            start: now,
            end: now,
            captured: Vec::new(),
        }
    }
}

/// The outcome kind of a chain: `None` for a whole scope, else how its request was narrowed.
fn kind_of(spec: &ChainSpec) -> Option<&'static str> {
    if spec.reconcile {
        return Some("reconcile");
    }
    Some(match spec.shard.as_ref()?.narrow {
        Narrow::Filter { .. } => "filter",
        Narrow::Prefix { .. } => "prefix",
        Narrow::Names { .. } => "begins",
        Narrow::Exact { .. } => "exact",
        Narrow::Equals { .. } => "equals",
    })
}

/// One chain's clock. Time spent waiting for the writer or for budget does not count
/// toward the chain budget: the chain is not making progress then, and the sweep is.
struct Clock {
    started: Instant,
    waits: std::sync::Mutex<Waits>,
}

#[derive(Default)]
struct Waits {
    total: Duration,
    since: Option<Instant>,
}

impl Clock {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            waits: std::sync::Mutex::default(),
        }
    }

    /// Time charged so far: elapsed, minus finished and ongoing waits.
    fn charged(&self) -> Duration {
        let now = Instant::now();
        let waits = lock(&self.waits);
        let mut charged = now.duration_since(self.started).saturating_sub(waits.total);
        if let Some(since) = waits.since {
            charged = charged.saturating_sub(now.duration_since(since));
        }
        charged
    }

    /// Marks a wait until the returned guard drops. Waits do not nest.
    fn waiting(&self) -> Waiting<'_> {
        lock(&self.waits).since = Some(Instant::now());
        Waiting(self)
    }
}

/// Ends a wait on the clock when dropped.
struct Waiting<'a>(&'a Clock);

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        let mut waits = lock(&self.0.waits);
        if let Some(since) = waits.since.take() {
            waits.total += since.elapsed();
        }
    }
}

/// Completes once `budget` of charged time has passed. Checks at most every quarter
/// second, so a chain that is waiting is not woken more often than that.
async fn spend(clock: Arc<Clock>, budget: Duration) {
    const STEP: Duration = Duration::from_millis(250);
    loop {
        let charged = clock.charged();
        if charged >= budget {
            return;
        }
        tokio::time::sleep((budget - charged).min(STEP)).await;
    }
}

/// Runs one chain to completion, deadline or abort.
pub async fn run(shared: Shared, spec: ChainSpec) -> ChainResult {
    let mut stop = shared.stop.clone();
    let permit = tokio::select! {
        biased;
        s = stopped(&mut stop) => {
            return ChainResult::unstarted(&shared, &spec, stop_status(s));
        }
        p = shared.permits.clone().acquire_owned() => match p {
            Ok(permit) => permit,
            Err(_) => return ChainResult::unstarted(&shared, &spec, Status::Aborted),
        },
    };
    let started = Instant::now();
    let mut chain = Run::new(&shared, spec);
    chain.chain_permit = Some(permit);
    let clock = chain.clock.clone();
    let outcome = tokio::select! {
        biased;
        s = stopped(&mut stop) => Err(Interrupt::Stopped(s)),
        _ = spend(clock, shared.chain_budget) => Err(Interrupt::Budget),
        result = chain.pages() => Ok(result),
    };
    match outcome {
        Ok(result) => chain.set_result(result),
        Err(Interrupt::Stopped(s)) => chain.status = stop_status(s),
        Err(Interrupt::Budget) => {
            chain.status = Status::Timeout;
            chain.error_code = Some(CHAIN_BUDGET.to_owned());
        }
    }
    chain.close().await;
    chain.finish(shared.t0, started, Instant::now())
}

/// Why a chain's work was cut short.
enum Interrupt {
    Stopped(Stop),
    Budget,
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
    Transport,
    /// A reused keep-alive connection failed at once. Reconnecting is free.
    Stale,
    /// The TCP or TLS connect did not finish within its fixed cap.
    ConnectTimeout,
    /// No response within `--request-timeout-secs`.
    ReadTimeout,
    Http {
        status: u16,
        code: String,
        /// `Retry-After` in seconds, when the server sent a number.
        retry_after: Option<Duration>,
    },
    /// A 2xx body that does not decode, or a response too large to read.
    Malformed,
    /// TLS handshake or certificate failure.
    Tls,
    /// The host name does not exist: the service is not offered in this region.
    Dns,
    /// The resolver failed on every attempt.
    DnsFailed,
    /// The server returned a next-page token already seen in this chain.
    Repeated,
    /// A limit of this chain or the sweep, with the code to record.
    Local(String),
}

/// Connection errors that mean "the server closed the idle connection".
fn is_stale(kind: io::ErrorKind) -> bool {
    matches!(
        kind,
        io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe
    )
}

impl Failure {
    /// Errors from a request on an open connection.
    fn from_io(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::InvalidData => Failure::Malformed,
            io::ErrorKind::TimedOut => Failure::ReadTimeout,
            _ => Failure::Transport,
        }
    }

    /// Errors from opening a connection: a handshake failure is not retried.
    fn from_connect(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::InvalidData => Failure::Tls,
            io::ErrorKind::TimedOut => Failure::ConnectTimeout,
            _ => Failure::Transport,
        }
    }

    fn is_timeout(&self) -> bool {
        matches!(self, Failure::ConnectTimeout | Failure::ReadTimeout)
    }

    fn retryable(&self) -> bool {
        match self {
            // A transient resolver failure is retried under the page retry budget.
            Failure::Transport
            | Failure::ConnectTimeout
            | Failure::ReadTimeout
            | Failure::DnsFailed => true,
            Failure::Http { status, code, .. } => retry::classify(*status, code) == Verdict::Retry,
            Failure::Stale
            | Failure::Malformed
            | Failure::Tls
            | Failure::Dns
            | Failure::Repeated
            | Failure::Local(_) => false,
        }
    }

    fn code(&self) -> String {
        match self {
            Failure::ConnectTimeout => "ConnectTimeout".to_owned(),
            Failure::ReadTimeout => "ReadTimeout".to_owned(),
            Failure::Transport | Failure::Stale => "ConnectionError".to_owned(),
            Failure::Http { code, .. } => code.clone(),
            Failure::Malformed => "MalformedResponse".to_owned(),
            Failure::Tls => "TlsError".to_owned(),
            Failure::Dns => NOT_OFFERED.to_owned(),
            Failure::DnsFailed => "DnsError".to_owned(),
            Failure::Repeated => "RepeatedToken".to_owned(),
            Failure::Local(code) => code.clone(),
        }
    }
}

/// Seeds for retry jitter differ between chains even when they start together.
static JITTER_SEED: AtomicU64 = AtomicU64::new(1);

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
    sink: Option<async_channel::Sender<Batch>>,
    budget: Arc<Semaphore>,
    budget_units: usize,
    pool: Arc<BufferPool>,
    conns: Arc<ConnPool>,
    /// Global socket credit. It stays with an idle pooled connection.
    credited: Option<CreditedConn>,
    /// The host the current connection is to, for returning it to the pool.
    host: Option<HostKey>,
    /// Set after a stale reused connection: the retry dials instead of taking another idle one.
    skip_pool: bool,
    dns: Arc<DnsCache>,
    creds: Arc<dyn CredentialSource>,
    /// The rate-limit lane every request of this chain waits in.
    lane: Arc<Lane>,
    /// Reservation for the current request. A throttle consumes it in the lane; other
    /// failures simply drop it without changing the lane's success state.
    admission: Option<Admission>,
    /// The global chain slot. It is parked while this chain is delayed by the lane.
    chain_permit: Option<OwnedSemaphorePermit>,
    permits: Arc<Semaphore>,
    /// Generation of the credentials in `signer`, and when they expire.
    creds_gen: u64,
    creds_expires: Option<i64>,
    signer: sigv4::Signer,
    session: Option<String>,
    prefix: Vec<u8>,
    rng: Rng,
    req: RequestParts,
    /// Next-page token; empty when the chain has no more pages.
    token: Vec<u8>,
    /// Scratch the decoder writes the following token into.
    next_token: Vec<u8>,
    /// Every next-page token this chain has received, for repeat detection.
    seen_tokens: HashSet<Vec<u8>>,
    seen_bytes: usize,
    stop: watch::Receiver<Stop>,
    /// Budget held for the current buffer. Moved into the batch on flush.
    held: Option<OwnedSemaphorePermit>,
    held_units: usize,
    buf: CopyBuf,
    status: Status,
    error_code: Option<String>,
    requests: u32,
    pages: u32,
    rows: u64,
    bytes: u64,
    retries: u32,
    throttles: u32,
    captured: Vec<String>,
    /// Charged against the chain budget; waits on the writer or the budget are not.
    clock: Arc<Clock>,
    /// The slice this chain lists, and its index for the report.
    shard: Option<Slice>,
    shard_index: Option<usize>,
    /// Set for an exact-name shard: the one page keeps only the row with this name.
    exact: Option<ExactName>,
    /// The name checks of this chain's shard, and what it has seen so far.
    verify: Option<Verify>,
    seen: Seen,
    kind: Option<&'static str>,
}

/// The row filter of an exact-name shard.
struct ExactName {
    /// Field of the name column, prefix columns included. `usize::MAX` when the table has no
    /// such column, so every page fails instead of keeping rows it cannot place.
    field: usize,
    name: Vec<u8>,
}

impl ExactName {
    fn of(entry: &OpEntry, narrow: &Narrow) -> Option<Self> {
        let Narrow::Exact { column, prefix, .. } = narrow else {
            return None;
        };
        let field = entry
            .columns
            .iter()
            .position(|(name, _)| name == column)
            .unwrap_or(usize::MAX);
        Some(Self {
            field,
            name: prefix.as_bytes().to_vec(),
        })
    }
}

impl Run {
    fn new(shared: &Shared, spec: ChainSpec) -> Self {
        let live = shared.creds.current();
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let seed = time ^ JITTER_SEED.fetch_add(0x9E37_79B9, Ordering::Relaxed);
        let entry = spec.entry;
        let record = spec.record;
        let kind = kind_of(&spec);
        let sink = if record { shared.sink.clone() } else { None };
        let lane = shared.lanes.lane(
            entry.meta.signing_name,
            entry.meta.operation,
            &spec.route.region,
        );
        Self {
            lane,
            admission: None,
            chain_permit: None,
            permits: shared.permits.clone(),
            entry,
            region: spec.route.region.clone(),
            capture: spec.capture,
            record,
            over: shared.over.clone(),
            tls: shared.tls.clone(),
            request_timeout: shared.request_timeout,
            sink,
            budget: shared.budget.clone(),
            budget_units: shared.budget_units,
            pool: shared.pool.clone(),
            conns: shared.conns.clone(),
            credited: None,
            host: None,
            skip_pool: false,
            dns: shared.dns.clone(),
            creds: shared.creds.clone(),
            creds_gen: live.generation,
            creds_expires: live.expires_at,
            signer: sigv4::Signer::new(
                copy_credentials(&live.credentials),
                &spec.route.signing_region,
                entry.meta.signing_name,
            ),
            session: live.credentials.session_token.clone(),
            prefix: row_prefix(shared.sweep_id, &spec.route.region),
            rng: Rng::new(seed),
            req: RequestParts::default(),
            token: Vec::new(),
            next_token: Vec::new(),
            seen_tokens: HashSet::new(),
            seen_bytes: 0,
            stop: shared.stop.clone(),
            held: None,
            held_units: 0,
            buf: shared.pool.take(),
            status: Status::Ok,
            error_code: None,
            requests: 0,
            pages: 0,
            rows: 0,
            bytes: 0,
            retries: 0,
            throttles: 0,
            captured: Vec::new(),
            route: spec.route,
            clock: Arc::new(Clock::new()),
            shard_index: spec.shard.as_ref().map(|s| s.index),
            exact: spec
                .shard
                .as_ref()
                .and_then(|s| ExactName::of(entry, &s.narrow)),
            kind,
            verify: spec.verify,
            seen: Seen::default(),
            shard: spec.shard,
        }
    }

    /// Fetches every page. The result is the chain's outcome.
    async fn pages(&mut self) -> Result<(), String> {
        loop {
            let token = (!self.token.is_empty()).then_some(self.token.as_slice());
            (self.entry.encode_request)(token, &mut self.req);
            if let Some(slice) = &self.shard {
                apply_narrow(&self.entry.meta, &mut self.req, &slice.narrow)
                    .map_err(|_| "ShardFilter".to_owned())?;
            }
            let more = self.fetch_page().await.map_err(|f| f.code())?;
            // Covers whatever the page wrote beyond its body-sized reservation.
            self.reserve(0).await.map_err(|f| f.code())?;
            // The response body is owned only for the duration of `fetch_page`. Do not
            // let its rounded-up reservation remain attached to an empty COPY buffer:
            // an empty page is legitimate, and retaining those permits can stop every
            // other chain while this one waits for its next page.
            self.trim_reservation();
            if !more {
                return self.settle_names();
            }
            if self.pages >= MAX_PAGES {
                return Err("TooManyPages".to_owned());
            }
            if self.buf.buf.len() >= FLUSH_BYTES {
                self.flush().await?;
            }
        }
    }

    /// Ends a name shard: its kept names must be distinct within the scope. A failure keeps the
    /// rows already written, and the scope is not current, so its previous rows stay.
    fn settle_names(&mut self) -> Result<(), String> {
        match &self.verify {
            Some(verify) => verify
                .settle(&mut self.seen)
                .map_err(|code| code.to_owned()),
            None => Ok(()),
        }
    }

    /// Checks the rows a page just appended to the buffer, from byte `from` on. A failing page
    /// is removed again, as a malformed one is.
    fn check_appended(&mut self, from: usize, rows_before: u64) -> Result<(), Failure> {
        let Some(verify) = &self.verify else {
            return Ok(());
        };
        let checked = verify.check_page(&self.buf.buf[from..], &mut self.seen);
        match checked {
            Ok(()) => Ok(()),
            Err(code) => {
                self.buf.buf.truncate(from);
                self.buf.rows = rows_before;
                Err(Failure::Local(code.to_owned()))
            }
        }
    }

    fn set_result(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => self.status = Status::Ok,
            Err(code) if code == STOPPED => self.status = stop_status(*self.stop.borrow()),
            Err(code) if code == NOT_OFFERED => {
                self.status = Status::Unavailable;
                self.error_code = Some(code);
            }
            Err(code) => {
                self.status = Status::Error;
                self.error_code = Some(code);
            }
        }
    }

    /// One page with retries. `Ok(true)` when another page follows.
    async fn fetch_page(&mut self) -> Result<bool, Failure> {
        let mut retries = 0_u32;
        let mut timeouts = 0_u32;
        let mut stale_retried = false;
        let mut creds_refreshed = false;
        loop {
            let failure = match self.attempt().await {
                Ok(more) => return Ok(more),
                Err(Failure::Stale) if !stale_retried => {
                    // Reconnect once, at once, and not from the pool: the idle connections
                    // may be stale too. This is not a retry and does not back off.
                    stale_retried = true;
                    self.skip_pool = true;
                    continue;
                }
                Err(Failure::Stale) => Failure::Transport,
                Err(failure) => failure,
            };
            // A rate limit cuts the lane's rate and pauses it. The same request then waits for
            // the lane again. It does not count against the page's attempts or back off: only
            // the chain budget ends it.
            if let Failure::Http {
                status,
                code,
                retry_after,
            } = &failure
                && retry::is_throttle(*status, code)
            {
                let admission = self
                    .admission
                    .take()
                    .ok_or_else(|| Failure::Local("ThrottleAdmissionMissing".to_owned()))?;
                self.lane
                    .on_throttle(admission, Instant::now(), *retry_after, self.rng.next_u64());
                self.retries += 1;
                self.throttles += 1;
                continue;
            }
            // Expired credentials are refreshed once for this page, then the page is retried
            // with the new ones. The wait does not use the backoff schedule.
            if !creds_refreshed && self.credentials_expired(&failure) {
                creds_refreshed = true;
                if self.refresh_credentials().await {
                    self.retries += 1;
                    continue;
                }
                return Err(failure);
            }
            // Connect and read timeouts have a lower cap than other retryable failures.
            let timeout = failure.is_timeout();
            let attempts_left =
                retries + 1 < MAX_ATTEMPTS && (!timeout || timeouts < retry::TIMEOUT_RETRIES);
            if !failure.retryable() || !attempts_left {
                return Err(failure);
            }
            retries += 1;
            self.retries += 1;
            if timeout {
                timeouts += 1;
            }
            let after = match &failure {
                Failure::Http { retry_after, .. } => *retry_after,
                _ => None,
            };
            let wait = retry::wait_for(retries, after, self.rng.next_u64());
            tokio::time::sleep(wait).await;
        }
    }

    fn credentials_expired(&self, failure: &Failure) -> bool {
        match failure {
            Failure::Http { code, .. } => {
                retry::credentials_expired(code, self.creds_expires, now_unix())
            }
            _ => false,
        }
    }

    /// Reports the credentials in use as expired and waits for a newer set. `false` when
    /// no refresh comes within [`CREDS_REFRESH_WAIT`].
    async fn refresh_credentials(&self) -> bool {
        let seen = self.creds_gen;
        self.creds.report_expired(seen);
        matches!(
            tokio::time::timeout(CREDS_REFRESH_WAIT, self.creds.refreshed_after(seen)).await,
            Ok(true)
        )
    }

    /// Rebuilds the signer only when the credentials changed since the last request.
    fn sync_credentials(&mut self) {
        let live = self.creds.current();
        if live.generation == self.creds_gen {
            return;
        }
        self.creds_gen = live.generation;
        self.creds_expires = live.expires_at;
        self.session = live.credentials.session_token.clone();
        self.signer = sigv4::Signer::new(
            copy_credentials(&live.credentials),
            &self.route.signing_region,
            self.entry.meta.signing_name,
        );
    }

    /// One signed request and its response.
    async fn attempt(&mut self) -> Result<bool, Failure> {
        let lane = self.lane.clone();
        self.admission = Some(
            lane.acquire(self, Self::park_lane_resources, async |run| {
                run.resume_lane_resources().await
            })
            .await?,
        );
        self.requests += 1;
        let (mut credited, reused) = match self.credited.take() {
            Some(credited) => (credited, true),
            None => match self.acquire().await {
                Ok(value) => value,
                Err(failure) => {
                    self.admission = None;
                    return Err(failure);
                }
            },
        };
        self.sync_credentials();
        let conn = &mut credited.conn;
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
        let mut outcome = match conn.roundtrip().await {
            Ok((status, body)) if (200..300).contains(&status) => {
                match self.reserve(body.len()).await {
                    Ok(()) => self.handle(status, body),
                    Err(failure) => Err(failure),
                }
            }
            Ok((status, body)) => self.handle(status, body),
            Err(e) => {
                // Only a failure before the first response byte is safe to send again.
                if reused && is_stale(e.kind()) && !conn.got_response_bytes() {
                    Err(Failure::Stale)
                } else {
                    Err(Failure::from_io(e))
                }
            }
        };
        // The body is no longer borrowed, so the response headers can be read now.
        if let Err(Failure::Http {
            status,
            code,
            retry_after,
        }) = &mut outcome
        {
            let meta = conn.response_meta();
            *code = retry::code_with_header(*status, std::mem::take(code), meta.error_type());
            *retry_after = meta.retry_after().map(Duration::from_secs);
        }
        if outcome.is_ok() {
            let admission = self
                .admission
                .take()
                .ok_or_else(|| Failure::Local("SuccessAdmissionMissing".to_owned()))?;
            self.lane.on_success(admission, Instant::now());
        } else if !matches!(&outcome, Err(Failure::Http { status, code, .. }) if retry::is_throttle(*status, code))
        {
            self.admission = None;
        }
        // Keep the connection only when the exchange left it in a known state.
        if matches!(outcome, Ok(_) | Err(Failure::Http { .. })) && conn.is_reusable() {
            self.credited = Some(credited);
        } else {
            drop(credited);
        }
        outcome
    }

    async fn resume_lane_resources(&mut self) -> Result<(), Failure> {
        let permit = self
            .permits
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| Failure::Local(STOPPED.to_owned()))?;
        self.chain_permit = Some(permit);
        Ok(())
    }

    /// Let healthy chains use the global slot and socket credit during a paced wait.
    fn park_lane_resources(&mut self) {
        if let Some(credited) = self.credited.take()
            && let Some(host) = self.host.clone()
        {
            self.conns.put_credited(host, credited, Instant::now());
        }
        self.chain_permit.take();
    }

    fn handle(&mut self, status: u16, body: &[u8]) -> Result<bool, Failure> {
        self.bytes += body.len() as u64;
        if !(200..300).contains(&status) {
            return Err(Failure::Http {
                status,
                code: retry::error_code(status, body),
                retry_after: None,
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
    /// never holds half a page. A repeated token fails the chain after its rows are kept;
    /// the chain is then not OK, so finalize deletes those rows.
    fn decode(&mut self, body: &[u8]) -> Result<bool, Failure> {
        if self.exact.is_some() {
            return self.decode_exact(body);
        }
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
        self.check_appended(bytes_before, rows_before)?;
        self.pages += 1;
        std::mem::swap(&mut self.token, &mut self.next_token);
        let more = page.has_token && !self.token.is_empty();
        if !more {
            self.token.clear();
            return Ok(false);
        }
        if self.token.len() > MAX_TOKEN {
            self.buf.buf.truncate(bytes_before);
            self.buf.rows = rows_before;
            return Err(Failure::Malformed);
        }
        if self.seen_bytes + self.token.len() > TOKEN_HISTORY_BYTES {
            return Err(Failure::Local("TokenHistoryFull".to_owned()));
        }
        if !self.seen_tokens.insert(self.token.clone()) {
            return Err(Failure::Repeated);
        }
        self.seen_bytes += self.token.len();
        Ok(true)
    }

    /// Decodes one page of an exact-name shard. Its rows go through a scratch buffer, and only
    /// the row named by the shard is kept. An empty page is not proof of absence: follow a
    /// continuation token until the exact row is found or the service ends the listing.
    fn decode_exact(&mut self, body: &[u8]) -> Result<bool, Failure> {
        let Some(exact) = self.exact.as_ref() else {
            return Err(Failure::Malformed);
        };
        let mut scratch = CopyBuf::with_capacity(1024);
        let page = (self.entry.decode_page)(body, &mut scratch, &mut self.next_token, &self.prefix)
            .map_err(|_| Failure::Malformed)?;
        if let Some(verify) = &self.verify {
            verify
                .check_page(scratch.tuples(), &mut self.seen)
                .map_err(|code| Failure::Local(code.to_owned()))?;
        }
        let (bytes_before, rows_before) = (self.buf.buf.len(), self.buf.rows);
        if retain_tuples_where(&scratch, exact.field, &exact.name, &mut self.buf).is_err() {
            self.buf.buf.truncate(bytes_before);
            self.buf.rows = rows_before;
            return Err(Failure::Malformed);
        }
        let found = self.buf.rows > rows_before;
        let passed = !found
            && any_tuple_field_greater(&scratch, exact.field, &exact.name)
                .map_err(|_| Failure::Malformed)?;
        self.pages += 1;
        std::mem::swap(&mut self.token, &mut self.next_token);
        let more = !found && !passed && page.has_token && !self.token.is_empty();
        if !more {
            self.token.clear();
            return Ok(false);
        }
        if self.token.len() > MAX_TOKEN {
            return Err(Failure::Malformed);
        }
        if self.seen_bytes + self.token.len() > TOKEN_HISTORY_BYTES {
            return Err(Failure::Local("TokenHistoryFull".to_owned()));
        }
        if !self.seen_tokens.insert(self.token.clone()) {
            return Err(Failure::Repeated);
        }
        self.seen_bytes += self.token.len();
        Ok(true)
    }

    /// A connection to this chain's host: an idle one from the pool when there is one, else
    /// a new one. The flag is `true` for a pooled connection.
    async fn acquire(&mut self) -> Result<(CreditedConn, bool), Failure> {
        let authority = endpoints::connect_authority(&self.route, self.over.as_ref());
        let use_tls = self.over.as_ref().is_none_or(|o| o.tls);
        let addr = match self.dns.resolve(&authority).await {
            Ok(addr) => addr,
            Err(DnsError::NotFound) => return Err(Failure::Dns),
            Err(DnsError::Transient(_)) => return Err(Failure::DnsFailed),
        };
        let key = HostKey {
            addr,
            tls_name: use_tls.then(|| self.route.host.clone()),
        };
        self.host = Some(key.clone());
        let skip = std::mem::take(&mut self.skip_pool);
        let checkout = self
            .conns
            .checkout(&key, Instant::now(), skip)
            .map_err(|code| Failure::Local(code.to_owned()))?;
        if let Checkout::Reuse(credited) = checkout {
            self.credited = Some(credited);
            return Ok((self.credited.take().expect("credited connection"), true));
        }
        let permit = match checkout {
            Checkout::Open(permit) => permit,
            Checkout::Reuse(_) => unreachable!(),
        };
        let timeout = self.request_timeout;
        let connect = async {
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
            Ok(Ok(conn)) => Ok((CreditedConn { conn, permit }, false)),
            Ok(Err(e)) => {
                drop(permit);
                Err(Failure::from_connect(e))
            }
            Err(_) => {
                drop(permit);
                Err(Failure::ConnectTimeout)
            }
        }
    }

    /// Grows the reservation to `target` units, without waiting. `false` when the
    /// budget has no room.
    fn grow(&mut self, target: usize) -> bool {
        let want = target - self.held_units;
        match self.budget.clone().try_acquire_many_owned(want as u32) {
            Ok(permit) => {
                self.add_held(permit, want);
                true
            }
            Err(_) => false,
        }
    }

    fn add_held(&mut self, permit: OwnedSemaphorePermit, units: usize) {
        match &mut self.held {
            Some(held) => held.merge(permit),
            None => self.held = Some(permit),
        }
        self.held_units += units;
    }

    /// Units the buffer needs for `extra` more bytes, rounded up to a step and
    /// capped at the sweep's budget. Asking for more than the whole budget fails.
    fn target_units(&self, extra: usize) -> Result<usize, Failure> {
        let need = (self.buf.buf.len() + extra).div_ceil(BUDGET_UNIT);
        if need > self.budget_units {
            return Err(Failure::Local("BufferBudget".to_owned()));
        }
        let step = need.div_ceil(RESERVE_STEP_UNITS) * RESERVE_STEP_UNITS;
        Ok(step.min(self.budget_units))
    }

    /// Makes the reservation cover the buffer plus `extra` bytes. Steps of 256 KiB are
    /// taken without waiting when possible. When the budget is short, this chain first
    /// hands its buffer to the writer, so it never waits while holding budget that
    /// another chain needs. Without a sink (`--no-db`) nothing is reserved.
    async fn reserve(&mut self, extra: usize) -> Result<(), Failure> {
        if self.sink.is_none() {
            return Ok(());
        }
        let target = self.target_units(extra)?;
        if target <= self.held_units || self.grow(target) {
            return Ok(());
        }
        if self.buf.rows > 0 {
            self.flush().await.map_err(Failure::Local)?;
        }
        let target = self.target_units(extra)?;
        let want = target.saturating_sub(self.held_units);
        if want == 0 {
            return Ok(());
        }
        let clock = self.clock.clone();
        let waiting = clock.waiting();
        let permit = self
            .budget
            .clone()
            .acquire_many_owned(want as u32)
            .await
            .map_err(|_| Failure::Local("SinkClosed".to_owned()))?;
        drop(waiting);
        self.add_held(permit, want);
        Ok(())
    }

    /// Return rounded permits that were needed while decoding a response but are no
    /// longer needed by the COPY buffer. In particular, this releases all permits
    /// after a valid empty page while retaining the reservation for buffered rows.
    fn trim_reservation(&mut self) {
        // The PGCOPY header is present even when no rows are buffered; it must not
        // keep a whole reservation alive for an empty page.
        let target = if self.buf.rows == 0 {
            0
        } else {
            self.buf.buf.len().div_ceil(BUDGET_UNIT)
        };
        let target = target.div_ceil(RESERVE_STEP_UNITS) * RESERVE_STEP_UNITS;
        let target = target.min(self.budget_units);
        if target >= self.held_units {
            return;
        }
        let Some(mut held) = self.held.take() else {
            self.held_units = 0;
            return;
        };
        let release = self.held_units - target;
        if target == 0 {
            drop(held);
            self.held_units = 0;
            return;
        }
        // `split` returns a permit for the released portion; dropping it returns
        // those units to the shared semaphore while `held` remains attached to buf.
        let _released = held.split(release);
        self.held = Some(held);
        self.held_units = target;
    }

    /// Hands the buffered rows to the writer, with the budget they reserved. Rows count
    /// as sent only once the writer has them. A send that the sweep stops first is
    /// abandoned. Without a sink (`--no-db`) rows are counted and dropped.
    async fn flush(&mut self) -> Result<(), String> {
        let rows = self.buf.rows;
        let next = self.pool.take();
        let full = std::mem::replace(&mut self.buf, next);
        if rows == 0 {
            self.pool.give(full.buf);
            return Ok(());
        }
        let budget = self.held.take();
        self.held_units = 0;
        match &self.sink {
            None => self.pool.give(full.buf),
            Some(sink) => {
                let batch = Batch {
                    entry: self.entry,
                    bytes: full.buf,
                    rows,
                    budget,
                };
                let mut stop = self.stop.clone();
                let clock = self.clock.clone();
                let _waiting = clock.waiting();
                tokio::select! {
                    biased;
                    _ = stopped(&mut stop) => return Err(STOPPED.to_owned()),
                    sent = sink.send(batch) => {
                        sent.map_err(|_| "SinkClosed".to_owned())?;
                    }
                }
            }
        }
        self.rows += rows;
        Ok(())
    }

    /// Flushes what is left after the page loop ended or was interrupted. A chain the
    /// sweep has already stopped sends nothing more.
    async fn close(&mut self) {
        // A connection left in a known state goes back to the pool for the next chain.
        if let (Some(credited), Some(host)) = (self.credited.take(), self.host.take()) {
            self.conns.put_credited(host, credited, Instant::now());
        }
        if let Err(code) = self.flush().await
            && self.status == Status::Ok
        {
            if code == STOPPED {
                self.status = stop_status(*self.stop.borrow());
            } else {
                self.status = Status::Error;
                self.error_code = Some(code);
            }
        }
    }

    fn finish(self, t0: Instant, started: Instant, ended: Instant) -> ChainResult {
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
            throttles: self.throttles,
            shard: self.shard_index,
            kind: self.kind,
            start: started.saturating_duration_since(t0),
            end: ended.saturating_duration_since(t0),
            captured: self.captured,
        }
    }
}

/// A copy of the credentials, for a signer that owns its own.
fn copy_credentials(c: &Credentials) -> Credentials {
    Credentials {
        access_key_id: c.access_key_id.clone(),
        secret_access_key: c.secret_access_key.clone(),
        session_token: c.session_token.clone(),
    }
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

/// Credentials that never change. Used by tests in this crate.
#[cfg(test)]
pub struct Fixed(pub Arc<Credentials>);

#[cfg(test)]
impl CredentialSource for Fixed {
    fn current(&self) -> Live {
        Live {
            generation: 0,
            credentials: Arc::clone(&self.0),
            expires_at: None,
        }
    }
    fn report_expired(&self, _generation: u64) {}
    fn refreshed_after(&self, _seen: u64) -> Pin<Box<dyn Future<Output = bool> + Send + '_>> {
        Box::pin(async { false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shard::Slice;
    use fastpath::copy::HEADER;
    use std::net::SocketAddr;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};

    const PAGE_1: &str = r#"{"repositories":[{"repositoryArn":"arn:aws:ecr:us-east-1:123456789012:repository/a","registryId":"123456789012","repositoryName":"a","repositoryUri":"x/a","createdAt":1700000000.5,"imageTagMutability":"MUTABLE"},{"repositoryName":"b\"q\\","createdAt":1700000001}],"nextToken":"tok1"}"#;
    const PAGE_2: &str = r#"{"repositories":[{"repositoryName":"c"}]}"#;
    const THROTTLED: &str = r#"{"__type":"ServiceUnavailable","message":"busy"}"#;
    const DENIED: &str = r#"{"__type":"AccessDeniedException","message":"no"}"#;
    const EXPIRED: &str = r#"{"__type":"ExpiredTokenException","message":"The security token included in the request is expired"}"#;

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
    /// Returns the whole request, headers included.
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
                    let request = buf[..end + 4 + len].to_vec();
                    buf.drain(..end + 4 + len);
                    return request;
                }
            }
            let mut chunk = [0_u8; 4096];
            let n = sock.read(&mut chunk).await.expect("read");
            assert!(n > 0, "client closed early");
            buf.extend_from_slice(&chunk[..n]);
        }
    }

    /// Serves `script` in order on one connection and returns the requests it saw.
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

    /// The registry entry for a generated operation.
    fn registered(operation: &str) -> &'static fastpath::OpEntry {
        fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| e.meta.operation == operation)
            .expect("registered")
    }

    fn shared(
        addr: SocketAddr,
        stop: watch::Receiver<Stop>,
        sink: Option<async_channel::Sender<Batch>>,
    ) -> Shared {
        Shared {
            lanes: Arc::new(Lanes::default()),
            sweep_id: 9,
            identity: Arc::new(std::sync::OnceLock::new()),
            creds: Arc::new(Fixed(Arc::new(Credentials {
                access_key_id: "AKIDEXAMPLE".into(),
                secret_access_key: "secret".into(),
                session_token: None,
            }))),
            tls: None,
            over: Some(Override {
                tls: false,
                authority: addr.to_string(),
            }),
            request_timeout: Duration::from_secs(5),
            chain_budget: Duration::from_secs(60),
            permits: Arc::new(Semaphore::new(4)),
            stop,
            sink,
            t0: Instant::now(),
            budget: Arc::new(Semaphore::new(1024)),
            budget_units: 1024,
            pool: Arc::new(BufferPool::default()),
            conns: Arc::new(ConnPool::default()),
            dns: Arc::new(DnsCache::default()),
            verifier_budget: None,
        }
    }

    /// Generation 0 is refused as expired. Generation 1 is the refreshed set, if `refresh`.
    struct Scripted {
        generation: AtomicU64,
        reports: AtomicUsize,
        refresh: bool,
    }

    impl Scripted {
        fn new(refresh: bool) -> Self {
            Self {
                generation: AtomicU64::new(0),
                reports: AtomicUsize::new(0),
                refresh,
            }
        }
    }

    impl CredentialSource for Scripted {
        fn current(&self) -> Live {
            let generation = self.generation.load(Ordering::SeqCst);
            Live {
                generation,
                credentials: Arc::new(Credentials {
                    access_key_id: format!("AKIDGEN{generation}"),
                    secret_access_key: "secret".into(),
                    session_token: Some(format!("token-gen{generation}")),
                }),
                expires_at: Some(0),
            }
        }
        fn report_expired(&self, generation: u64) {
            self.reports.fetch_add(1, Ordering::SeqCst);
            if self.refresh {
                let _ = self.generation.compare_exchange(
                    generation,
                    generation + 1,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                );
            }
        }
        fn refreshed_after(&self, seen: u64) -> Pin<Box<dyn Future<Output = bool> + Send + '_>> {
            let refreshed = self.refresh && self.generation.load(Ordering::SeqCst) > seen;
            Box::pin(async move { refreshed })
        }
    }

    fn spec(entry: &'static OpEntry) -> ChainSpec {
        ChainSpec {
            entry,
            route: endpoints::routes(&entry.meta, &["us-east-1".to_owned()]).remove(0),
            capture: Capture::Nothing,
            record: true,
            shard: None,
            reconcile: false,
            verify: None,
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
        let (tx, rx) = async_channel::bounded(8);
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
        assert!(rx.recv().await.is_err(), "the chain sent one batch");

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
    async fn an_exact_name_shard_keeps_its_row_from_one_page_and_never_follows_the_token() {
        // The page holds the exact name first and a name under it, and offers a next token.
        const PAGE: &str = r#"{"logGroups":[{"logGroupName":"/aws/lambda/"},{"logGroupName":"/aws/lambda/x"}],"nextToken":"more"}"#;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(listener, vec![(200, PAGE)]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let entry = registered("DescribeLogGroups");
        let mut spec = spec(entry);
        spec.shard = Some(Slice {
            index: 3,
            narrow: crate::shard::Narrow::Exact {
                member: "logGroupNamePrefix",
                column: "log_group_name",
                prefix: "/aws/lambda/".to_owned(),
            },
        });
        let result = run(shared(addr, stop_rx, None), spec).await;

        assert_eq!(result.status, Status::Ok, "{:?}", result.error_code);
        assert_eq!(result.requests, 1, "no request follows the token");
        assert_eq!(result.pages, 1);
        assert_eq!(result.rows, 1, "only the row named /aws/lambda/ is kept");
        let seen = server.await.expect("server");
        assert_eq!(seen.len(), 1);
        assert!(
            seen[0].contains(r#"{"limit":1,"logGroupNamePrefix":"/aws/lambda/"}"#),
            "{}",
            seen[0]
        );
    }

    /// A DescribeLogGroups shard whose names are checked as a leaf `prefix` would check them.
    fn checked_leaf(prefix: &str, scope: Arc<crate::verify::ScopeNames>) -> (ChainSpec, usize) {
        let entry = registered("DescribeLogGroups");
        let field = entry
            .columns
            .iter()
            .position(|(name, _)| *name == "log_group_name")
            .expect("the name column");
        let mut spec = spec(entry);
        spec.shard = Some(Slice {
            index: 0,
            narrow: crate::shard::Narrow::Prefix {
                member: "logGroupNamePrefix",
                prefix: prefix.to_owned(),
            },
        });
        spec.verify = Some(crate::verify::Verify::new(
            field,
            crate::verify::Matcher::Prefix(prefix.as_bytes().to_vec()),
            true,
            scope,
        ));
        (spec, field)
    }

    #[tokio::test]
    async fn an_unsorted_logs_page_fails_its_shard_with_an_order_violation() {
        const PAGE: &str =
            r#"{"logGroups":[{"logGroupName":"/aws/lambda/b"},{"logGroupName":"/aws/lambda/a"}]}"#;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let _server = tokio::spawn(serve(listener, vec![(200, PAGE)]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let (spec, _) = checked_leaf("/aws/lambda/", Arc::default());
        let result = run(shared(addr, stop_rx, None), spec).await;

        assert_eq!(result.status, Status::Error);
        assert_eq!(result.error_code.as_deref(), Some("ShardOrderViolation"));
        assert_eq!(result.requests, 1, "a violated assumption is not retried");
    }

    #[tokio::test]
    async fn a_name_outside_its_leaf_fails_its_shard_with_a_mismatch() {
        // A case-insensitive service would return this name for the leaf `/aws/lambda/`.
        const PAGE: &str = r#"{"logGroups":[{"logGroupName":"/AWS/LAMBDA/x"}]}"#;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let _server = tokio::spawn(serve(listener, vec![(200, PAGE)]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let (spec, _) = checked_leaf("/aws/lambda/", Arc::default());
        let result = run(shared(addr, stop_rx, None), spec).await;

        assert_eq!(result.status, Status::Error);
        assert_eq!(result.error_code.as_deref(), Some("ShardMismatch"));
        assert_eq!(result.rows, 0, "the mismatched page keeps no rows");
    }

    #[tokio::test]
    async fn a_name_listed_by_two_shards_of_one_scope_fails_the_second_one() {
        const PAGE: &str = r#"{"logGroups":[{"logGroupName":"/aws/lambda/a"}]}"#;
        let scope: Arc<crate::verify::ScopeNames> = Arc::default();
        let mut codes = Vec::new();
        for _ in 0..2 {
            let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
            let addr = listener.local_addr().expect("addr");
            let _server = tokio::spawn(serve(listener, vec![(200, PAGE)]));
            let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
            let (spec, _) = checked_leaf("/aws/lambda/", scope.clone());
            let result = run(shared(addr, stop_rx, None), spec).await;
            codes.push((result.status, result.error_code));
        }
        assert_eq!(codes[0], (Status::Ok, None), "the first shard settles");
        assert_eq!(
            codes[1],
            (Status::Error, Some("ShardDuplicate".to_owned())),
            "the second lists the same name"
        );
    }

    #[tokio::test]
    async fn an_empty_exact_name_page_follows_token_until_the_name_is_found() {
        const EMPTY: &str = r#"{"logGroups":[],"nextToken":"more"}"#;
        const FOUND: &str = r#"{"logGroups":[{"logGroupName":"/aws/lambda/"}]}"#;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(listener, vec![(200, EMPTY), (200, FOUND)]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let entry = registered("DescribeLogGroups");
        let mut spec = spec(entry);
        spec.shard = Some(Slice {
            index: 4,
            narrow: crate::shard::Narrow::Exact {
                member: "logGroupNamePrefix",
                column: "log_group_name",
                prefix: "/aws/lambda/".to_owned(),
            },
        });
        let result = run(shared(addr, stop_rx, None), spec).await;

        assert_eq!(result.status, Status::Ok, "{:?}", result.error_code);
        assert_eq!(result.requests, 2);
        assert_eq!(result.pages, 2);
        assert_eq!(result.rows, 1);
        let seen = server.await.expect("server");
        assert_eq!(seen.len(), 2);
        assert!(seen[1].contains("more"), "{seen:?}");
    }

    #[tokio::test]
    async fn a_greater_sorted_name_proves_exact_absence_without_following_token() {
        const PAGE: &str = r#"{"logGroups":[{"logGroupName":"/aws/lambda/a"}],"nextToken":"more"}"#;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(listener, vec![(200, PAGE)]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let entry = registered("DescribeLogGroups");
        let mut spec = spec(entry);
        spec.shard = Some(Slice {
            index: 5,
            narrow: crate::shard::Narrow::Exact {
                member: "logGroupNamePrefix",
                column: "log_group_name",
                prefix: "/aws/lambda/".to_owned(),
            },
        });
        let result = run(shared(addr, stop_rx, None), spec).await;

        assert_eq!(result.status, Status::Ok, "{:?}", result.error_code);
        assert_eq!(result.requests, 1);
        assert_eq!(result.pages, 1);
        assert_eq!(result.rows, 0);
        assert_eq!(server.await.expect("server").len(), 1);
    }

    #[tokio::test]
    async fn every_page_of_a_shard_carries_its_filter() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(listener, vec![(400, DENIED)]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let entry = registered("DescribeInstances");
        let mut spec = spec(entry);
        let values = crate::shard::partition("i", 16)
            .expect("count")
            .swap_remove(0);
        spec.shard = Some(Slice {
            index: 0,
            narrow: crate::shard::Narrow::Filter {
                name: "instance-id",
                values: values.into(),
            },
        });
        let result = run(shared(addr, stop_rx, None), spec).await;

        assert_eq!(result.shard, Some(0));
        assert_eq!(result.error_code.as_deref(), Some("AccessDeniedException"));
        let seen = server.await.expect("server");
        assert!(
            seen[0].contains(
                "Filter.1.Name=instance-id&Filter.1.Value.1=i-00%2A&Filter.1.Value.2=i-01%2A"
            ),
            "{}",
            seen[0]
        );
    }

    #[tokio::test]
    async fn an_expired_token_refreshes_the_credentials_and_retries_the_page_once() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(listener, vec![(400, EXPIRED), (200, PAGE_2)]));
        let source = Arc::new(Scripted::new(true));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let mut shared = shared(addr, stop_rx, None);
        shared.creds = source.clone();
        let result = run(shared, spec(ecr_describe())).await;

        assert_eq!(result.status, Status::Ok, "{:?}", result.error_code);
        assert_eq!(result.requests, 2);
        assert_eq!(result.retries, 1);
        assert_eq!(result.rows, 1);
        assert_eq!(source.reports.load(Ordering::SeqCst), 1);
        let seen = server.await.expect("server");
        assert!(seen[0].contains("AKIDGEN0") && seen[0].contains("token-gen0"));
        assert!(
            seen[1].contains("AKIDGEN1") && seen[1].contains("token-gen1"),
            "{}",
            seen[1]
        );
    }

    #[tokio::test]
    async fn an_expired_token_with_no_refresh_ends_the_chain_with_its_code() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(listener, vec![(400, EXPIRED)]));
        let source = Arc::new(Scripted::new(false));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let mut shared = shared(addr, stop_rx, None);
        shared.creds = source.clone();
        let result = run(shared, spec(ecr_describe())).await;

        assert_eq!(result.status, Status::Error);
        assert_eq!(result.error_code.as_deref(), Some("ExpiredCredentials"));
        assert_eq!(result.requests, 1);
        assert_eq!(source.reports.load(Ordering::SeqCst), 1);
        server.await.expect("server");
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
        let (tx, rx) = async_channel::bounded(8);
        let chain = tokio::spawn(run(shared(addr, stop_rx, Some(tx)), spec(ecr_describe())));
        tokio::time::sleep(Duration::from_millis(100)).await;
        stop_tx.send(Stop::Deadline).expect("send");
        let result = chain.await.expect("chain");
        assert_eq!(result.status, Status::Timeout);
        assert_eq!(result.rows, 0);
        assert!(
            rx.recv().await.is_err(),
            "nothing was decoded, so nothing was sent"
        );
        server.abort();
    }

    const REPEATED: &str = r#"{"repositories":[{"repositoryName":"a"}],"nextToken":"same"}"#;

    #[tokio::test]
    async fn an_echoed_token_fails_the_chain_as_repeated() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(serve(listener, vec![(200, REPEATED), (200, REPEATED)]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let result = run(shared(addr, stop_rx, None), spec(ecr_describe())).await;
        assert_eq!(result.status, Status::Error);
        assert_eq!(result.error_code.as_deref(), Some("RepeatedToken"));
        assert_eq!(
            result.requests, 2,
            "the second page echoed the token and stopped the chain"
        );
        assert_eq!(result.retries, 0);
        server.await.expect("server");
    }

    #[tokio::test]
    async fn a_stale_keep_alive_connection_reconnects_without_a_retry() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(async move {
            // First connection: answer page 1, then close the idle connection.
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut buf = Vec::new();
            let _ = read_request(&mut sock, &mut buf).await;
            let head = format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\n\r\n", PAGE_1.len());
            sock.write_all(head.as_bytes()).await.expect("write");
            sock.write_all(PAGE_1.as_bytes()).await.expect("write");
            drop(sock);
            // Second connection: the reconnect serves page 2.
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut buf = Vec::new();
            let _ = read_request(&mut sock, &mut buf).await;
            let head = format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\n\r\n", PAGE_2.len());
            sock.write_all(head.as_bytes()).await.expect("write");
            sock.write_all(PAGE_2.as_bytes()).await.expect("write");
        });
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let result = run(shared(addr, stop_rx, None), spec(ecr_describe())).await;
        assert_eq!(result.status, Status::Ok, "{:?}", result.error_code);
        assert_eq!(result.pages, 2);
        assert_eq!(result.retries, 0, "a stale reuse is not a retry");
        assert_eq!(result.requests, 3);
        server.await.expect("server");
    }

    #[tokio::test]
    async fn a_name_that_does_not_resolve_is_not_retried() {
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let mut sh = shared("127.0.0.1:9".parse().expect("addr"), stop_rx, None);
        sh.over = Some(Override {
            tls: false,
            authority: "no such host name.invalid:80".into(),
        });
        let result = run(sh, spec(ecr_describe())).await;
        assert_eq!(result.status, Status::Unavailable);
        assert_eq!(result.error_code.as_deref(), Some("DnsNotFound"));
        assert_eq!(result.requests, 1);
        assert_eq!(result.retries, 0);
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
        let shared = shared(
            "127.0.0.1:9".parse().expect("addr"),
            watch::channel(Stop::Run).1,
            None,
        );
        let mut run = Run::new(&shared, spec(entry));
        let before = run.buf.buf.len();
        let err = run.decode(br#"{"repositories":[{"repositoryName":"ok"}"#);
        assert!(matches!(err, Err(Failure::Malformed)));
        assert_eq!(run.buf.buf.len(), before);
        assert_eq!(run.buf.rows, 0);
    }

    #[tokio::test]
    async fn time_spent_waiting_is_not_charged_to_the_chain_budget() {
        let clock = Arc::new(Clock::new());
        {
            let _waiting = clock.waiting();
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
        assert!(
            clock.charged() < Duration::from_millis(100),
            "{:?}",
            clock.charged()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(
            clock.charged() >= Duration::from_millis(150),
            "{:?}",
            clock.charged()
        );
        // The budget ends once 400 ms are charged: about 200 ms more from here.
        tokio::time::timeout(
            Duration::from_secs(2),
            spend(clock.clone(), Duration::from_millis(400)),
        )
        .await
        .expect("the budget ends on charged time");
    }

    #[tokio::test]
    async fn a_transient_resolver_failure_is_retried_and_never_cached() {
        let cache = DnsCache::default();
        // One failure is absorbed by the retries inside the lookup.
        cache.fail_next.store(1, Ordering::SeqCst);
        let recovered = cache.resolve("localhost:80").await;
        assert!(recovered.is_ok(), "{recovered:?}");
        assert_eq!(cache.lookups.load(Ordering::SeqCst), 2);

        // Failing every attempt: three lookups in all. The failure is not cached, so the
        // next chain looks the name up again.
        let failing = DnsCache::default();
        failing.fail_next.store(10, Ordering::SeqCst);
        let first = failing.resolve("example.invalid:80").await;
        assert_eq!(first, Err(DnsError::Transient(io::ErrorKind::TimedOut)));
        assert_eq!(
            failing.lookups.load(Ordering::SeqCst),
            retry::DNS_ATTEMPTS as usize
        );
        let second = failing.resolve("example.invalid:80").await;
        assert_eq!(second, first);
        assert_eq!(
            failing.lookups.load(Ordering::SeqCst),
            2 * retry::DNS_ATTEMPTS as usize,
            "a transient failure is looked up again, not answered from the cache"
        );
    }

    #[tokio::test]
    async fn a_confirmed_absence_is_cached() {
        let cache = DnsCache::default();
        let absent = "nonexistent.invalid:80";
        cache.absent_next.store(1, Ordering::SeqCst);
        assert_eq!(cache.resolve(absent).await, Err(DnsError::NotFound));
        assert_eq!(cache.lookups.load(Ordering::SeqCst), 1);
        assert_eq!(cache.resolve(absent).await, Err(DnsError::NotFound));
        assert_eq!(
            cache.lookups.load(Ordering::SeqCst),
            1,
            "a confirmed absence is answered from the cache"
        );
    }

    const RATE_LIMITED: &str = r#"{"__type":"ThrottlingException","message":"Rate exceeded"}"#;

    /// Rate limits do not use the page's attempts: nine throttles in a row (more than
    /// MAX_ATTEMPTS) still let the tenth request succeed, and the lane counts every throttle.
    #[tokio::test]
    async fn a_rate_limit_is_retried_by_the_lane_and_never_uses_the_page_attempts() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let mut script = vec![(400, RATE_LIMITED); 9];
        script.push((200, PAGE_2));
        let server = tokio::spawn(serve(listener, script));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let sh = shared(addr, stop_rx, None);
        let lanes = sh.lanes.clone();
        let result = run(sh, spec(ecr_describe())).await;

        assert_eq!(result.status, Status::Ok, "{:?}", result.error_code);
        assert_eq!(result.requests, 10);
        assert_eq!(result.retries, 9);
        assert_eq!(server.await.expect("server").len(), 10);
        let lane = lanes.snapshot();
        assert_eq!(lane.len(), 1, "{lane:?}");
        assert_eq!(lane[0].throttles, 9);
        assert_eq!(lane[0].requests, 10);
    }

    /// A chain that is always throttled ends at its budget, as a timeout, like any silent chain.
    #[tokio::test]
    async fn a_rate_limit_that_never_clears_ends_the_chain_at_its_budget() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut buf = Vec::new();
            loop {
                let _ = read_request(&mut sock, &mut buf).await;
                let head = format!(
                    "HTTP/1.1 400 X\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\n\r\n",
                    RATE_LIMITED.len()
                );
                if sock.write_all(head.as_bytes()).await.is_err()
                    || sock.write_all(RATE_LIMITED.as_bytes()).await.is_err()
                {
                    return;
                }
            }
        });
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let mut sh = shared(addr, stop_rx, None);
        sh.chain_budget = Duration::from_millis(1500);
        let result = run(sh, spec(ecr_describe())).await;

        assert_eq!(result.status, Status::Timeout);
        assert_eq!(result.error_code.as_deref(), Some(CHAIN_BUDGET));
        assert_eq!(result.rows, 0);
        assert!(result.retries >= 1, "the chain kept retrying");
        server.abort();
    }

    #[tokio::test]
    async fn a_throttled_lane_yields_the_only_chain_slot_to_another_region() {
        let blocked = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let healthy = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let blocked_addr = blocked.local_addr().unwrap();
        let healthy_addr = healthy.local_addr().unwrap();
        let (sent, received) = tokio::sync::oneshot::channel();
        let blocked_peer = tokio::spawn(async move {
            let (mut conn, _) = blocked.accept().await.unwrap();
            read_request(&mut conn, &mut Vec::new()).await;
            let headers = format!(
                "HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/x-amz-json-1.1\r\nRetry-After: 4\r\nContent-Length: {}\r\n\r\n",
                RATE_LIMITED.len()
            );
            conn.write_all(headers.as_bytes()).await.unwrap();
            conn.write_all(RATE_LIMITED.as_bytes()).await.unwrap();
            sent.send(()).unwrap();
            std::future::pending::<()>().await;
        });
        let healthy_peer = tokio::spawn(serve(healthy, vec![(200, PAGE_2)]));
        let (stop, stop_rx) = watch::channel(Stop::Run);
        let mut slow = shared(blocked_addr, stop_rx.clone(), None);
        slow.permits = Arc::new(Semaphore::new(1));
        let mut fast = shared(healthy_addr, stop_rx, None);
        fast.permits = slow.permits.clone();
        fast.lanes = slow.lanes.clone();
        let permits = slow.permits.clone();
        let slow = tokio::spawn(run(slow, spec(ecr_describe())));
        tokio::time::timeout(Duration::from_secs(2), received)
            .await
            .unwrap()
            .unwrap();
        let mut healthy_spec = spec(ecr_describe());
        healthy_spec.route =
            endpoints::routes(&healthy_spec.entry.meta, &["us-west-2".to_owned()]).remove(0);
        let result = tokio::time::timeout(Duration::from_secs(2), run(fast, healthy_spec)).await;
        stop.send(Stop::Aborted).unwrap();
        assert_eq!(slow.await.unwrap().status, Status::Aborted);
        blocked_peer.abort();
        let healthy_result = result.expect("healthy region waited for the blocked lane");
        assert_eq!(healthy_result.status, Status::Ok);
        assert_eq!(healthy_peer.await.unwrap().len(), 1);
        assert_eq!(permits.available_permits(), 1);
    }

    /// A page of `count` repositories, big enough that a few chains fill a small budget.
    fn big_page(count: usize) -> String {
        let repos: Vec<String> = (0..count)
            .map(|i| {
                format!(
                    r#"{{"repositoryName":"repo-{i:06}","repositoryArn":"arn:aws:ecr:us-east-1:123456789012:repository/repo-{i:06}","createdAt":1700000000}}"#
                )
            })
            .collect();
        format!(r#"{{"repositories":[{}]}}"#, repos.join(","))
    }

    /// Answers every connection with one request and `body`, then closes it.
    async fn serve_each(listener: TcpListener, body: String) {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let body = body.clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let _ = read_request(&mut sock, &mut buf).await;
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(body.as_bytes()).await;
            });
        }
    }

    #[tokio::test]
    async fn many_chains_share_a_tiny_budget_and_all_complete() {
        const CHAINS: usize = 8;
        const REPOS: usize = 2500;
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(serve_each(listener, big_page(REPOS)));

        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let (tx, rx) = async_channel::bounded::<Batch>(64);
        // Four consumers share one receiver, as the writers do. Each takes a batch,
        // "stores" it for a moment, then drops it, which releases its budget.
        let drains: Vec<_> = (0..4)
            .map(|_| {
                let rx = rx.clone();
                tokio::spawn(async move {
                    let mut rows = 0_u64;
                    while let Ok(batch) = rx.recv().await {
                        rows += batch.rows;
                        tokio::time::sleep(Duration::from_millis(2)).await;
                        drop(batch);
                    }
                    rows
                })
            })
            .collect();
        drop(rx);
        let mut shared = shared(addr, stop_rx, Some(tx));
        // A 1 MiB budget: each chain's page reserves 512 KiB, so only two fit at once.
        shared.budget = Arc::new(Semaphore::new(1024));
        shared.budget_units = 1024;
        shared.permits = Arc::new(Semaphore::new(CHAINS));

        let mut tasks = Vec::new();
        for _ in 0..CHAINS {
            tasks.push(tokio::spawn(run(shared.clone(), spec(ecr_describe()))));
        }
        drop(shared);
        let finished = tokio::time::timeout(Duration::from_secs(20), async {
            let mut out = Vec::new();
            for task in tasks {
                out.push(task.await.expect("chain task"));
            }
            out
        })
        .await
        .expect("no deadlock while the chains wait for budget");
        assert!(
            finished.iter().all(|r| r.status == Status::Ok),
            "{:?}",
            finished.iter().map(|r| r.status).collect::<Vec<_>>()
        );
        let mut rows = 0;
        for drain in drains {
            rows += drain.await.expect("drain");
        }
        assert_eq!(rows, (CHAINS * REPOS) as u64);
    }

    /// Accepts connections in turn. Connection `i` answers `keep[i]` requests with a page and
    /// then closes (`usize::MAX` keeps it open). Returns how many connections were accepted.
    async fn accepting(listener: TcpListener, keep: Vec<usize>) -> usize {
        let mut accepted = 0;
        for limit in keep {
            let (mut sock, _) = listener.accept().await.expect("accept");
            accepted += 1;
            tokio::spawn(async move {
                let mut buf = Vec::new();
                for _ in 0..limit {
                    read_request(&mut sock, &mut buf).await;
                    let head = format!(
                        "HTTP/1.1 200 X\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\n\r\n",
                        PAGE_2.len()
                    );
                    if sock.write_all(head.as_bytes()).await.is_err()
                        || sock.write_all(PAGE_2.as_bytes()).await.is_err()
                    {
                        return;
                    }
                }
            });
        }
        accepted
    }

    #[tokio::test]
    async fn a_finished_chain_hands_its_connection_to_the_next_chain_to_the_same_host() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(accepting(listener, vec![usize::MAX]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let shared = shared(addr, stop_rx, None);

        let first = run(shared.clone(), spec(ecr_describe())).await;
        let second = run(shared.clone(), spec(ecr_describe())).await;

        assert_eq!(first.status, Status::Ok, "{:?}", first.error_code);
        assert_eq!(second.status, Status::Ok, "{:?}", second.error_code);
        assert_eq!(first.requests + second.requests, 2);
        assert_eq!(second.retries, 0);
        // One connection served both chains.
        assert_eq!(server.await.expect("server"), 1);
    }

    #[tokio::test]
    async fn a_pooled_connection_the_server_closed_is_retried_once_on_a_new_one() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        // The first connection serves one request and closes, as if its keep-alive timed out.
        let server = tokio::spawn(accepting(listener, vec![1, usize::MAX]));
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let shared = shared(addr, stop_rx, None);

        let first = run(shared.clone(), spec(ecr_describe())).await;
        assert_eq!(first.status, Status::Ok, "{:?}", first.error_code);
        // The first chain's connection is pooled now, and the server has already closed it.
        let second = run(shared.clone(), spec(ecr_describe())).await;

        assert_eq!(second.status, Status::Ok, "{:?}", second.error_code);
        assert_eq!(second.rows, 1);
        assert_eq!(second.retries, 0, "the stale retry is not a backoff retry");
        assert_eq!(second.requests, 2, "one stale attempt and one fresh one");
        assert_eq!(server.await.expect("server"), 2);
    }

    #[tokio::test]
    async fn a_connection_that_says_connection_close_is_not_pooled_by_a_chain() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let (done, hold) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut buf = Vec::new();
            read_request(&mut sock, &mut buf).await;
            let head = format!(
                "HTTP/1.1 200 X\r\nConnection: close\r\nContent-Type: application/x-amz-json-1.1\r\nContent-Length: {}\r\n\r\n",
                PAGE_2.len()
            );
            sock.write_all(head.as_bytes()).await.expect("head");
            sock.write_all(PAGE_2.as_bytes()).await.expect("body");
            let _ = hold.await;
        });
        let (_stop_tx, stop_rx) = watch::channel(Stop::Run);
        let shared = shared(addr, stop_rx, None);
        let conns = shared.conns.clone();
        let result = run(shared, spec(ecr_describe())).await;
        assert_eq!(result.status, Status::Ok, "{:?}", result.error_code);
        let key = HostKey {
            addr,
            tls_name: None,
        };
        assert_eq!(conns.idle(&key), 0);
        let _ = done.send(());
        server.await.expect("server");
    }
}
