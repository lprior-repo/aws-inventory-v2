use std::collections::HashMap;
use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use tokio::net::UdpSocket;
use tokio::sync::OnceCell;
use tokio::time::Instant;

pub const TYPE_A: u16 = 1;
pub const TYPE_CNAME: u16 = 5;
pub const TYPE_SOA: u16 = 6;
pub const TYPE_AAAA: u16 = 28;
pub const CLASS_IN: u16 = 1;

pub const RCODE_NOERROR: u8 = 0;
pub const RCODE_SERVFAIL: u8 = 2;
pub const RCODE_NXDOMAIN: u8 = 3;

const DEFAULT_DNS_PORT: u16 = 53;
const DEFAULT_NDOTS: usize = 1;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(2);
const DEFAULT_ATTEMPTS: usize = 2;
const MIN_TIMEOUT_SECS: u64 = 1;
const MAX_TIMEOUT_SECS: u64 = 30;
const MIN_ATTEMPTS: usize = 1;
const MAX_ATTEMPTS: usize = 5;

const DEFAULT_MAX_CACHE_ENTRIES: usize = 16_384;
const DEFAULT_MIN_POSITIVE_TTL: Duration = Duration::from_secs(5);
const DEFAULT_MAX_POSITIVE_TTL: Duration = Duration::from_secs(300);
const DEFAULT_NEGATIVE_TTL: Duration = Duration::from_secs(30);
const DEFAULT_MAX_NEGATIVE_TTL: Duration = Duration::from_secs(60);

const HEADER_LEN: usize = 12;
const MAX_DNS_NAME_LEN: usize = 253;
const MAX_LABEL_LEN: usize = 63;
const MAX_POINTER_JUMPS: usize = 16;
const UDP_RECV_BUF_LEN: usize = 1500;
const MAX_MISMATCHED_PACKETS: usize = 8;

static TX_COUNTER: AtomicU64 = AtomicU64::new(1);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn next_tx_id() -> u16 {
    let seq = TX_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mixed = seq
        .wrapping_mul(0x9E37_79B9_7F4A_7C15_u64)
        .wrapping_add(0xBF58_476D_1CE4_E5B9_u64);
    let folded = (mixed ^ (mixed >> 16) ^ (mixed >> 32)) & 0xFFFF;
    u16::try_from(folded).unwrap_or(1)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedAddr {
    ips: Arc<[IpAddr]>,
    ttl: Duration,
    expires_at: Instant,
}

impl ResolvedAddr {
    pub fn new(ips: Arc<[IpAddr]>, ttl: Duration, expires_at: Instant) -> Self {
        Self {
            ips,
            ttl,
            expires_at,
        }
    }

    pub fn ips(&self) -> &[IpAddr] {
        &self.ips
    }

    pub fn socket_addrs(&self, port: u16) -> Vec<SocketAddr> {
        self.ips
            .iter()
            .copied()
            .map(|ip| SocketAddr::new(ip, port))
            .collect()
    }

    pub fn ttl(&self) -> Duration {
        self.ttl
    }

    pub fn expires_at(&self) -> Instant {
        self.expires_at
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        now >= self.expires_at
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DnsError {
    InvalidName(String),
    NoNameservers,
    NxDomain {
        name: String,
        ttl: Duration,
    },
    NoData {
        name: String,
        ttl: Duration,
    },
    ServerFailure {
        rcode: u8,
    },
    Timeout,
    MalformedPacket(&'static str),
    Io {
        kind: io::ErrorKind,
        message: String,
    },
}

impl DnsError {
    pub fn is_nxdomain(&self) -> bool {
        matches!(self, Self::NxDomain { .. })
    }

    pub fn into_io_error(self) -> io::Error {
        match self {
            Self::Io { kind, message } => io::Error::new(kind, message),
            Self::Timeout => io::Error::new(io::ErrorKind::TimedOut, "DNS query timed out"),
            Self::InvalidName(name) => io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid DNS name: {name}"),
            ),
            other => io::Error::other(other.to_string()),
        }
    }
}

impl fmt::Display for DnsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(name) => write!(f, "invalid DNS name: {name}"),
            Self::NoNameservers => write!(f, "no DNS nameservers configured"),
            Self::NxDomain { name, .. } => write!(f, "DNS NXDOMAIN for {name}"),
            Self::NoData { name, .. } => write!(f, "DNS NODATA for {name}"),
            Self::ServerFailure { rcode } => write!(f, "DNS server failure (RCODE {rcode})"),
            Self::Timeout => write!(f, "DNS lookup timed out"),
            Self::MalformedPacket(reason) => write!(f, "malformed DNS packet: {reason}"),
            Self::Io { message, .. } => write!(f, "DNS I/O error: {message}"),
        }
    }
}

impl std::error::Error for DnsError {}

