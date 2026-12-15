
use crate::http1::{
    self, Http1Decoder, Http1Error, Http1Request, ResponseMeta,
};
use crate::http2::{H2Connection, H2Error, H2Stream};
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uring_net::pacer::DialGate;
use uring_net::tls::TlsConfig;

pub const PARALLEL_DIALS: usize = 4;

pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OriginKey {
    pub scheme: String,
    pub host: String,
    pub port: u16,
}

impl OriginKey {
    pub fn https(host: impl Into<String>, port: u16) -> Self {
        Self {
            scheme: "https".to_owned(),
            host: host.into(),
            port,
        }
    }

    pub fn http(host: impl Into<String>, port: u16) -> Self {
        Self {
            scheme: "http".to_owned(),
            host: host.into(),
            port,
        }
    }

    pub fn authority(&self) -> String {
        let is_default = (self.scheme == "https" && self.port == 443)
            || (self.scheme == "http" && self.port == 80);
        if is_default {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireProtocol {
    Http11,
    Http2,
}

#[derive(Debug, Clone)]
pub struct WireRequest {
    pub origin: OriginKey,
    pub method: String,
    pub path_and_query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub accept_gzip: bool,
}

impl WireRequest {
    pub fn new(
        origin: OriginKey,
        method: impl Into<String>,
        path_and_query: impl Into<String>,
    ) -> Self {
        Self {
            origin,
            method: method.into(),
            path_and_query: path_and_query.into(),
            headers: Vec::new(),
            body: Vec::new(),
            accept_gzip: true,
        }
    }

    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    pub fn with_accept_gzip(mut self, accept_gzip: bool) -> Self {
        self.accept_gzip = accept_gzip;
        self
    }
}

#[derive(Debug, Clone)]
pub struct WireResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub protocol: WireProtocol,
    pub error_type: Option<String>,
    pub request_id: Option<String>,
    pub retry_after: Option<u64>,
}

impl WireResponse {
    pub fn from_http1(status: u16, meta: &ResponseMeta, body: Vec<u8>) -> Self {
        let mut headers = Vec::new();
        if let Some(ct) = meta.content_type() {
            headers.push(("content-type".to_owned(), ct.to_owned()));
        }
        if let Some(ce) = meta.content_encoding() {
            headers.push(("content-encoding".to_owned(), ce.to_owned()));
        }
        if let Some(etag) = meta.etag() {
            headers.push(("etag".to_owned(), etag.to_owned()));
        }
        if let Some(rid) = meta.request_id() {
            headers.push(("x-amzn-requestid".to_owned(), rid.to_owned()));
        }
        if let Some(err) = meta.error_type() {
            headers.push(("x-amzn-errortype".to_owned(), err.to_owned()));
        }
        Self {
            status,
            headers,
            body,
            protocol: WireProtocol::Http11,
            error_type: meta.error_type().map(ToOwned::to_owned),
            request_id: meta.request_id().map(ToOwned::to_owned),
            retry_after: meta.retry_after(),
        }
    }

    pub fn from_h2_stream(stream: &H2Stream) -> Result<Self, PoolError> {
        let mut body = Vec::new();
        stream.decode_body_into(&mut body)?;

        let error_type = stream.header("x-amzn-errortype").and_then(|v| {
            let code = v.split(':').next().unwrap_or(v).trim();
            (!code.is_empty()).then(|| code.to_owned())
        });
        let request_id = stream
            .header("x-amz-request-id")
            .or_else(|| stream.header("x-amzn-requestid"))
            .map(ToOwned::to_owned);
        let retry_after = stream
            .header("retry-after")
            .and_then(|v| v.trim().parse::<u64>().ok());

        Ok(Self {
            status: stream.status.unwrap_or(0),
            headers: stream.response_headers.clone(),
            body,
            protocol: WireProtocol::Http2,
            error_type,
            request_id,
            retry_after,
        })
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug)]
pub enum PoolError {
    Http1(Http1Error),
    Http2(H2Error),
    OriginCapacityReached { origin: OriginKey, limit: usize },
    ConnectionClosed,
    ProtocolMismatch,
    Io(io::Error),
}

impl fmt::Display for PoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http1(e) => write!(f, "pool http1 error: {e}"),
            Self::Http2(e) => write!(f, "pool http2 error: {e}"),
            Self::OriginCapacityReached { origin, limit } => {
                write!(
                    f,
                    "origin {}:{} reached connection cap ({limit})",
                    origin.host, origin.port
                )
            }
            Self::ConnectionClosed => write!(f, "pooled connection is closed"),
            Self::ProtocolMismatch => write!(f, "connection protocol mismatch"),
            Self::Io(e) => write!(f, "pool i/o error: {e}"),
        }
    }
}

