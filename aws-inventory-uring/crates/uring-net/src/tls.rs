
use std::error::Error;
use std::fmt;
use std::io::{self, Read as _, Write as _};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls::client::Resumption;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, InvalidDnsNameError, ServerName};
use rustls::{
    ClientConfig, ClientConnection, HandshakeKind, NamedGroup, ProtocolVersion, RootCertStore,
};

pub const TLS_SESSION_CACHE_ENTRIES: usize = 16_384;

pub const DEFAULT_TLS_BUFFER_LIMIT: usize = 32 * 1024;

const MAX_TLS_IO_ITERATIONS: usize = 4096;

pub const CLASSICAL_TLS_ENV: &str = "INVENTORY_CLASSICAL_TLS";

pub const ALPN_HTTP2: &[u8] = b"h2";

pub const ALPN_HTTP1_1: &[u8] = b"http/1.1";

pub const DEFAULT_ALPN_PROTOCOLS: &[&[u8]] = &[ALPN_HTTP2, ALPN_HTTP1_1];

const PLAINTEXT_READ_CHUNK_BYTES: usize = 4096;

#[derive(Debug)]
pub enum TlsError {
    InvalidConfig(String),
    InvalidServerName {
        host: String,
        source: InvalidDnsNameError,
    },
    Tls(rustls::Error),
    Io(io::Error),
    UnexpectedEof,
}

impl fmt::Display for TlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(message) => write!(f, "invalid TLS configuration: {message}"),
            Self::InvalidServerName { host, source } => {
                write!(f, "invalid TLS server name '{host}': {source}")
            }
            Self::Tls(err) => write!(f, "TLS protocol error: {err}"),
            Self::Io(err) => write!(f, "TLS buffer I/O error: {err}"),
            Self::UnexpectedEof => write!(f, "unexpected EOF during TLS handshake"),
        }
    }
}

impl Error for TlsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidConfig(_) | Self::UnexpectedEof => None,
            Self::InvalidServerName { source, .. } => Some(source),
            Self::Tls(err) => Some(err),
            Self::Io(err) => Some(err),
        }
    }
}

impl From<rustls::Error> for TlsError {
    fn from(err: rustls::Error) -> Self {
        Self::Tls(err)
    }
}

impl From<io::Error> for TlsError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NegotiatedProtocol {
    Http1,
    Http2,
}

impl NegotiatedProtocol {
    #[must_use]
    pub fn from_alpn(alpn: Option<&[u8]>) -> Self {
        match alpn {
            Some(ALPN_HTTP2) => Self::Http2,
            Some(ALPN_HTTP1_1) | None | Some(_) => Self::Http1,
        }
    }

    #[must_use]
    pub const fn as_alpn(self) -> &'static [u8] {
        match self {
            Self::Http1 => ALPN_HTTP1_1,
            Self::Http2 => ALPN_HTTP2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TlsConfigOptions {
    pub native_roots: bool,
    pub extra_ca_pem: Option<Vec<u8>>,
    pub alpn_protocols: Vec<Vec<u8>>,
    pub session_cache_entries: usize,
    pub classical_tls: bool,
    pub buffer_limit: Option<usize>,
}

impl Default for TlsConfigOptions {
    fn default() -> Self {
        Self::from_env()
    }
}

impl TlsConfigOptions {
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            native_roots: true,
            extra_ca_pem: None,
            alpn_protocols: DEFAULT_ALPN_PROTOCOLS
                .iter()
                .map(|proto| (*proto).to_vec())
                .collect(),
            session_cache_entries: TLS_SESSION_CACHE_ENTRIES,
            classical_tls: classical_tls_from_env(),
            buffer_limit: Some(DEFAULT_TLS_BUFFER_LIMIT),
        }
    }

    #[must_use]
    pub const fn with_native_roots(mut self, enabled: bool) -> Self {
        self.native_roots = enabled;
        self
    }

    #[must_use]
    pub fn with_extra_ca_pem(mut self, pem: Vec<u8>) -> Self {
        self.extra_ca_pem = Some(pem);
        self
    }

    #[must_use]
    pub fn with_alpn_protocols(mut self, protocols: Vec<Vec<u8>>) -> Self {
        self.alpn_protocols = protocols;
        self
    }

    #[must_use]
    pub const fn with_session_cache_entries(mut self, entries: usize) -> Self {
        self.session_cache_entries = entries;
        self
    }

    #[must_use]
    pub const fn with_classical_tls(mut self, enabled: bool) -> Self {
        self.classical_tls = enabled;
        self
    }