impl From<io::Error> for DnsError {
    fn from(err: io::Error) -> Self {
        Self::Io {
            kind: err.kind(),
            message: err.to_string(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvConfig {
    pub nameservers: Vec<SocketAddr>,
    pub search: Vec<String>,
    pub ndots: usize,
    pub timeout: Duration,
    pub attempts: usize,
}

impl Default for ResolvConfig {
    fn default() -> Self {
        Self {
            nameservers: vec![SocketAddr::new(
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                DEFAULT_DNS_PORT,
            )],
            search: Vec::new(),
            ndots: DEFAULT_NDOTS,
            timeout: DEFAULT_TIMEOUT,
            attempts: DEFAULT_ATTEMPTS,
        }
    }
}

impl ResolvConfig {
    pub fn from_system() -> Self {
        match std::fs::read_to_string("/etc/resolv.conf") {
            Ok(contents) => Self::parse(&contents),
            Err(_) => Self::default(),
        }
    }

    pub fn with_nameservers(nameservers: Vec<SocketAddr>) -> Self {
        Self {
            nameservers,
            ..Self::default()
        }
    }

    pub fn parse(contents: &str) -> Self {
        let mut nameservers = Vec::new();
        let mut search = Vec::new();
        let mut ndots = DEFAULT_NDOTS;
        let mut timeout = DEFAULT_TIMEOUT;
        let mut attempts = DEFAULT_ATTEMPTS;

        for raw_line in contents.lines() {
            let line = raw_line.split(['#', ';']).next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let mut tokens = line.split_whitespace();
            let Some(directive) = tokens.next() else {
                continue;
            };
            match directive {
                "nameserver" => {
                    if let Some(raw_addr) = tokens.next() {
                        let ip_str = raw_addr.split('%').next().unwrap_or(raw_addr);
                        if let Ok(ip) = ip_str.parse::<IpAddr>() {
                            let addr = SocketAddr::new(ip, DEFAULT_DNS_PORT);
                            if !nameservers.contains(&addr) {
                                nameservers.push(addr);
                            }
                        }
                    }
                }
                "search" => {
                    search.clear();
                    for domain in tokens {
                        let cleaned = domain.trim_end_matches('.').to_ascii_lowercase();
                        if !cleaned.is_empty() {
                            search.push(cleaned);
                        }
                    }
                }
                "domain" => {
                    if let Some(domain) = tokens.next() {
                        let cleaned = domain.trim_end_matches('.').to_ascii_lowercase();
                        search.clear();
                        if !cleaned.is_empty() {
                            search.push(cleaned);
                        }
                    }
                }
                "options" => {
                    for opt in tokens {
                        if let Some(parsed) = opt
                            .strip_prefix("ndots:")
                            .and_then(|val| val.parse::<usize>().ok())
                        {
                            ndots = parsed.min(15);
                        } else if let Some(secs) = opt
                            .strip_prefix("timeout:")
                            .and_then(|val| val.parse::<u64>().ok())
                        {
                            timeout =
                                Duration::from_secs(secs.clamp(MIN_TIMEOUT_SECS, MAX_TIMEOUT_SECS));
                        } else if let Some(parsed) = opt
                            .strip_prefix("attempts:")
                            .and_then(|val| val.parse::<usize>().ok())
                        {
                            attempts = parsed.clamp(MIN_ATTEMPTS, MAX_ATTEMPTS);
                        }
                    }
                }
                _ => {}
            }
        }

        if nameservers.is_empty() {
            nameservers.push(SocketAddr::new(
                IpAddr::V4(Ipv4Addr::LOCALHOST),
                DEFAULT_DNS_PORT,
            ));
        }

        Self {
            nameservers,
            search,
            ndots,
            timeout,
            attempts,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedResponse {
    pub rcode: u8,
    pub truncated: bool,
    pub ips: Vec<IpAddr>,
    pub min_ttl: Option<u32>,
    pub negative_ttl: Option<u32>,
}

fn normalize_name(host: &str) -> Result<String, DnsError> {
    let trimmed = host.trim();
    let stripped = trimmed.strip_suffix('.').unwrap_or(trimmed);
    if stripped.is_empty() || stripped.len() > MAX_DNS_NAME_LEN {
        return Err(DnsError::InvalidName(host.to_owned()));
    }
    let mut normalized = String::with_capacity(stripped.len());
    for (idx, label) in stripped.split('.').enumerate() {
        if label.is_empty() || label.len() > MAX_LABEL_LEN {
            return Err(DnsError::InvalidName(host.to_owned()));
        }
        if !label.is_ascii() {
            return Err(DnsError::InvalidName(host.to_owned()));
        }
        if idx > 0 {
            normalized.push('.');
        }
        normalized.push_str(&label.to_ascii_lowercase());
    }
    Ok(normalized)
}

pub fn encode_query(id: u16, name: &str, qtype: u16) -> Result<Vec<u8>, DnsError> {
    let normalized = normalize_name(name)?;
    let capacity = HEADER_LEN
        .saturating_add(normalized.len())
        .saturating_add(6);
    let mut buf = Vec::with_capacity(capacity);

    buf.extend_from_slice(&id.to_be_bytes());
    buf.extend_from_slice(&0x0100_u16.to_be_bytes());
    buf.extend_from_slice(&1_u16.to_be_bytes());
    buf.extend_from_slice(&0_u16.to_be_bytes());
    buf.extend_from_slice(&0_u16.to_be_bytes());
    buf.extend_from_slice(&0_u16.to_be_bytes());

    for label in normalized.split('.') {
        let label_len =
            u8::try_from(label.len()).map_err(|_| DnsError::InvalidName(name.to_owned()))?;
        buf.push(label_len);
        buf.extend_from_slice(label.as_bytes());
    }
    buf.push(0);

    buf.extend_from_slice(&qtype.to_be_bytes());
    buf.extend_from_slice(&CLASS_IN.to_be_bytes());

    Ok(buf)
}

fn read_u16(packet: &[u8], offset: usize) -> Result<u16, DnsError> {
    let end = offset
        .checked_add(2)
        .ok_or(DnsError::MalformedPacket("offset overflow"))?;
    let bytes = packet
        .get(offset..end)
        .ok_or(DnsError::MalformedPacket("unexpected EOF reading u16"))?;
    let b0 = *bytes
        .first()
        .ok_or(DnsError::MalformedPacket("missing byte"))?;
    let b1 = *bytes
        .get(1)
        .ok_or(DnsError::MalformedPacket("missing byte"))?;
    Ok(u16::from_be_bytes([b0, b1]))
}

fn read_u32(packet: &[u8], offset: usize) -> Result<u32, DnsError> {
    let end = offset
        .checked_add(4)
        .ok_or(DnsError::MalformedPacket("offset overflow"))?;
    let bytes = packet
        .get(offset..end)
        .ok_or(DnsError::MalformedPacket("unexpected EOF reading u32"))?;
    let b0 = *bytes
        .first()
        .ok_or(DnsError::MalformedPacket("missing byte"))?;
    let b1 = *bytes
        .get(1)
        .ok_or(DnsError::MalformedPacket("missing byte"))?;
    let b2 = *bytes
        .get(2)
        .ok_or(DnsError::MalformedPacket("missing byte"))?;
    let b3 = *bytes
        .get(3)
        .ok_or(DnsError::MalformedPacket("missing byte"))?;
    Ok(u32::from_be_bytes([b0, b1, b2, b3]))
}

fn skip_name(packet: &[u8], start: usize) -> Result<usize, DnsError> {
    let mut pos = start;
    let mut after_name: Option<usize> = None;
    let mut jumps: usize = 0;

    loop {
        let len_byte = *packet
            .get(pos)
            .ok_or(DnsError::MalformedPacket("truncated domain name"))?;
        if len_byte == 0 {
            let end = pos
                .checked_add(1)
                .ok_or(DnsError::MalformedPacket("offset overflow"))?;
            return Ok(after_name.unwrap_or(end));
        }
        let tag = len_byte & 0xC0;
        if tag == 0xC0 {
            if jumps >= MAX_POINTER_JUMPS {
                return Err(DnsError::MalformedPacket("compression pointer loop"));
            }
            let next_byte = *packet
                .get(
                    pos.checked_add(1)
                        .ok_or(DnsError::MalformedPacket("offset overflow"))?,
                )
                .ok_or(DnsError::MalformedPacket("truncated compression pointer"))?;
            if after_name.is_none() {
                after_name = Some(
                    pos.checked_add(2)
                        .ok_or(DnsError::MalformedPacket("offset overflow"))?,
                );
            }
            let ptr = usize::from(u16::from_be_bytes([len_byte & 0x3F, next_byte]));
            if ptr >= packet.len() {
                return Err(DnsError::MalformedPacket(
                    "compression pointer out of bounds",
                ));
            }
            pos = ptr;
            jumps = jumps.saturating_add(1);
        } else if tag == 0 {
            let label_len = usize::from(len_byte);
            pos = pos
                .checked_add(1)
                .and_then(|p| p.checked_add(label_len))
                .ok_or(DnsError::MalformedPacket("label offset overflow"))?;
            if pos > packet.len() {
                return Err(DnsError::MalformedPacket("label exceeds packet length"));
            }
        } else {
            return Err(DnsError::MalformedPacket("invalid label tag bits"));
        }
    }
}

fn parse_soa_minimum(packet: &[u8], rdata_start: usize, rdata_end: usize) -> Option<u32> {
    let after_mname = skip_name(packet, rdata_start).ok()?;
    let after_rname = skip_name(packet, after_mname).ok()?;
    let min_offset = after_rname.checked_add(16)?;
    if min_offset.checked_add(4)? > rdata_end {
        return None;
    }
    read_u32(packet, min_offset).ok()
}

pub fn parse_response(packet: &[u8], expected_id: u16) -> Result<ParsedResponse, DnsError> {
    if packet.len() < HEADER_LEN {
        return Err(DnsError::MalformedPacket(
            "packet shorter than 12-byte header",
        ));
    }
    let id = read_u16(packet, 0)?;
    if id != expected_id {
        return Err(DnsError::MalformedPacket("transaction ID mismatch"));
    }
    let flags = read_u16(packet, 2)?;
    if (flags & 0x8000) == 0 {
        return Err(DnsError::MalformedPacket(
            "packet is a query, not a response",
        ));
    }
    let truncated = (flags & 0x0200) != 0;
    let rcode = u8::try_from(flags & 0x000F).unwrap_or(RCODE_SERVFAIL);

    let qdcount = usize::from(read_u16(packet, 4)?);
    let ancount = usize::from(read_u16(packet, 6)?);
    let nscount = usize::from(read_u16(packet, 8)?);

    let mut offset = HEADER_LEN;

    for _ in 0..qdcount {
        offset = skip_name(packet, offset)?;
        offset = offset
            .checked_add(4)
            .ok_or(DnsError::MalformedPacket("question offset overflow"))?;
        if offset > packet.len() {
            return Err(DnsError::MalformedPacket("truncated question section"));
        }
    }

    let mut ips = Vec::new();
    let mut min_ttl: Option<u32> = None;

    for _ in 0..ancount {
        offset = skip_name(packet, offset)?;
        let rtype = read_u16(packet, offset)?;
        let rclass = read_u16(
            packet,
            offset
                .checked_add(2)
                .ok_or(DnsError::MalformedPacket("offset overflow"))?,
        )?;
        let ttl = read_u32(
            packet,
            offset
                .checked_add(4)
                .ok_or(DnsError::MalformedPacket("offset overflow"))?,
        )?;
        let rdlength = usize::from(read_u16(
            packet,
            offset
                .checked_add(8)
                .ok_or(DnsError::MalformedPacket("offset overflow"))?,
        )?);
        let rdata_start = offset
            .checked_add(10)
            .ok_or(DnsError::MalformedPacket("offset overflow"))?;
        let rdata_end = rdata_start
            .checked_add(rdlength)
            .ok_or(DnsError::MalformedPacket("rdata offset overflow"))?;
        let rdata = packet
            .get(rdata_start..rdata_end)
            .ok_or(DnsError::MalformedPacket("truncated answer rdata"))?;

        if rclass == CLASS_IN {
            let parsed_ip = match (rtype, rdlength) {
                (TYPE_A, 4) => <[u8; 4]>::try_from(rdata)
                    .ok()
                    .map(|octets| IpAddr::V4(Ipv4Addr::from(octets))),
                (TYPE_AAAA, 16) => <[u8; 16]>::try_from(rdata)
                    .ok()
                    .map(|octets| IpAddr::V6(Ipv6Addr::from(octets))),
                _ => None,
            };
            if let Some(ip) = parsed_ip {
                if !ips.contains(&ip) {
                    ips.push(ip);
                }
                min_ttl = Some(min_ttl.map_or(ttl, |cur| cur.min(ttl)));
            }
        }
        offset = rdata_end;
    }

    let mut negative_ttl: Option<u32> = None;
    for _ in 0..nscount {
        if offset >= packet.len() {
            break;
        }
        offset = skip_name(packet, offset)?;
        let rtype = read_u16(packet, offset)?;
        let rclass = read_u16(
            packet,
            offset
                .checked_add(2)
                .ok_or(DnsError::MalformedPacket("offset overflow"))?,
        )?;
        let rr_ttl = read_u32(
            packet,
            offset
                .checked_add(4)
                .ok_or(DnsError::MalformedPacket("offset overflow"))?,
        )?;
        let rdlength = usize::from(read_u16(
            packet,
            offset
                .checked_add(8)
                .ok_or(DnsError::MalformedPacket("offset overflow"))?,
        )?);
        let rdata_start = offset
            .checked_add(10)
            .ok_or(DnsError::MalformedPacket("offset overflow"))?;
        let rdata_end = rdata_start
            .checked_add(rdlength)
            .ok_or(DnsError::MalformedPacket("authority rdata overflow"))?;
        if rdata_end > packet.len() {
            return Err(DnsError::MalformedPacket("truncated authority rdata"));
        }

        if let Some(soa_min) = (rclass == CLASS_IN && rtype == TYPE_SOA)
            .then(|| parse_soa_minimum(packet, rdata_start, rdata_end))
            .flatten()
        {
            let candidate = rr_ttl.min(soa_min);
            negative_ttl = Some(negative_ttl.map_or(candidate, |cur| cur.min(candidate)));
        }
        offset = rdata_end;
    }

    Ok(ParsedResponse {
        rcode,
        truncated,
        ips,
        min_ttl,
        negative_ttl,
    })
}

#[derive(Clone)]
enum CacheEntry {
    Positive(ResolvedAddr),
    Negative {
        nxdomain: bool,
        ttl: Duration,
        expires_at: Instant,
    },
}

impl CacheEntry {
    fn expires_at(&self) -> Instant {
        match self {
            Self::Positive(addr) => addr.expires_at,
            Self::Negative { expires_at, .. } => *expires_at,
        }
    }

    fn is_expired(&self, now: Instant) -> bool {
        now >= self.expires_at()
    }
}

pub struct DnsCache {
    entries: Mutex<HashMap<Box<str>, CacheEntry>>,
    max_entries: usize,
    min_positive_ttl: Duration,
    max_positive_ttl: Duration,
    default_negative_ttl: Duration,
    max_negative_ttl: Duration,
}

impl Default for DnsCache {
    fn default() -> Self {
        Self::new()
    }
}

impl DnsCache {
    pub fn new() -> Self {
        Self::with_limits(
            DEFAULT_MAX_CACHE_ENTRIES,
            DEFAULT_MIN_POSITIVE_TTL,
            DEFAULT_MAX_POSITIVE_TTL,
            DEFAULT_NEGATIVE_TTL,
            DEFAULT_MAX_NEGATIVE_TTL,
        )
    }

    pub fn with_limits(
        max_entries: usize,
        min_positive_ttl: Duration,
        max_positive_ttl: Duration,
        default_negative_ttl: Duration,
        max_negative_ttl: Duration,
    ) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            max_entries: max_entries.max(1),
            min_positive_ttl,
            max_positive_ttl: max_positive_ttl.max(min_positive_ttl),
            default_negative_ttl,
            max_negative_ttl,
        }
    }

    pub fn get(&self, host: &str, now: Instant) -> Option<Result<ResolvedAddr, DnsError>> {
        let mut entries = lock(&self.entries);
        let entry = entries.get(host)?;
        if entry.is_expired(now) {
            entries.remove(host);
            return None;
        }
        match entry {
            CacheEntry::Positive(addr) => Some(Ok(addr.clone())),
            CacheEntry::Negative { nxdomain, ttl, .. } => {
                if *nxdomain {
                    Some(Err(DnsError::NxDomain {
                        name: host.to_owned(),
                        ttl: *ttl,
                    }))
                } else {
                    Some(Err(DnsError::NoData {
                        name: host.to_owned(),
                        ttl: *ttl,
                    }))
                }
            }
        }
    }

    pub fn insert_positive(
        &self,
        host: &str,
        ips: Arc<[IpAddr]>,
        raw_ttl: Duration,
        now: Instant,
    ) -> ResolvedAddr {
        let ttl = raw_ttl.clamp(self.min_positive_ttl, self.max_positive_ttl);
        let expires_at = now.checked_add(ttl).unwrap_or(now);
        let resolved = ResolvedAddr::new(ips, ttl, expires_at);
        let mut entries = lock(&self.entries);
        self.evict_if_needed(&mut entries, now);
        entries.insert(host.into(), CacheEntry::Positive(resolved.clone()));
        resolved
    }

    pub fn insert_negative(
        &self,
        host: &str,
        nxdomain: bool,
        raw_ttl: Option<Duration>,
        now: Instant,
    ) -> DnsError {
        let ttl = raw_ttl
            .unwrap_or(self.default_negative_ttl)
            .min(self.max_negative_ttl);
        let expires_at = now.checked_add(ttl).unwrap_or(now);
        if !ttl.is_zero() {
            let mut entries = lock(&self.entries);
            self.evict_if_needed(&mut entries, now);
            entries.insert(
                host.into(),
                CacheEntry::Negative {
                    nxdomain,
                    ttl,
                    expires_at,
                },
            );
        }
        if nxdomain {
            DnsError::NxDomain {
                name: host.to_owned(),
                ttl,
            }
        } else {
            DnsError::NoData {
                name: host.to_owned(),
                ttl,
            }
        }
    }

    fn evict_if_needed(&self, entries: &mut HashMap<Box<str>, CacheEntry>, now: Instant) {
        if entries.len() < self.max_entries {
            return;
        }
        entries.retain(|_, entry| !entry.is_expired(now));
        if entries.len() < self.max_entries {
            return;
        }
        if let Some(oldest_key) = entries
            .iter()
            .min_by_key(|(_, entry)| entry.expires_at())
            .map(|(k, _)| k.clone())
        {
            entries.remove(&oldest_key);
        }
    }

    pub fn invalidate(&self, host: &str) {
        lock(&self.entries).remove(host);
    }

    pub fn clear(&self) {
        lock(&self.entries).clear();
    }

    pub fn len(&self) -> usize {
        lock(&self.entries).len()
    }

    pub fn is_empty(&self) -> bool {
        lock(&self.entries).is_empty()
    }
}

struct InFlight {
    result: OnceCell<Result<ResolvedAddr, DnsError>>,
    flights: Weak<Mutex<HashMap<Box<str>, Weak<InFlight>>>>,
    key: Box<str>,
}

impl Drop for InFlight {
    fn drop(&mut self) {
        if self.result.initialized() {
            return;
        }
        let Some(flights) = self.flights.upgrade() else {
            return;
        };
        let mut guard = lock(&flights);
        if guard
            .get(&self.key)
            .is_some_and(|current| std::ptr::eq(current.as_ptr(), self))
        {
            guard.remove(&self.key);
        }
    }
}

#[derive(Clone)]
pub struct DnsResolver {
    config: Arc<ResolvConfig>,
    cache: Arc<DnsCache>,
    flights: Arc<Mutex<HashMap<Box<str>, Weak<InFlight>>>>,
}

impl Default for DnsResolver {
    fn default() -> Self {
        Self::from_system()
    }
}

impl DnsResolver {
    pub fn from_system() -> Self {
        Self::with_config(ResolvConfig::from_system())
    }

    pub fn with_config(config: ResolvConfig) -> Self {
        Self::with_config_and_cache(config, Arc::new(DnsCache::new()))
    }

    pub fn with_config_and_cache(config: ResolvConfig, cache: Arc<DnsCache>) -> Self {
        Self {
            config: Arc::new(config),
            cache,
            flights: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn cache(&self) -> &Arc<DnsCache> {
        &self.cache
    }

    pub fn config(&self) -> &ResolvConfig {
        &self.config
    }

    pub async fn resolve(&self, host: &str) -> Result<ResolvedAddr, DnsError> {
        let trimmed = host.trim();
        let unbracketed = trimmed
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(trimmed);
        if let Ok(ip) = unbracketed.parse::<IpAddr>() {
            let now = Instant::now();
            let ttl = Duration::from_secs(3600);
            let expires_at = now.checked_add(ttl).unwrap_or(now);
            return Ok(ResolvedAddr::new(Arc::from([ip]), ttl, expires_at));
        }

        let has_trailing_dot = trimmed.ends_with('.');
        let normalized = normalize_name(trimmed)?;
        let now = Instant::now();
        if let Some(cached) = self.cache.get(&normalized, now) {
            return cached;
        }

        let key: Box<str> = normalized.as_str().into();
        let flight = {
            let mut flights = lock(&self.flights);
            if let Some(existing) = flights.get(&key).and_then(Weak::upgrade) {
                existing
            } else {
                let created = Arc::new(InFlight {
                    result: OnceCell::new(),
                    flights: Arc::downgrade(&self.flights),
                    key: key.clone(),
                });
                flights.insert(key.clone(), Arc::downgrade(&created));
                created
            }
        };
        let flight_weak = Arc::downgrade(&flight);

        let result = flight
            .result
            .get_or_init(|| async {
                let outcome = self.resolve_uncached(&normalized, has_trailing_dot).await;
                let mut flights = lock(&self.flights);
                if flights
                    .get(&key)
                    .is_some_and(|current| current.ptr_eq(&flight_weak))
                {
                    flights.remove(&key);
                }
                outcome
            })
            .await;

        result.clone()
    }

    pub async fn resolve_socket_addrs(
        &self,
        host: &str,
        port: u16,
    ) -> Result<Vec<SocketAddr>, DnsError> {
        let resolved = self.resolve(host).await?;
        Ok(resolved.socket_addrs(port))
    }

    async fn resolve_uncached(
        &self,
        normalized: &str,
        has_trailing_dot: bool,
    ) -> Result<ResolvedAddr, DnsError> {
        if self.config.nameservers.is_empty() {
            return Err(DnsError::NoNameservers);
        }

        let candidates = self.search_candidates(normalized, has_trailing_dot);
        let mut last_err: Option<DnsError> = None;

        for candidate in &candidates {
            match self.query_both(candidate).await {
                Ok((ips, ttl)) => {
                    let now = Instant::now();
                    return Ok(self.cache.insert_positive(normalized, ips, ttl, now));
                }
                Err(QueryOutcome::NxDomain { negative_ttl }) => {
                    last_err = Some(DnsError::NxDomain {
                        name: normalized.to_owned(),
                        ttl: negative_ttl.unwrap_or(self.cache.default_negative_ttl),
                    });
                }
                Err(QueryOutcome::NoData { negative_ttl }) => {
                    let now = Instant::now();
                    return Err(self
                        .cache
                        .insert_negative(normalized, false, negative_ttl, now));
                }
                Err(QueryOutcome::Transient(err)) => {
                    return Err(err);
                }
            }
        }

        match last_err {
            Some(DnsError::NxDomain { ttl, .. }) => {
                let now = Instant::now();
                Err(self.cache.insert_negative(normalized, true, Some(ttl), now))
            }
            Some(err) => Err(err),
            None => Err(DnsError::NoNameservers),
        }
    }

    fn search_candidates(&self, normalized: &str, has_trailing_dot: bool) -> Vec<String> {
        let dot_count = normalized.bytes().filter(|&b| b == b'.').count();
        if has_trailing_dot || self.config.search.is_empty() || dot_count >= self.config.ndots {
            return vec![normalized.to_owned()];
        }
        let mut list = Vec::with_capacity(self.config.search.len().saturating_add(1));
        for domain in &self.config.search {
            let candidate = format!("{normalized}.{domain}");
            if candidate.len() <= MAX_DNS_NAME_LEN {
                list.push(candidate);
            }
        }
        list.push(normalized.to_owned());
        list
    }

    async fn query_both(&self, name: &str) -> Result<(Arc<[IpAddr]>, Duration), QueryOutcome> {
        let (a_res, aaaa_res) = tokio::join!(
            self.query_single_type(name, TYPE_A),
            self.query_single_type(name, TYPE_AAAA),
        );

        let mut ips = Vec::new();
        let mut min_ttl: Option<u32> = None;
        let mut saw_nxdomain = false;
        let mut saw_nodata = false;
        let mut min_neg_ttl: Option<u32> = None;
        let mut transient_err: Option<DnsError> = None;

        for outcome in [a_res, aaaa_res] {
            match outcome {
                Ok(parsed) => {
                    if parsed.rcode == RCODE_NOERROR {
                        if parsed.ips.is_empty() {
                            saw_nodata = true;
                            if let Some(neg) = parsed.negative_ttl {
                                min_neg_ttl = Some(min_neg_ttl.map_or(neg, |c| c.min(neg)));
                            }
                        } else {
                            for ip in parsed.ips {
                                if !ips.contains(&ip) {
                                    ips.push(ip);
                                }
                            }
                            if let Some(ttl) = parsed.min_ttl {
                                min_ttl = Some(min_ttl.map_or(ttl, |c| c.min(ttl)));
                            }
                        }
                    } else if parsed.rcode == RCODE_NXDOMAIN {
                        saw_nxdomain = true;
                        if let Some(neg) = parsed.negative_ttl {
                            min_neg_ttl = Some(min_neg_ttl.map_or(neg, |c| c.min(neg)));
                        }
                    } else {
                        transient_err = Some(DnsError::ServerFailure {
                            rcode: parsed.rcode,
                        });
                    }
                }
                Err(err) => {
                    transient_err = Some(err);
                }
            }
        }

        if !ips.is_empty() {
            let ttl_secs = min_ttl.unwrap_or(60);
            return Ok((Arc::from(ips), Duration::from_secs(u64::from(ttl_secs))));
        }

        let neg_duration = min_neg_ttl.map(|secs| Duration::from_secs(u64::from(secs)));
        if saw_nxdomain && transient_err.is_none() {
            return Err(QueryOutcome::NxDomain {
                negative_ttl: neg_duration,
            });
        }
        if saw_nodata && transient_err.is_none() {
            return Err(QueryOutcome::NoData {
                negative_ttl: neg_duration,
            });
        }
        Err(QueryOutcome::Transient(
            transient_err.unwrap_or(DnsError::Timeout),
        ))
    }

    async fn query_single_type(&self, name: &str, qtype: u16) -> Result<ParsedResponse, DnsError> {
        let mut last_err = DnsError::Timeout;
        for _attempt in 0..self.config.attempts {
            for &nameserver in &self.config.nameservers {
                match self.exchange_udp(nameserver, name, qtype).await {
                    Ok(resp) if resp.rcode == RCODE_NOERROR || resp.rcode == RCODE_NXDOMAIN => {
                        return Ok(resp);
                    }
                    Ok(resp) => {
                        last_err = DnsError::ServerFailure { rcode: resp.rcode };
                    }
                    Err(err) => {
                        last_err = err;
                    }
                }
            }
        }
        Err(last_err)
    }

    async fn exchange_udp(
        &self,
        nameserver: SocketAddr,
        name: &str,
        qtype: u16,
    ) -> Result<ParsedResponse, DnsError> {
        let tx_id = next_tx_id();
        let query = encode_query(tx_id, name, qtype)?;
        let bind_addr: SocketAddr = match nameserver {
            SocketAddr::V4(_) => SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 0),
            SocketAddr::V6(_) => SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0),
        };
        let socket = UdpSocket::bind(bind_addr).await?;
        socket.connect(nameserver).await?;
        let _sent = socket.send(&query).await?;

        let deadline = Instant::now()
            .checked_add(self.config.timeout)
            .unwrap_or_else(Instant::now);
        let mut buf = [0_u8; UDP_RECV_BUF_LEN];

        for _ in 0..MAX_MISMATCHED_PACKETS {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(DnsError::Timeout);
            }
            let recv_len = match tokio::time::timeout(remaining, socket.recv(&mut buf)).await {
                Ok(Ok(n)) => n,
                Ok(Err(err)) => return Err(DnsError::from(err)),
                Err(_) => return Err(DnsError::Timeout),
            };
            let packet = buf
                .get(..recv_len)
                .ok_or(DnsError::MalformedPacket("recv length out of bounds"))?;
            match parse_response(packet, tx_id) {
                Ok(parsed) => return Ok(parsed),
                Err(DnsError::MalformedPacket("transaction ID mismatch")) => {
                    continue;
                }
                Err(err) => return Err(err),
            }
        }

        Err(DnsError::Timeout)
    }
}

enum QueryOutcome {
    NxDomain { negative_ttl: Option<Duration> },
    NoData { negative_ttl: Option<Duration> },
    Transient(DnsError),
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tokio::net::UdpSocket;
    use tokio::time::Instant;

    use super::{
        CLASS_IN, DnsCache, DnsError, DnsResolver, RCODE_NOERROR, RCODE_NXDOMAIN, RCODE_SERVFAIL,
        ResolvConfig, TYPE_A, TYPE_AAAA, TYPE_CNAME, TYPE_SOA, encode_query, parse_response,
    };

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn ensure(condition: bool, message: &str) -> TestResult {
        if condition {
            Ok(())
        } else {
            Err(message.into())
        }
    }

    fn build_response(
        tx_id: u16,
        rcode: u8,
        question: &[u8],
        answers: &[(u16, u32, &[u8])],
        soa_ttl: Option<(u32, u32)>,
    ) -> Vec<u8> {
        let mut pkt = Vec::new();
        pkt.extend_from_slice(&tx_id.to_be_bytes());
        let flags = 0x8180_u16 | u16::from(rcode & 0x0F);
        pkt.extend_from_slice(&flags.to_be_bytes());
        pkt.extend_from_slice(&1_u16.to_be_bytes());
        pkt.extend_from_slice(&u16::try_from(answers.len()).unwrap_or(0).to_be_bytes());
        let nscount: u16 = if soa_ttl.is_some() { 1 } else { 0 };
        pkt.extend_from_slice(&nscount.to_be_bytes());
        pkt.extend_from_slice(&0_u16.to_be_bytes());

        pkt.extend_from_slice(question);

        for &(rtype, ttl, rdata) in answers {
            pkt.extend_from_slice(&[0xC0, 0x0C]);
            pkt.extend_from_slice(&rtype.to_be_bytes());
            pkt.extend_from_slice(&CLASS_IN.to_be_bytes());
            pkt.extend_from_slice(&ttl.to_be_bytes());
            pkt.extend_from_slice(&u16::try_from(rdata.len()).unwrap_or(0).to_be_bytes());
            pkt.extend_from_slice(rdata);
        }

        if let Some((rr_ttl, soa_min)) = soa_ttl {
            pkt.extend_from_slice(&[0xC0, 0x0C]);
            pkt.extend_from_slice(&TYPE_SOA.to_be_bytes());
            pkt.extend_from_slice(&CLASS_IN.to_be_bytes());
            pkt.extend_from_slice(&rr_ttl.to_be_bytes());
            pkt.extend_from_slice(&22_u16.to_be_bytes());
            pkt.push(0);
            pkt.push(0);
            pkt.extend_from_slice(&1_u32.to_be_bytes());
            pkt.extend_from_slice(&3600_u32.to_be_bytes());
            pkt.extend_from_slice(&600_u32.to_be_bytes());
            pkt.extend_from_slice(&86400_u32.to_be_bytes());
            pkt.extend_from_slice(&soa_min.to_be_bytes());
        }

        pkt
    }

    #[test]
    fn parses_resolv_conf_directives_and_comments() -> TestResult {
        let sample = "\
            # Generated by networkd\n\
            ; Semicolon comment\n\
            nameserver 10.0.0.2 # VPC resolver\n\
            nameserver 2001:4860:4860::8888\n\
            nameserver fe80::1%eth0\n\
            search us-east-1.compute.internal. example.com\n\
            options ndots:2 timeout:3 attempts:4\n";
        let cfg = ResolvConfig::parse(sample);
        ensure(cfg.nameservers.len() == 3, "expected 3 nameservers")?;
        ensure(
            cfg.nameservers.first().copied()
                == Some(SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)), 53)),
            "first nameserver mismatch",
        )?;
        ensure(
            cfg.search == vec!["us-east-1.compute.internal", "example.com"],
            "search list mismatch",
        )?;
        ensure(cfg.ndots == 2, "ndots mismatch")?;
        ensure(cfg.timeout == Duration::from_secs(3), "timeout mismatch")?;
        ensure(cfg.attempts == 4, "attempts mismatch")
    }

    #[test]
    fn wire_encode_and_parse_a_aaaa_cname_and_soa() -> TestResult {
        let query = encode_query(0x1234, "ec2.us-east-1.amazonaws.com.", TYPE_A)?;
        let question = query.get(12..).ok_or("missing question")?;

        let v4 = [52_u8, 46, 152, 10];
        let v6 = Ipv6Addr::new(0x2600, 0x1f18, 0, 0, 0, 0, 0, 1).octets();
        let cname_rdata = [0_u8];
        let resp_bytes = build_response(
            0x1234,
            RCODE_NOERROR,
            question,
            &[
                (TYPE_CNAME, 120, &cname_rdata),
                (TYPE_A, 60, &v4),
                (TYPE_AAAA, 45, &v6),
            ],
            None,
        );

        let parsed = parse_response(&resp_bytes, 0x1234)?;
        ensure(parsed.rcode == RCODE_NOERROR, "unexpected rcode")?;
        ensure(parsed.ips.len() == 2, "expected A and AAAA")?;
        ensure(parsed.min_ttl == Some(45), "min_ttl should be 45")?;

        let nx_bytes = build_response(0x5678, RCODE_NXDOMAIN, question, &[], Some((90, 25)));
        let parsed_nx = parse_response(&nx_bytes, 0x5678)?;
        ensure(parsed_nx.rcode == RCODE_NXDOMAIN, "expected NXDOMAIN")?;
        ensure(
            parsed_nx.negative_ttl == Some(25),
            "SOA negative TTL should be min(90, 25) = 25",
        )?;

        let mut loop_pkt = vec![0_u8; 16];
        let header: [u8; 12] = [0x11, 0x11, 0x81, 0x80, 0, 1, 0, 0, 0, 0, 0, 0];
        loop_pkt[..12].copy_from_slice(&header);
        loop_pkt[12] = 0xC0;
        loop_pkt[13] = 0x0C;
        ensure(
            matches!(
                parse_response(&loop_pkt, 0x1111),
                Err(DnsError::MalformedPacket(_))
            ),
            "compression loop should return MalformedPacket",
        )
    }

    #[tokio::test]
    async fn resolves_over_udp_caches_positive_and_coalesces_single_flight() -> TestResult {
        let server = UdpSocket::bind("127.0.0.1:0").await?;
        let server_addr = server.local_addr()?;
        let query_count = Arc::new(AtomicUsize::new(0));
        let server_queries = Arc::clone(&query_count);

        let server_task = tokio::spawn(async move {
            let mut buf = [0_u8; 1500];
            loop {
                let Ok((len, peer)) = server.recv_from(&mut buf).await else {
                    break;
                };
                server_queries.fetch_add(1, Ordering::Relaxed);
                tokio::time::sleep(Duration::from_millis(25)).await;
                if len < 16 {
                    continue;
                }
                let tx_id = u16::from_be_bytes([buf[0], buf[1]]);
                let qtype = u16::from_be_bytes([buf[len - 4], buf[len - 3]]);
                let question = &buf[12..len];
                let resp = if qtype == TYPE_A {
                    let v4 = [198_u8, 51, 100, 42];
                    build_response(tx_id, RCODE_NOERROR, question, &[(TYPE_A, 30, &v4)], None)
                } else {
                    let v6 = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 42).octets();
                    build_response(
                        tx_id,
                        RCODE_NOERROR,
                        question,
                        &[(TYPE_AAAA, 60, &v6)],
                        None,
                    )
                };
                let _ = server.send_to(&resp, peer).await;
            }
        });

        let resolver = Arc::new(DnsResolver::with_config(ResolvConfig::with_nameservers(
            vec![server_addr],
        )));

        let mut handles = Vec::new();
        for _ in 0..16 {
            let resolver = Arc::clone(&resolver);
            handles.push(tokio::spawn(async move {
                resolver.resolve("s3.us-east-1.amazonaws.com").await
            }));
        }
        for handle in handles {
            let addr = handle.await??;
            ensure(
                addr.ips().len() == 2,
                "expected both IPv4 and IPv6 addresses",
            )?;
            ensure(
                addr.ttl() == Duration::from_secs(30),
                "TTL should be min(30, 60)",
            )?;
        }

        let count_after_burst = query_count.load(Ordering::Relaxed);
        ensure(
            count_after_burst == 2,
            "single-flight did not coalesce concurrent lookups into 1 A + 1 AAAA query",
        )?;

        let cached = resolver.resolve("S3.US-EAST-1.AMAZONAWS.COM.").await?;
        ensure(cached.ips().len() == 2, "cached lookup missing IPs")?;
        ensure(
            query_count.load(Ordering::Relaxed) == 2,
            "positive cache hit still sent UDP queries",
        )?;

        server_task.abort();
        Ok(())
    }