impl std::error::Error for PoolError {}

impl From<Http1Error> for PoolError {
    fn from(err: Http1Error) -> Self {
        Self::Http1(err)
    }
}

impl From<H2Error> for PoolError {
    fn from(err: H2Error) -> Self {
        Self::Http2(err)
    }
}

impl From<io::Error> for PoolError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

#[derive(Debug)]
pub enum ConnState {
    Http1(Http1Decoder),
    Http2(H2Connection),
}

#[derive(Debug)]
pub struct PooledConn {
    pub id: u64,
    pub origin: OriginKey,
    pub protocol: WireProtocol,
    pub state: ConnState,
    pub created_at: Instant,
    pub last_used: Instant,
    pub in_flight: usize,
    pub reusable: bool,
}

impl PooledConn {
    pub fn new_http1(id: u64, origin: OriginKey) -> Self {
        let now = Instant::now();
        Self {
            id,
            origin,
            protocol: WireProtocol::Http11,
            state: ConnState::Http1(Http1Decoder::new()),
            created_at: now,
            last_used: now,
            in_flight: 0,
            reusable: true,
        }
    }

    pub fn new_http2(id: u64, origin: OriginKey) -> Self {
        let now = Instant::now();
        Self {
            id,
            origin,
            protocol: WireProtocol::Http2,
            state: ConnState::Http2(H2Connection::new()),
            created_at: now,
            last_used: now,
            in_flight: 0,
            reusable: true,
        }
    }

    pub fn is_idle_expired(&self, now: Instant, idle_timeout: Duration) -> bool {
        self.in_flight == 0 && now.saturating_duration_since(self.last_used) >= idle_timeout
    }

    pub fn can_accept_request(&self) -> bool {
        if !self.reusable {
            return false;
        }
        match &self.state {
            ConnState::Http1(_) => self.in_flight == 0,
            ConnState::Http2(h2) => h2.can_open_stream(),
        }
    }