    #[must_use]
    pub const fn with_buffer_limit(mut self, limit: Option<usize>) -> Self {
        self.buffer_limit = limit;
        self
    }
}

#[must_use]
pub fn classical_tls_from_env() -> bool {
    parse_classical_tls_env(std::env::var(CLASSICAL_TLS_ENV).ok().as_deref())
}

fn parse_classical_tls_env(value: Option<&str>) -> bool {
    matches!(value.map(str::trim), Some("1"))
}

fn build_crypto_provider(classical_tls: bool) -> CryptoProvider {
    #[cfg(feature = "aws-lc-rs")]
    {
        let mut provider = rustls::crypto::aws_lc_rs::default_provider();
        if classical_tls {
            provider.kx_groups = vec![
                rustls::crypto::aws_lc_rs::kx_group::X25519,
                rustls::crypto::aws_lc_rs::kx_group::SECP256R1,
                rustls::crypto::aws_lc_rs::kx_group::SECP384R1,
            ];
        }
        provider
    }
    #[cfg(not(feature = "aws-lc-rs"))]
    {
        #[allow(deprecated)]
        let mut provider = rustls::crypto::ring::default_provider();
        if classical_tls {
            provider.kx_groups = vec![
                rustls::crypto::ring::kx_group::X25519,
                rustls::crypto::ring::kx_group::SECP256R1,
                rustls::crypto::ring::kx_group::SECP384R1,
            ];
        }
        provider
    }
}

fn build_root_store(options: &TlsConfigOptions) -> Result<RootCertStore, TlsError> {
    let mut roots = RootCertStore::empty();
    if options.native_roots {
        let native = rustls_native_certs::load_native_certs();
        if let Some(error) = native.errors.first() {
            return Err(TlsError::InvalidConfig(error.to_string()));
        }
        for certificate in native.certs {
            roots
                .add(certificate)
                .map_err(|error| TlsError::InvalidConfig(error.to_string()))?;
        }
    }
    if let Some(pem) = options.extra_ca_pem.as_deref() {
        let mut certificate_count = 0_usize;
        for certificate in CertificateDer::pem_slice_iter(pem) {
            let certificate =
                certificate.map_err(|error| TlsError::InvalidConfig(error.to_string()))?;
            roots
                .add(certificate)
                .map_err(|error| TlsError::InvalidConfig(error.to_string()))?;
            certificate_count = certificate_count.saturating_add(1);
        }
        if certificate_count == 0 {
            return Err(TlsError::InvalidConfig(
                "CA bundle contains no certificates".to_owned(),
            ));
        }
    }
    Ok(roots)
}

#[derive(Clone)]
pub struct TlsConfig {
    inner: Arc<ClientConfig>,
    classical_tls: bool,
    session_cache_entries: usize,
    buffer_limit: Option<usize>,
}

impl fmt::Debug for TlsConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TlsConfig")
            .field("classical_tls", &self.classical_tls)
            .field("alpn_protocols", &self.inner.alpn_protocols)
            .field("session_cache_entries", &self.session_cache_entries)
            .field("buffer_limit", &self.buffer_limit)
            .finish_non_exhaustive()
    }
}

impl TlsConfig {
    pub fn new(options: &TlsConfigOptions) -> Result<Self, TlsError> {
        let roots = build_root_store(options)?;
        let provider = build_crypto_provider(options.classical_tls);

        let mut config = ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .map_err(TlsError::Tls)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        config.alpn_protocols = options.alpn_protocols.clone();
        config.resumption = if options.session_cache_entries == 0 {
            Resumption::disabled()
        } else {
            Resumption::in_memory_sessions(options.session_cache_entries)
        };

        Ok(Self {
            inner: Arc::new(config),
            classical_tls: options.classical_tls,
            session_cache_entries: options.session_cache_entries,
            buffer_limit: options.buffer_limit,
        })
    }

    pub fn default_from_env() -> Result<Self, TlsError> {
        Self::new(&TlsConfigOptions::from_env())
    }

    pub fn connect(&self, server_name: &str) -> Result<TlsStream, TlsError> {
        let parsed = ServerName::try_from(server_name.to_owned()).map_err(|source| {
            TlsError::InvalidServerName {
                host: server_name.to_owned(),
                source,
            }
        })?;
        self.connect_with_server_name(parsed)
    }