    #[tokio::test]
    async fn caches_negative_nxdomain_and_does_not_cache_servfail() -> TestResult {
        let server = UdpSocket::bind("127.0.0.1:0").await?;
        let server_addr = server.local_addr()?;
        let query_count = Arc::new(AtomicUsize::new(0));
        let server_queries = Arc::clone(&query_count);

        let server_task = tokio::spawn(async move {
            let mut buf = [0_u8; 1500];
            loop {
                let Ok((len, peer)) = server.recv_from(&mut buf).await else {
                    break;
                };
                server_queries.fetch_add(1, Ordering::Relaxed);
                if len < 16 {
                    continue;
                }
                let tx_id = u16::from_be_bytes([buf[0], buf[1]]);
                let question = &buf[12..len];
                let is_nx = buf.get(12).copied() == Some(2);
                let resp = if is_nx {
                    build_response(tx_id, RCODE_NXDOMAIN, question, &[], Some((20, 15)))
                } else {
                    build_response(tx_id, RCODE_SERVFAIL, question, &[], None)
                };
                let _ = server.send_to(&resp, peer).await;
            }
        });

        let mut cfg = ResolvConfig::with_nameservers(vec![server_addr]);
        cfg.attempts = 1;
        let resolver = DnsResolver::with_config(cfg);

        let first = resolver.resolve("nx.test").await;
        ensure(
            matches!(first, Err(DnsError::NxDomain { ttl, .. }) if ttl == Duration::from_secs(15)),
            "expected NXDOMAIN with 15s SOA TTL",
        )?;
        let count_after_nx = query_count.load(Ordering::Relaxed);
        let second = resolver.resolve("nx.test").await;
        ensure(
            matches!(second, Err(DnsError::NxDomain { .. })),
            "second NXDOMAIN should return cached error",
        )?;
        ensure(
            query_count.load(Ordering::Relaxed) == count_after_nx,
            "negative cache hit still sent UDP queries",
        )?;

        let fail1 = resolver.resolve("fail.test").await;
        ensure(
            matches!(fail1, Err(DnsError::ServerFailure { rcode: 2 })),
            "expected SERVFAIL",
        )?;
        let count_after_fail1 = query_count.load(Ordering::Relaxed);
        let fail2 = resolver.resolve("fail.test").await;
        ensure(
            matches!(fail2, Err(DnsError::ServerFailure { rcode: 2 })),
            "expected second SERVFAIL",
        )?;
        ensure(
            query_count.load(Ordering::Relaxed) > count_after_fail1,
            "transient SERVFAIL was erroneously cached",
        )?;

        server_task.abort();
        Ok(())
    }