    pub fn prepare_request(
        &mut self,
        req: &WireRequest,
        out_buf: &mut Vec<u8>,
    ) -> Result<Option<u32>, PoolError> {
        if !self.reusable {
            return Err(PoolError::ConnectionClosed);
        }
        let authority = req.origin.authority();
        let header_refs: Vec<(&str, &str)> = req
            .headers
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();

        self.last_used = Instant::now();

        match &mut self.state {
            ConnState::Http1(decoder) => {
                decoder.reset();
                let mut h1_req = Http1Request::new(
                    &req.method,
                    &req.path_and_query,
                    &authority,
                    &header_refs,
                    &req.body,
                );
                h1_req.accept_gzip = req.accept_gzip;
                h1_req.keep_alive = true;
                http1::serialize_request(&h1_req, out_buf)?;
                self.in_flight = 1;
                Ok(None)
            }
            ConnState::Http2(h2) => {
                let stream_id = h2.open_request(
                    &req.method,
                    &authority,
                    &req.path_and_query,
                    &header_refs,
                    &req.body,
                )?;
                out_buf.clear();
                out_buf.extend_from_slice(h2.pending_send());
                h2.consume_sent(out_buf.len());
                self.in_flight = h2.active_stream_count();
                Ok(Some(stream_id))
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DialPermit {
    origin: OriginKey,
}

impl DialPermit {
    pub fn origin(&self) -> &OriginKey {
        &self.origin
    }
}

#[derive(Debug)]
pub enum CheckoutResult {
    ReuseH2 { conn_id: u64 },
    ReuseH1(Box<PooledConn>),
    NeedDial(DialPermit),
    AtCapacity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OriginStats {
    pub protocol: Option<WireProtocol>,
    pub h2_active: bool,
    pub h1_idle: usize,
    pub h1_checked_out: usize,
    pub in_flight_dials: usize,
}

#[derive(Debug, Default)]
struct OriginSlot {
    protocol: Option<WireProtocol>,
    h2_conn: Option<PooledConn>,
    h1_idle: VecDeque<PooledConn>,
    h1_checked_out: usize,
    in_flight_dials: usize,
}

impl OriginSlot {
    fn total_h1_slots(&self) -> usize {
        self.h1_idle
            .len()
            .saturating_add(self.h1_checked_out)
            .saturating_add(self.in_flight_dials)
    }
}

pub struct OriginPool {
    dial_gate: Arc<DialGate>,
    tls_config: Arc<TlsConfig>,
    origins: HashMap<OriginKey, OriginSlot>,
    idle_timeout: Duration,
    h1_max_conns: usize,
    next_conn_id: u64,
}

impl fmt::Debug for OriginPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OriginPool")
            .field("origin_count", &self.origins.len())
            .field("idle_timeout", &self.idle_timeout)
            .field("h1_max_conns", &self.h1_max_conns)
            .finish()
    }
}

impl OriginPool {
    pub fn new(dial_gate: Arc<DialGate>, tls_config: Arc<TlsConfig>) -> Self {
        Self {
            dial_gate,
            tls_config,
            origins: HashMap::new(),
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
            h1_max_conns: PARALLEL_DIALS,
            next_conn_id: 1,
        }
    }

    pub fn with_idle_timeout(mut self, timeout: Duration) -> Self {
        self.idle_timeout = timeout;
        self
    }

    pub fn with_h1_max_conns(mut self, max_conns: usize) -> Self {
        self.h1_max_conns = max_conns.clamp(1, PARALLEL_DIALS);
        self
    }

    pub fn dial_gate(&self) -> &Arc<DialGate> {
        &self.dial_gate
    }

    pub fn tls_config(&self) -> &Arc<TlsConfig> {
        &self.tls_config
    }

    pub fn checkout(&mut self, origin: &OriginKey) -> CheckoutResult {
        let now = Instant::now();
        let idle_timeout = self.idle_timeout;
        let h1_cap = self.h1_max_conns;
        let slot = self.origins.entry(origin.clone()).or_default();

        if let Some(h2) = &slot.h2_conn {
            if h2.can_accept_request() {
                return CheckoutResult::ReuseH2 { conn_id: h2.id };
            }
            if !h2.reusable || matches!(&h2.state, ConnState::Http2(c) if c.is_goaway()) {
                slot.h2_conn = None;
            } else {
                return CheckoutResult::AtCapacity;
            }
        }

        if slot.protocol == Some(WireProtocol::Http2) {
            if slot.in_flight_dials == 0 {
                slot.in_flight_dials = 1;
                return CheckoutResult::NeedDial(DialPermit {
                    origin: origin.clone(),
                });
            }
            return CheckoutResult::AtCapacity;
        }

        while let Some(conn) = slot.h1_idle.pop_back() {
            if conn.reusable && !conn.is_idle_expired(now, idle_timeout) {
                slot.h1_checked_out = slot.h1_checked_out.saturating_add(1);
                return CheckoutResult::ReuseH1(Box::new(conn));
            }
        }

        if slot.protocol.is_none() {
            if slot.in_flight_dials == 0 {
                slot.in_flight_dials = 1;
                return CheckoutResult::NeedDial(DialPermit {
                    origin: origin.clone(),
                });
            }
            return CheckoutResult::AtCapacity;
        }

        if slot.total_h1_slots() < h1_cap {
            slot.in_flight_dials = slot.in_flight_dials.saturating_add(1);
            CheckoutResult::NeedDial(DialPermit {
                origin: origin.clone(),
            })
        } else {
            CheckoutResult::AtCapacity
        }
    }

    pub fn register_conn(
        &mut self,
        permit: DialPermit,
        protocol: WireProtocol,
    ) -> Result<RegisteredConn, PoolError> {
        let origin = permit.origin;
        let conn_id = self.next_conn_id;
        self.next_conn_id = self.next_conn_id.saturating_add(1);

        let slot = self.origins.entry(origin.clone()).or_default();
        slot.in_flight_dials = slot.in_flight_dials.saturating_sub(1);
        slot.protocol = Some(protocol);

        match protocol {
            WireProtocol::Http2 => {
                let conn = PooledConn::new_http2(conn_id, origin);
                slot.h2_conn = Some(conn);
                Ok(RegisteredConn::H2 { conn_id })
            }
            WireProtocol::Http11 => {
                slot.h1_checked_out = slot.h1_checked_out.saturating_add(1);
                let conn = PooledConn::new_http1(conn_id, origin);
                Ok(RegisteredConn::H1(Box::new(conn)))
            }
        }
    }

    pub fn release_dial_permit(&mut self, permit: DialPermit) {
        if let Some(slot) = self.origins.get_mut(&permit.origin) {
            slot.in_flight_dials = slot.in_flight_dials.saturating_sub(1);
        }
    }

    pub fn get_h2_mut(&mut self, origin: &OriginKey) -> Option<&mut PooledConn> {
        self.origins.get_mut(origin)?.h2_conn.as_mut()
    }

    pub fn drop_h2(&mut self, origin: &OriginKey) {
        if let Some(slot) = self.origins.get_mut(origin) {
            slot.h2_conn = None;
        }
    }

    pub fn checkin_h1(&mut self, mut conn: PooledConn) {
        let Some(slot) = self.origins.get_mut(&conn.origin) else {
            return;
        };
        slot.h1_checked_out = slot.h1_checked_out.saturating_sub(1);
        conn.in_flight = 0;

        if !conn.reusable {
            return;
        }
        if let ConnState::Http1(dec) = &mut conn.state {
            dec.reset();
            dec.trim();
        }
        conn.last_used = Instant::now();
        if slot.h1_idle.len() < self.h1_max_conns {
            slot.h1_idle.push_back(conn);
        }
    }

    pub fn evict_idle(&mut self, now: Instant) -> usize {
        let timeout = self.idle_timeout;
        let mut evicted = 0usize;
        for slot in self.origins.values_mut() {
            let before = slot.h1_idle.len();
            slot.h1_idle
                .retain(|c| c.reusable && !c.is_idle_expired(now, timeout));
            evicted = evicted.saturating_add(before.saturating_sub(slot.h1_idle.len()));

            if let Some(h2) = &slot.h2_conn
                && (!h2.reusable || h2.is_idle_expired(now, timeout))
            {
                slot.h2_conn = None;
                evicted = evicted.saturating_add(1);
            }
        }
        evicted
    }

    pub fn evict_origin(&mut self, origin: &OriginKey) {
        self.origins.remove(origin);
    }

    pub fn stats(&self, origin: &OriginKey) -> OriginStats {
        match self.origins.get(origin) {
            Some(slot) => OriginStats {
                protocol: slot.protocol,
                h2_active: slot.h2_conn.is_some(),
                h1_idle: slot.h1_idle.len(),
                h1_checked_out: slot.h1_checked_out,
                in_flight_dials: slot.in_flight_dials,
            },
            None => OriginStats::default(),
        }
    }
}

#[derive(Debug)]
pub enum RegisteredConn {
    H2 { conn_id: u64 },
    H1(Box<PooledConn>),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pool() -> OriginPool {
        let gate = Arc::new(DialGate::new());
        let tls = Arc::new(
            TlsConfig::new(&uring_net::tls::TlsConfigOptions::default()).unwrap(),
        );
        OriginPool::new(gate, tls)
    }

    #[test]
    fn http2_origin_multiplexes_on_single_connection() {
        let mut pool = test_pool();
        let origin = OriginKey::https("ec2.us-east-1.amazonaws.com", 443);

        let permit = match pool.checkout(&origin) {
            CheckoutResult::NeedDial(p) => p,
            other => panic!("expected NeedDial, got {other:?}"),
        };

        assert!(matches!(pool.checkout(&origin), CheckoutResult::AtCapacity));

        let conn_id = match pool.register_conn(permit, WireProtocol::Http2).unwrap() {
            RegisteredConn::H2 { conn_id } => conn_id,
            other => panic!("expected RegisteredConn::H2, got {other:?}"),
        };

        for _ in 0..10 {
            match pool.checkout(&origin) {
                CheckoutResult::ReuseH2 { conn_id: id } => assert_eq!(id, conn_id),
                other => panic!("expected ReuseH2, got {other:?}"),
            }
        }

        let stats = pool.stats(&origin);
        assert_eq!(stats.protocol, Some(WireProtocol::Http2));
        assert!(stats.h2_active);
        assert_eq!(stats.in_flight_dials, 0);
    }

    #[test]
    fn http1_origin_caps_at_parallel_dials_4() {
        let mut pool = test_pool();
        let origin = OriginKey::https("s3.us-east-1.amazonaws.com", 443);

        let p1 = match pool.checkout(&origin) {
            CheckoutResult::NeedDial(p) => p,
            other => panic!("expected NeedDial, got {other:?}"),
        };
        let c1 = match pool.register_conn(p1, WireProtocol::Http11).unwrap() {
            RegisteredConn::H1(c) => c,
            other => panic!("expected H1, got {other:?}"),
        };

        let mut conns = vec![c1];
        for _ in 1..PARALLEL_DIALS {
            let permit = match pool.checkout(&origin) {
                CheckoutResult::NeedDial(p) => p,
                other => panic!("expected NeedDial, got {other:?}"),
            };
            let c = match pool.register_conn(permit, WireProtocol::Http11).unwrap() {
                RegisteredConn::H1(c) => c,
                other => panic!("expected H1, got {other:?}"),
            };
            conns.push(c);
        }

        assert!(matches!(pool.checkout(&origin), CheckoutResult::AtCapacity));
        assert_eq!(pool.stats(&origin).h1_checked_out, PARALLEL_DIALS);

        let returned = conns.pop().unwrap();
        let returned_id = returned.id;
        pool.checkin_h1(*returned);

        match pool.checkout(&origin) {
            CheckoutResult::ReuseH1(c) => assert_eq!(c.id, returned_id),
            other => panic!("expected ReuseH1, got {other:?}"),
        }
    }

    #[test]
    fn pooled_conn_prepares_h1_and_h2_wire_requests() {
        let origin = OriginKey::https("iam.amazonaws.com", 443);
        let req = WireRequest::new(origin.clone(), "POST", "/")
            .with_header("x-amz-security-token", "session-token-xyz")
            .with_body(b"Action=ListRoles".to_vec());

        let mut buf = Vec::new();
        let mut h1 = PooledConn::new_http1(1, origin.clone());
        let s_none = h1.prepare_request(&req, &mut buf).unwrap();
        assert_eq!(s_none, None);
        let text = std::str::from_utf8(&buf).unwrap();
        assert!(text.starts_with("POST / HTTP/1.1\r\n"));
        assert!(text.contains("user-agent: aws-inv/2\r\n"));

        let mut h2 = PooledConn::new_http2(2, origin);
        let s1 = h2.prepare_request(&req, &mut buf).unwrap();
        assert_eq!(s1, Some(1));
        assert!(buf.starts_with(crate::http2::CLIENT_PREFACE));
    }
}