    pub fn connect_with_server_name(
        &self,
        server_name: ServerName<'static>,
    ) -> Result<TlsStream, TlsError> {
        let mut conn = ClientConnection::new(Arc::clone(&self.inner), server_name)?;
        conn.set_buffer_limit(self.buffer_limit);
        Ok(TlsStream::new(conn))
    }

    #[must_use]
    pub const fn client_config(&self) -> &Arc<ClientConfig> {
        &self.inner
    }

    #[must_use]
    pub const fn is_classical_tls(&self) -> bool {
        self.classical_tls
    }

    #[must_use]
    pub fn alpn_protocols(&self) -> &[Vec<u8>] {
        &self.inner.alpn_protocols
    }

    #[must_use]
    pub const fn session_cache_entries(&self) -> usize {
        self.session_cache_entries
    }

    #[must_use]
    pub const fn buffer_limit(&self) -> Option<usize> {
        self.buffer_limit
    }

    #[must_use]
    pub fn kx_group_names(&self) -> Vec<NamedGroup> {
        self.inner
            .crypto_provider()
            .kx_groups
            .iter()
            .map(|group| group.name())
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TlsHandshakeStats {
    pub duration: Duration,
    pub negotiated_protocol: NegotiatedProtocol,
    pub protocol_version: Option<ProtocolVersion>,
    pub kx_group: Option<NamedGroup>,
    pub session_resumed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TlsReadStatus {
    pub bytes_consumed: usize,
    pub plaintext_bytes_available: usize,
    pub peer_has_closed: bool,
    pub handshake_just_completed: bool,
}

pub struct TlsStream {
    conn: ClientConnection,
    handshake_started_at: Instant,
    handshake_stats: Option<TlsHandshakeStats>,
    plaintext_bytes_available: usize,
    peer_closed: bool,
}

impl fmt::Debug for TlsStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TlsStream")
            .field("is_handshaking", &self.conn.is_handshaking())
            .field("wants_read", &self.conn.wants_read())
            .field("wants_write", &self.conn.wants_write())
            .field("handshake_stats", &self.handshake_stats)
            .field("plaintext_bytes_available", &self.plaintext_bytes_available)
            .field("peer_closed", &self.peer_closed)
            .finish_non_exhaustive()
    }
}

impl TlsStream {
    #[must_use]
    pub fn new(conn: ClientConnection) -> Self {
        Self::new_at(conn, Instant::now())
    }

    #[must_use]
    pub fn new_at(conn: ClientConnection, handshake_started_at: Instant) -> Self {
        let mut stream = Self {
            conn,
            handshake_started_at,
            handshake_stats: None,
            plaintext_bytes_available: 0,
            peer_closed: false,
        };
        stream.maybe_record_handshake_complete();
        stream
    }

    pub fn reset_handshake_timer(&mut self) {
        if self.handshake_stats.is_none() {
            self.handshake_started_at = Instant::now();
        }
    }

    #[must_use]
    pub fn is_handshaking(&self) -> bool {
        self.conn.is_handshaking()
    }

    #[must_use]
    pub fn wants_read(&self) -> bool {
        self.conn.wants_read()
    }

    #[must_use]
    pub fn wants_write(&self) -> bool {
        self.conn.wants_write()
    }

    #[must_use]
    pub const fn plaintext_bytes_available(&self) -> usize {
        self.plaintext_bytes_available
    }

    #[must_use]
    pub const fn peer_has_closed(&self) -> bool {
        self.peer_closed
    }

    #[must_use]
    pub const fn handshake_stats(&self) -> Option<TlsHandshakeStats> {
        self.handshake_stats
    }

    #[must_use]
    pub fn handshake_elapsed(&self) -> Duration {
        match self.handshake_stats {
            Some(stats) => stats.duration,
            None => self.handshake_started_at.elapsed(),
        }
    }

    #[must_use]
    pub fn negotiated_protocol(&self) -> Option<NegotiatedProtocol> {
        if let Some(stats) = self.handshake_stats {
            return Some(stats.negotiated_protocol);
        }
        if !self.conn.is_handshaking() {
            return Some(NegotiatedProtocol::from_alpn(self.conn.alpn_protocol()));
        }
        None
    }

    #[must_use]
    pub fn negotiated_alpn(&self) -> Option<&[u8]> {
        self.conn.alpn_protocol()
    }

    #[must_use]
    pub fn negotiated_kx_group(&self) -> Option<NamedGroup> {
        self.conn
            .negotiated_key_exchange_group()
            .map(|group| group.name())
    }