    #[tokio::test]
    async fn ip_literals_resolve_without_network() -> TestResult {
        let resolver = DnsResolver::with_config(ResolvConfig::with_nameservers(Vec::new()));
        let v4 = resolver.resolve("127.0.0.1").await?;
        ensure(
            v4.ips() == [IpAddr::V4(Ipv4Addr::LOCALHOST)],
            "IPv4 literal mismatch",
        )?;
        let v6 = resolver.resolve("[::1]").await?;
        ensure(
            v6.ips() == [IpAddr::V6(Ipv6Addr::LOCALHOST)],
            "bracketed IPv6 literal mismatch",
        )
    }

    #[tokio::test(start_paused = true)]
    async fn cache_expires_positive_and_negative_entries_after_ttl() -> TestResult {
        let cache = DnsCache::with_limits(
            64,
            Duration::from_secs(1),
            Duration::from_secs(60),
            Duration::from_secs(10),
            Duration::from_secs(30),
        );
        let now = Instant::now();
        let _ = cache.insert_positive(
            "pos.test",
            Arc::from([IpAddr::V4(Ipv4Addr::new(1, 2, 3, 4))]),
            Duration::from_secs(5),
            now,
        );
        let _ = cache.insert_negative("neg.test", true, Some(Duration::from_secs(3)), now);

        ensure(
            cache.get("pos.test", now).is_some(),
            "positive hit expected",
        )?;
        ensure(
            cache.get("neg.test", now).is_some(),
            "negative hit expected",
        )?;

        tokio::time::advance(Duration::from_secs(4)).await;
        let t4 = Instant::now();
        ensure(
            cache.get("pos.test", t4).is_some(),
            "positive should still be live",
        )?;
        ensure(
            cache.get("neg.test", t4).is_none(),
            "negative should be expired",
        )?;

        tokio::time::advance(Duration::from_secs(2)).await;
        let t6 = Instant::now();
        ensure(
            cache.get("pos.test", t6).is_none(),
            "positive should be expired",
        )
    }
}