    pub fn feed_ciphertext(&mut self, mut ciphertext: &[u8]) -> Result<TlsReadStatus, TlsError> {
        let was_handshaking = self.conn.is_handshaking();
        let mut bytes_consumed = 0_usize;

        for _ in 0..MAX_TLS_IO_ITERATIONS {
            if ciphertext.is_empty() {
                break;
            }
            let read = self.conn.read_tls(&mut ciphertext).map_err(TlsError::Io)?;
            if read == 0 {
                break;
            }
            bytes_consumed = bytes_consumed.saturating_add(read);
            let io_state = self.conn.process_new_packets().map_err(TlsError::Tls)?;
            self.plaintext_bytes_available = io_state.plaintext_bytes_to_read();
            if io_state.peer_has_closed() {
                self.peer_closed = true;
            }
            self.maybe_record_handshake_complete();
        }

        let handshake_just_completed = was_handshaking && !self.conn.is_handshaking();
        if handshake_just_completed {
            self.maybe_record_handshake_complete();
        }

        Ok(TlsReadStatus {
            bytes_consumed,
            plaintext_bytes_available: self.plaintext_bytes_available,
            peer_has_closed: self.peer_closed,
            handshake_just_completed,
        })
    }

    pub fn feed_eof(&mut self) -> Result<(), TlsError> {
        if self.conn.is_handshaking() {
            return Err(TlsError::UnexpectedEof);
        }
        self.peer_closed = true;
        Ok(())
    }

    pub fn drain_ciphertext_into(&mut self, dst: &mut Vec<u8>) -> Result<usize, TlsError> {
        let mut total = 0_usize;
        for _ in 0..MAX_TLS_IO_ITERATIONS {
            if !self.conn.wants_write() {
                break;
            }
            let written = self.conn.write_tls(dst).map_err(TlsError::Io)?;
            if written == 0 {
                break;
            }
            total = total.saturating_add(written);
        }
        Ok(total)
    }

    pub fn drain_ciphertext(&mut self) -> Result<Vec<u8>, TlsError> {
        let mut out = Vec::new();
        let _ = self.drain_ciphertext_into(&mut out)?;
        Ok(out)
    }

    pub fn drain_ciphertext_to_slice(&mut self, dst: &mut [u8]) -> Result<usize, TlsError> {
        let mut written = 0_usize;
        for _ in 0..MAX_TLS_IO_ITERATIONS {
            if !self.conn.wants_write() || written >= dst.len() {
                break;
            }
            let Some(mut tail) = dst.get_mut(written..) else {
                break;
            };
            if tail.is_empty() {
                break;
            }
            match self.conn.write_tls(&mut tail) {
                Ok(0) => break,
                Ok(n) => written = written.saturating_add(n),
                Err(err) if err.kind() == io::ErrorKind::WriteZero => break,
                Err(err) => return Err(TlsError::Io(err)),
            }
        }
        Ok(written)
    }

    pub fn write_plaintext(&mut self, plaintext: &[u8]) -> Result<usize, TlsError> {
        if plaintext.is_empty() {
            return Ok(0);
        }
        self.conn.writer().write(plaintext).map_err(TlsError::Io)
    }

    pub fn write_all_plaintext(&mut self, plaintext: &[u8]) -> Result<(), TlsError> {
        if plaintext.is_empty() {
            return Ok(());
        }
        self.conn
            .writer()
            .write_all(plaintext)
            .map_err(TlsError::Io)
    }

    pub fn read_plaintext(&mut self, dst: &mut [u8]) -> Result<usize, TlsError> {
        if dst.is_empty() {
            return Ok(0);
        }
        match self.conn.reader().read(dst) {
            Ok(n) => {
                self.plaintext_bytes_available = self.plaintext_bytes_available.saturating_sub(n);
                Ok(n)
            }
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => Ok(0),
            Err(err) => Err(TlsError::Io(err)),
        }
    }

    pub fn read_plaintext_into(&mut self, dst: &mut Vec<u8>) -> Result<usize, TlsError> {
        let mut total = 0_usize;
        let mut scratch = [0_u8; PLAINTEXT_READ_CHUNK_BYTES];
        for _ in 0..MAX_TLS_IO_ITERATIONS {
            match self.conn.reader().read(&mut scratch) {
                Ok(0) => break,
                Ok(n) => {
                    if let Some(chunk) = scratch.get(..n) {
                        dst.extend_from_slice(chunk);
                    }
                    total = total.saturating_add(n);
                    self.plaintext_bytes_available =
                        self.plaintext_bytes_available.saturating_sub(n);
                }
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
                Err(err) => return Err(TlsError::Io(err)),
            }
        }
        Ok(total)
    }

    pub fn send_close_notify(&mut self) {
        self.conn.send_close_notify();
    }

    #[must_use]
    pub const fn connection(&self) -> &ClientConnection {
        &self.conn
    }

    #[must_use]
    pub fn connection_mut(&mut self) -> &mut ClientConnection {
        &mut self.conn
    }

    fn maybe_record_handshake_complete(&mut self) {
        if self.handshake_stats.is_none() && !self.conn.is_handshaking() {
            let duration = self.handshake_started_at.elapsed();
            let negotiated_protocol = NegotiatedProtocol::from_alpn(self.conn.alpn_protocol());
            let protocol_version = self.conn.protocol_version();
            let kx_group = self
                .conn
                .negotiated_key_exchange_group()
                .map(|group| group.name());
            let session_resumed =
                matches!(self.conn.handshake_kind(), Some(HandshakeKind::Resumed));
            self.handshake_stats = Some(TlsHandshakeStats {
                duration,
                negotiated_protocol,
                protocol_version,
                kx_group,
                session_resumed,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
        if needle.is_empty() {
            return true;
        }
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    #[test]
    fn default_config_sets_alpn_resumption_and_default_kx_groups() {
        let options = TlsConfigOptions::from_env()
            .with_native_roots(false)
            .with_classical_tls(false);
        let config = TlsConfig::new(&options).expect("default config should build");

        assert!(!config.is_classical_tls());
        assert_eq!(config.session_cache_entries(), TLS_SESSION_CACHE_ENTRIES);
        assert_eq!(
            config.alpn_protocols(),
            &[ALPN_HTTP2.to_vec(), ALPN_HTTP1_1.to_vec()]
        );

        let expected_kx: Vec<NamedGroup> = build_crypto_provider(false)
            .kx_groups
            .iter()
            .map(|group| group.name())
            .collect();
        assert_eq!(config.kx_group_names(), expected_kx);
    }

    #[test]
    fn classical_config_restricts_kx_groups_to_classical_curves() {
        let options = TlsConfigOptions::from_env()
            .with_native_roots(false)
            .with_classical_tls(true);
        let config = TlsConfig::new(&options).expect("classical config should build");

        assert!(config.is_classical_tls());
        assert_eq!(
            config.kx_group_names(),
            vec![
                NamedGroup::X25519,
                NamedGroup::secp256r1,
                NamedGroup::secp384r1,
            ]
        );
        assert_eq!(
            config.alpn_protocols(),
            &[ALPN_HTTP2.to_vec(), ALPN_HTTP1_1.to_vec()]
        );
    }

    #[test]
    fn classical_tls_env_parser_is_opt_in_only() {
        assert!(!parse_classical_tls_env(None));
        assert!(!parse_classical_tls_env(Some("")));
        assert!(!parse_classical_tls_env(Some("0")));
        assert!(!parse_classical_tls_env(Some("false")));
        assert!(!parse_classical_tls_env(Some("true")));
        assert!(parse_classical_tls_env(Some("1")));
        assert!(parse_classical_tls_env(Some(" 1 ")));
    }

    #[test]
    fn client_hello_advertises_alpn_and_classical_drops_pq_overhead() {
        let default_cfg = TlsConfig::new(
            &TlsConfigOptions::from_env()
                .with_native_roots(false)
                .with_classical_tls(false),
        )
        .expect("default config should build");
        let classical_cfg = TlsConfig::new(
            &TlsConfigOptions::from_env()
                .with_native_roots(false)
                .with_classical_tls(true),
        )
        .expect("classical config should build");

        let mut default_stream = default_cfg
            .connect("ec2.us-east-1.amazonaws.com")
            .expect("default stream should construct");
        let mut classical_stream = classical_cfg
            .connect("ec2.us-east-1.amazonaws.com")
            .expect("classical stream should construct");

        assert!(default_stream.is_handshaking());
        assert!(default_stream.wants_write());
        assert!(default_stream.handshake_stats().is_none());
        assert!(default_stream.negotiated_protocol().is_none());

        let default_hello = default_stream
            .drain_ciphertext()
            .expect("draining default ClientHello should succeed");
        let classical_hello = classical_stream
            .drain_ciphertext()
            .expect("draining classical ClientHello should succeed");

        assert!(!default_stream.wants_write());
        assert!(!classical_stream.wants_write());
        assert!(default_stream.wants_read());
        assert!(classical_stream.wants_read());

        assert!(contains_subslice(&default_hello, ALPN_HTTP2));
        assert!(contains_subslice(&default_hello, ALPN_HTTP1_1));
        assert!(contains_subslice(&classical_hello, ALPN_HTTP2));
        assert!(contains_subslice(&classical_hello, ALPN_HTTP1_1));

        if default_cfg.kx_group_names().len() > classical_cfg.kx_group_names().len() {
            assert!(
                classical_hello.len() < default_hello.len(),
                "expected classical ClientHello ({}) to be smaller than default ({})",
                classical_hello.len(),
                default_hello.len()
            );
        }
    }

    #[test]
    fn drain_ciphertext_to_slice_matches_full_drain() {
        let cfg = TlsConfig::new(
            &TlsConfigOptions::from_env()
                .with_native_roots(false)
                .with_classical_tls(true),
        )
        .expect("config should build");

        let mut stream_vec = cfg
            .connect("sts.amazonaws.com")
            .expect("stream should construct");
        let expected = stream_vec
            .drain_ciphertext()
            .expect("vec drain should succeed");

        let mut stream_slice = cfg
            .connect("sts.amazonaws.com")
            .expect("stream should construct");
        let mut assembled = Vec::new();
        let mut chunk = [0_u8; 64];
        while stream_slice.wants_write() {
            let n = stream_slice
                .drain_ciphertext_to_slice(&mut chunk)
                .expect("slice drain should succeed");
            assert!(n > 0);
            if let Some(slice) = chunk.get(..n) {
                assembled.extend_from_slice(slice);
            }
        }
        assert_eq!(assembled.len(), expected.len());
    }

    #[test]
    fn negotiated_protocol_maps_alpn_values() {
        assert_eq!(
            NegotiatedProtocol::from_alpn(Some(ALPN_HTTP2)),
            NegotiatedProtocol::Http2
        );
        assert_eq!(
            NegotiatedProtocol::from_alpn(Some(ALPN_HTTP1_1)),
            NegotiatedProtocol::Http1
        );
        assert_eq!(
            NegotiatedProtocol::from_alpn(None),
            NegotiatedProtocol::Http1
        );
        assert_eq!(NegotiatedProtocol::Http2.as_alpn(), ALPN_HTTP2);
        assert_eq!(NegotiatedProtocol::Http1.as_alpn(), ALPN_HTTP1_1);
    }

    #[test]
    fn empty_extra_ca_pem_is_rejected() {
        let options = TlsConfigOptions::from_env()
            .with_native_roots(false)
            .with_extra_ca_pem(b"not a valid pem bundle".to_vec());
        let err = TlsConfig::new(&options).expect_err("empty PEM bundle should fail");
        assert!(matches!(err, TlsError::InvalidConfig(_)));
    }

    #[test]
    fn invalid_server_name_and_handshake_eof_return_errors() {
        let cfg = TlsConfig::new(
            &TlsConfigOptions::from_env()
                .with_native_roots(false)
                .with_classical_tls(true),
        )
        .expect("config should build");

        let err = cfg
            .connect("")
            .expect_err("empty server name should be rejected");
        assert!(matches!(err, TlsError::InvalidServerName { .. }));

        let mut stream = cfg
            .connect("s3.amazonaws.com")
            .expect("stream should construct");
        let eof_err = stream
            .feed_eof()
            .expect_err("EOF before handshake completion should fail");
        assert!(matches!(eof_err, TlsError::UnexpectedEof));
    }

    #[test]
    fn default_tls_buffer_limit_is_32_kib() {
        assert_eq!(DEFAULT_TLS_BUFFER_LIMIT, 32 * 1024);
        assert_eq!(TlsConfigOptions::default().buffer_limit, Some(32 * 1024));

        let default_cfg = TlsConfig::new(
            &TlsConfigOptions::default()
                .with_native_roots(false)
                .with_classical_tls(true),
        )
        .expect("default config should build");
        assert_eq!(default_cfg.buffer_limit(), Some(DEFAULT_TLS_BUFFER_LIMIT));

        let custom_cfg = TlsConfig::new(
            &TlsConfigOptions::default()
                .with_native_roots(false)
                .with_buffer_limit(Some(16 * 1024)),
        )
        .expect("custom buffer limit config should build");
        assert_eq!(custom_cfg.buffer_limit(), Some(16 * 1024));
    }
}
