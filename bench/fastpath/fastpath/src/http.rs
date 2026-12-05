use flate2::{Decompress, FlushDecompress, Status};
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpStream;

pub const MAX_HEAD: usize = 64 << 10;
/// Largest body accepted, both on the wire and after gzip decoding. A gzip body whose
/// inflated size exceeds this is an error, not a truncated result: the output cap is the
/// same 64 MiB as the wire cap, so a compressed body is limited by what it inflates to.
pub const MAX_BODY: usize = 64 << 20;
/// Overall cap on one exchange, as a multiple of the connection timeout. Within it, the
/// timeout applies to each wait for bytes (see `Conn::fill`), so a slow link that keeps
/// delivering a large page is not cut off, while a stalled peer is.
const HARD_CAP_FACTOR: u32 = 5;
const READ_CHUNK: usize = 32 << 10;
/// Size a connection's read buffer starts with, and returns to after a large response.
const BUF_INITIAL: usize = 256 << 10;
/// Buffers above this capacity are shrunk back to their initial size by `Conn::trim`.
const BUF_LARGE: usize = 1 << 20;
/// Headers the runtime adds to every request, unsigned: they are not in SigV4's signed set.
const USER_AGENT: &[u8] =
    concat!("user-agent: fastsweep/", env!("CARGO_PKG_VERSION"), "\r\n").as_bytes();
const ACCEPT_GZIP: &[u8] = b"accept-encoding: gzip\r\n";
/// Longest value kept for a captured response header.
const META_VALUE_MAX: usize = 1024;

pub enum Stream {
    Plain(TcpStream),
    Tls(Box<tokio_rustls::client::TlsStream<TcpStream>>),
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_flush(cx),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Stream::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Stream::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

pub fn tls_config(
    roots: rustls::RootCertStore,
) -> Result<Arc<rustls::ClientConfig>, rustls::Error> {
    let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth();
    cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(cfg))
}

fn invalid(msg: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

fn reserve(buf: &mut Vec<u8>, extra: usize) -> io::Result<()> {
    buf.try_reserve(extra)
        .map_err(|_| io::ErrorKind::OutOfMemory.into())
}

/// Response headers the sweep reads besides the body. Values are copied into buffers that
/// are reused from one response to the next, so an absent header costs no allocation.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ResponseMeta {
    error_type: Vec<u8>,
    request_id: Vec<u8>,
    retry_after: Option<u64>,
    content_encoding: Vec<u8>,
}

impl ResponseMeta {
    fn reset(&mut self) {
        self.error_type.clear();
        self.request_id.clear();
        self.retry_after = None;
        self.content_encoding.clear();
    }

    /// `x-amzn-errortype` up to any `:<uri>` suffix AWS appends to it.
    pub fn error_type(&self) -> Option<&str> {
        let whole = text(&self.error_type)?;
        let code = whole.split(':').next().unwrap_or(whole).trim();
        (!code.is_empty()).then_some(code)
    }

    /// `x-amz-request-id`, or `x-amzn-requestid` when only that one is sent.
    pub fn request_id(&self) -> Option<&str> {
        text(&self.request_id)
    }

    /// `Retry-After` when it is a number of seconds (HTTP-date values give `None`).
    pub fn retry_after(&self) -> Option<u64> {
        self.retry_after
    }

    /// `Content-Encoding` of the body, as sent (`gzip`, or `identity`).
    pub fn content_encoding(&self) -> Option<&str> {
        text(&self.content_encoding)
    }
}

fn text(v: &[u8]) -> Option<&str> {
    if v.is_empty() {
        None
    } else {
        std::str::from_utf8(v).ok()
    }
}

fn capture(dst: &mut Vec<u8>, value: &[u8]) {
    dst.clear();
    dst.extend_from_slice(&value[..value.len().min(META_VALUE_MAX)]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Framing {
    Length(usize),
    Chunked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Head {
    status: u16,
    /// Bytes of head, including the blank line.
    len: usize,
    framing: Framing,
    gzip: bool,
    close: bool,
}

fn lists(list: &[u8], token: &[u8]) -> bool {
    list.split(|&b| b == b',')
        .any(|item| item.trim_ascii().eq_ignore_ascii_case(token))
}

/// The body's content coding: `gzip`, `identity` (none), or an error.
fn content_coding(value: &[u8]) -> io::Result<bool> {
    let v = value.trim_ascii();
    if v.eq_ignore_ascii_case(b"gzip") {
        Ok(true)
    } else if v.eq_ignore_ascii_case(b"identity") {
        Ok(false)
    } else {
        Err(invalid("unsupported content coding"))
    }
}

/// Responses that never carry a body, whatever their headers say: interim 1xx, 204 and 304.
fn bodiless(status: u16) -> bool {
    (100..200).contains(&status) || status == 204 || status == 304
}

fn parse_head(buf: &[u8], meta: &mut ResponseMeta) -> io::Result<Option<Head>> {
    let mut headers = [httparse::EMPTY_HEADER; 32];
    let mut resp = httparse::Response::new(&mut headers);
    let parsed = resp
        .parse(buf)
        .map_err(|_| invalid("malformed HTTP response"))?;
    let httparse::Status::Complete(len) = parsed else {
        return if buf.len() > MAX_HEAD {
            Err(invalid("response head too large"))
        } else {
            Ok(None)
        };
    };
    if len > MAX_HEAD {
        return Err(invalid("response head too large"));
    }
    meta.reset();
    let mut length = None;
    let mut chunked = false;
    let mut gzip = false;
    let (mut close, mut keep_alive) = (false, false);
    for h in resp.headers.iter() {
        let name = h.name;
        if name.eq_ignore_ascii_case("content-length") {
            length = std::str::from_utf8(h.value)
                .ok()
                .and_then(|v| v.trim().parse::<usize>().ok());
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            if !h.value.trim_ascii().eq_ignore_ascii_case(b"chunked") {
                return Err(invalid("unsupported transfer coding"));
            }
            chunked = true;
        } else if name.eq_ignore_ascii_case("content-encoding") {
            gzip = content_coding(h.value)?;
            capture(&mut meta.content_encoding, h.value);
        } else if name.eq_ignore_ascii_case("connection") {
            close |= lists(h.value, b"close");
            keep_alive |= lists(h.value, b"keep-alive");
        } else if name.eq_ignore_ascii_case("x-amzn-errortype") {
            capture(&mut meta.error_type, h.value);
        } else if name.eq_ignore_ascii_case("x-amz-request-id")
            || name.eq_ignore_ascii_case("x-amzn-requestid")
        {
            capture(&mut meta.request_id, h.value);
        } else if name.eq_ignore_ascii_case("retry-after") {
            meta.retry_after = std::str::from_utf8(h.value)
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok());
        }
    }
    let status = resp.code.unwrap_or(0);
    let framing = if bodiless(status) {
        Framing::Length(0)
    } else if chunked {
        Framing::Chunked
    } else {
        let n = length.ok_or_else(|| invalid("missing content-length"))?;
        if n > MAX_BODY {
            return Err(invalid("response body too large"));
        }
        Framing::Length(n)
    };
    Ok(Some(Head {
        status,
        len,
        framing,
        gzip,
        close: close || (resp.version == Some(0) && !keep_alive),
    }))
}

/// Where the response's payload (after transfer decoding, before content decoding) lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Body {
    /// `rbuf[start..end]`: a Content-Length body, as received.
    Wire { start: usize, end: usize },
    /// `dbuf`: the payload of a chunked body.
    Chunked,
    /// `obuf`: the payload after gzip decoding.
    Inflated,
}

fn bad_chunk(msg: &'static str) -> io::Error {
    invalid(msg)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chunk {
    /// Hex digits of a chunk size; `value` so far, `any` once a digit was read.
    Size {
        value: usize,
        any: bool,
    },
    /// Chunk extensions: everything up to the CR.
    Ext {
        value: usize,
    },
    /// The LF after a size line's CR.
    SizeLf {
        value: usize,
    },
    /// `n` payload bytes still to copy.
    Data(usize),
    DataCr,
    DataLf,
    /// Trailer section; `line_start` when the next byte begins a line.
    Trailer {
        line_start: bool,
    },
    /// The LF that ends the trailer section after its CR.
    TrailerLf,
    Done,
}

/// Incremental decoder for `Transfer-Encoding: chunked`. It takes input in pieces of any
/// size: state carries across calls, so a size line, CRLF or multibyte payload may be split
/// anywhere. Payload is appended to the caller's buffer, and every size is checked against
/// `MAX_BODY` before any byte of it is copied.
#[derive(Debug)]
pub struct ChunkDecoder {
    state: Chunk,
    /// Payload bytes appended so far.
    total: usize,
    /// Bytes of the current size line, or of the trailer section, against `MAX_HEAD`.
    line: usize,
}

impl Default for ChunkDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkDecoder {
    pub fn new() -> Self {
        Self {
            state: Chunk::Size {
                value: 0,
                any: false,
            },
            total: 0,
            line: 0,
        }
    }

    /// True once the last chunk, its trailers and the final CRLF have been read.
    pub fn is_done(&self) -> bool {
        self.state == Chunk::Done
    }

    /// Consumes from `input`, appending payload to `out`. Returns how many bytes were used:
    /// all of `input`, unless the message ended inside it (the rest is not part of it).
    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> io::Result<usize> {
        let mut i = 0;
        while i < input.len() {
            if let Chunk::Data(left) = self.state {
                let n = left.min(input.len() - i);
                reserve(out, n)?;
                out.extend_from_slice(&input[i..i + n]);
                i += n;
                self.state = if n == left {
                    Chunk::DataCr
                } else {
                    Chunk::Data(left - n)
                };
                continue;
            }
            let b = input[i];
            i += 1;
            self.byte(b)?;
            if self.is_done() {
                break;
            }
        }
        Ok(i)
    }

    /// One byte outside a payload.
    fn byte(&mut self, b: u8) -> io::Result<()> {
        self.state = match self.state {
            Chunk::Size { value, any } => {
                self.count_line()?;
                match b {
                    b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F' => {
                        let digit = (b as char).to_digit(16).unwrap_or(0) as usize;
                        let value = value
                            .checked_mul(16)
                            .and_then(|v| v.checked_add(digit))
                            .filter(|&v| v <= MAX_BODY)
                            .ok_or_else(|| bad_chunk("chunk too large"))?;
                        Chunk::Size { value, any: true }
                    }
                    b';' | b' ' | b'\t' if any => Chunk::Ext { value },
                    b'\r' if any => Chunk::SizeLf { value },
                    _ => return Err(bad_chunk("malformed chunk size")),
                }
            }
            Chunk::Ext { value } => {
                self.count_line()?;
                match b {
                    b'\r' => Chunk::SizeLf { value },
                    b'\n' => return Err(bad_chunk("malformed chunk extension")),
                    _ => Chunk::Ext { value },
                }
            }
            Chunk::SizeLf { value } => {
                if b != b'\n' {
                    return Err(bad_chunk("malformed chunk size"));
                }
                if value == 0 {
                    self.line = 0;
                    Chunk::Trailer { line_start: true }
                } else {
                    if self.total + value > MAX_BODY {
                        return Err(bad_chunk("chunked body too large"));
                    }
                    self.total += value;
                    Chunk::Data(value)
                }
            }
            Chunk::DataCr => {
                if b != b'\r' {
                    return Err(bad_chunk("chunk data not followed by CRLF"));
                }
                Chunk::DataLf
            }
            Chunk::DataLf => {
                if b != b'\n' {
                    return Err(bad_chunk("chunk data not followed by CRLF"));
                }
                self.line = 0;
                Chunk::Size {
                    value: 0,
                    any: false,
                }
            }
            Chunk::Trailer { line_start } => {
                self.count_line()?;
                match (line_start, b) {
                    (true, b'\r') => Chunk::TrailerLf,
                    (true, b'\n') => return Err(bad_chunk("malformed trailer")),
                    (_, b'\n') => Chunk::Trailer { line_start: true },
                    _ => Chunk::Trailer { line_start: false },
                }
            }
            Chunk::TrailerLf => {
                if b != b'\n' {
                    return Err(bad_chunk("malformed end of chunked body"));
                }
                Chunk::Done
            }
            // Reached only through `feed`, which stops at Done.
            Chunk::Data(_) | Chunk::Done => self.state,
        };
        Ok(())
    }

    fn count_line(&mut self) -> io::Result<()> {
        self.line += 1;
        if self.line > MAX_HEAD {
            return Err(bad_chunk("chunk framing too large"));
        }
        Ok(())
    }
}

/// Inflates one or more concatenated gzip members into `out` (cleared first). The output
/// is capped at `MAX_BODY`; non-gzip trailing bytes are rejected.
fn gunzip(input: &[u8], out: &mut Vec<u8>) -> io::Result<()> {
    out.clear();
    if input.is_empty() {
        // A zero-length body is still labelled gzip by some servers; it has nothing to inflate.
        return Ok(());
    }
    let mut chunk = [0u8; 64 << 10];
    let mut at = 0usize;
    while at < input.len() {
        let mut z = Decompress::new_gzip(15);
        loop {
            let (in_before, out_before) = (z.total_in(), z.total_out());
            let status = z
                .decompress(&input[at..], &mut chunk, FlushDecompress::None)
                .map_err(|_| invalid("malformed gzip body"))?;
            let produced = (z.total_out() - out_before) as usize;
            if out.len() + produced > MAX_BODY {
                return Err(invalid("inflated body too large"));
            }
            reserve(out, produced)?;
            out.extend_from_slice(&chunk[..produced]);
            at += (z.total_in() - in_before) as usize;
            if status == Status::StreamEnd {
                break;
            }
            if z.total_in() == in_before && produced == 0 {
                return Err(invalid("truncated gzip body"));
            }
        }
    }
    Ok(())
}

/// Writes all of `bytes` and flushes. Over TLS a write can return with its last records still
/// queued in rustls, which only a flush sends; until then the peer never sees the request.
async fn write_flushed<W: AsyncWrite + Unpin>(stream: &mut W, bytes: &[u8]) -> io::Result<()> {
    stream.write_all(bytes).await?;
    stream.flush().await
}

async fn deadline<T>(limit: Duration, work: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    tokio::time::timeout(limit, work)
        .await
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

struct Peer {
    addr: std::net::SocketAddr,
    tls: Option<(
        rustls::pki_types::ServerName<'static>,
        Arc<rustls::ClientConfig>,
    )>,
}

impl Peer {
    async fn open(&self, limit: Duration) -> io::Result<Stream> {
        deadline(limit, async {
            let tcp = TcpStream::connect(self.addr).await?;
            tcp.set_nodelay(true)?;
            let Some((name, cfg)) = &self.tls else {
                return Ok(Stream::Plain(tcp));
            };
            let tls = tokio_rustls::TlsConnector::from(cfg.clone())
                .connect(name.clone(), tcp)
                .await?;
            Ok(Stream::Tls(Box::new(tls)))
        })
        .await
    }
}

pub struct Conn {
    stream: Stream,
    peer: Peer,
    timeout: Duration,
    stale: bool,
    /// Whether the current exchange has read any response bytes.
    answered: bool,
    accept_gzip: bool,
    meta: ResponseMeta,
    body: Body,
    /// Wire bytes: the head, then a Content-Length body.
    rbuf: Vec<u8>,
    /// Payload of a chunked body.
    dbuf: Vec<u8>,
    /// Payload after gzip decoding.
    obuf: Vec<u8>,
    /// The request as sent: `wbuf` with the runtime's unsigned headers added.
    sbuf: Vec<u8>,
    pub wbuf: Vec<u8>,
}

impl Conn {
    pub async fn connect(addr: std::net::SocketAddr, timeout: Duration) -> io::Result<Self> {
        Self::open(Peer { addr, tls: None }, timeout).await
    }

    pub async fn connect_tls(
        addr: std::net::SocketAddr,
        name: rustls::pki_types::ServerName<'static>,
        cfg: Arc<rustls::ClientConfig>,
        timeout: Duration,
    ) -> io::Result<Self> {
        let tls = Some((name, cfg));
        Self::open(Peer { addr, tls }, timeout).await
    }

    async fn open(peer: Peer, timeout: Duration) -> io::Result<Self> {
        Ok(Self {
            stream: peer.open(timeout).await?,
            peer,
            timeout,
            stale: false,
            answered: false,
            accept_gzip: true,
            meta: ResponseMeta::default(),
            body: Body::Wire { start: 0, end: 0 },
            rbuf: Vec::with_capacity(BUF_INITIAL),
            dbuf: Vec::new(),
            obuf: Vec::new(),
            sbuf: Vec::with_capacity(4096),
            wbuf: Vec::with_capacity(4096),
        })
    }

    /// Whether requests ask for gzip (`Accept-Encoding: gzip`). On by default; the header is
    /// added unsigned, so turning it off or on never changes a signature.
    pub fn set_accept_gzip(&mut self, on: bool) {
        self.accept_gzip = on;
    }

    /// Headers of the most recent response.
    pub fn response_meta(&self) -> &ResponseMeta {
        &self.meta
    }

    /// Capacity of the wire read buffer, in bytes.
    pub fn read_buffer_capacity(&self) -> usize {
        self.rbuf.capacity()
    }

    /// Gives back buffers that grew past `BUF_LARGE` for one large response, so an idle
    /// connection holds its initial buffer. Call it once the body has been used. It also
    /// runs at the start of every request.
    pub fn trim(&mut self) {
        if self.rbuf.capacity() > BUF_LARGE {
            self.rbuf = Vec::with_capacity(BUF_INITIAL);
        }
        for buf in [&mut self.dbuf, &mut self.obuf] {
            if buf.capacity() > BUF_LARGE {
                *buf = Vec::new();
            }
        }
    }

    /// Whether the connection can carry another request. False once an exchange failed or
    /// the response said `Connection: close`; the next `roundtrip` then dials again.
    pub fn is_reusable(&self) -> bool {
        !self.stale
    }

    /// Whether the current exchange has read any response bytes. A failure before that point
    /// left the request unanswered, so it is safe to send the request again.
    pub fn got_response_bytes(&self) -> bool {
        self.answered
    }

    pub async fn roundtrip(&mut self) -> io::Result<(u16, &[u8])> {
        if self.stale {
            self.stream = self.peer.open(self.timeout).await?;
            self.stale = false;
        }
        // Stays set unless the exchange completes, so a failed exchange is never reused.
        self.stale = true;
        self.answered = false;
        let head = deadline(self.timeout * HARD_CAP_FACTOR, self.exchange()).await?;
        self.stale = head.close;
        Ok((head.status, self.body_bytes()))
    }

    fn body_bytes(&self) -> &[u8] {
        match self.body {
            Body::Wire { start, end } => &self.rbuf[start..end],
            Body::Chunked => &self.dbuf,
            Body::Inflated => &self.obuf,
        }
    }

    async fn exchange(&mut self) -> io::Result<Head> {
        self.trim();
        deadline(self.timeout, self.send()).await?;
        self.rbuf.clear();
        let head = loop {
            match parse_head(&self.rbuf, &mut self.meta)? {
                // Interim responses (100 Continue and the like) are skipped.
                Some(head) if (100..200).contains(&head.status) => {
                    self.rbuf.drain(..head.len);
                }
                Some(head) => break head,
                None => self.fill(READ_CHUNK).await?,
            }
        };
        let wire = match head.framing {
            Framing::Length(n) => {
                let end = head.len + n;
                while self.rbuf.len() < end {
                    self.fill(end - self.rbuf.len()).await?;
                }
                Body::Wire {
                    start: head.len,
                    end,
                }
            }
            Framing::Chunked => {
                self.dechunk(head.len).await?;
                Body::Chunked
            }
        };
        self.body = if head.gzip {
            let input = match wire {
                Body::Wire { start, end } => &self.rbuf[start..end],
                _ => &self.dbuf[..],
            };
            gunzip(input, &mut self.obuf)?;
            Body::Inflated
        } else {
            wire
        };
        Ok(head)
    }

    /// Writes the request, with the unsigned headers inserted after its request line.
    async fn send(&mut self) -> io::Result<()> {
        let Some(line_end) = memchr::memmem::find(&self.wbuf, b"\r\n").map(|i| i + 2) else {
            return write_flushed(&mut self.stream, &self.wbuf).await;
        };
        self.sbuf.clear();
        self.sbuf.extend_from_slice(&self.wbuf[..line_end]);
        self.sbuf.extend_from_slice(USER_AGENT);
        if self.accept_gzip {
            self.sbuf.extend_from_slice(ACCEPT_GZIP);
        }
        self.sbuf.extend_from_slice(&self.wbuf[line_end..]);
        write_flushed(&mut self.stream, &self.sbuf).await
    }

    /// Decodes the chunked body that starts at `rbuf[from..]` into `dbuf`, reading more
    /// wire bytes as needed, and stops after the final CRLF.
    async fn dechunk(&mut self, from: usize) -> io::Result<()> {
        let mut dec = ChunkDecoder::new();
        self.dbuf.clear();
        let mut at = from;
        loop {
            if at < self.rbuf.len() {
                at += dec.feed(&self.rbuf[at..], &mut self.dbuf)?;
                if dec.is_done() {
                    return Ok(());
                }
            } else {
                self.rbuf.clear();
                at = 0;
                self.fill(READ_CHUNK).await?;
            }
        }
    }

    /// Reads at least one more byte. The connection timeout bounds this one wait: a peer
    /// that keeps sending, however slowly, is never timed out here.
    async fn fill(&mut self, want: usize) -> io::Result<()> {
        reserve(&mut self.rbuf, want)?;
        let timeout = self.timeout;
        match deadline(timeout, self.stream.read_buf(&mut self.rbuf)).await? {
            0 => Err(io::ErrorKind::UnexpectedEof.into()),
            _ => {
                self.answered = true;
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head_of(head: &str) -> io::Result<Option<Head>> {
        parse_head(head.as_bytes(), &mut ResponseMeta::default())
    }

    fn closes(head: &str) -> bool {
        head_of(head).unwrap().unwrap().close
    }

    #[test]
    fn a_response_says_whether_the_connection_survives_it() {
        assert!(!closes("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n"));
        assert!(closes(
            "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        ));
        assert!(closes(
            "HTTP/1.1 200 OK\r\nconnection: Upgrade , CLOSE\r\nContent-Length: 0\r\n\r\n"
        ));
        assert!(!closes(
            "HTTP/1.1 200 OK\r\nConnection: keep-alive\r\nContent-Length: 0\r\n\r\n"
        ));
        assert!(!closes(
            "HTTP/1.1 200 OK\r\nConnection: closed\r\nContent-Length: 0\r\n\r\n"
        ));
        assert!(closes("HTTP/1.0 200 OK\r\nContent-Length: 0\r\n\r\n"));
        assert!(!closes(
            "HTTP/1.0 200 OK\r\nConnection: Keep-Alive\r\nContent-Length: 0\r\n\r\n"
        ));
        for head in [
            "HTTP/1.1 200 OK\r\nConnection: keep-alive, close\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nConnection: close\r\nConnection: keep-alive\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.0 200 OK\r\nConnection: keep-alive\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        ] {
            assert!(closes(head), "{head:?}");
        }
    }

    fn padded_head(len: usize) -> Vec<u8> {
        let mut head = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nX-Pad: ".to_vec();
        head.resize(len - 4, b'a');
        head.extend_from_slice(b"\r\n\r\n");
        head
    }

    #[test]
    fn a_complete_head_is_held_to_the_same_limit_as_an_unfinished_one() {
        let largest = parse_head(&padded_head(MAX_HEAD), &mut ResponseMeta::default())
            .unwrap()
            .unwrap();
        assert_eq!(largest.len, MAX_HEAD);
        let err = parse_head(&padded_head(MAX_HEAD + 1), &mut ResponseMeta::default()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("too large"), "{err}");
    }

    #[test]
    fn chunked_framing_is_recognised_and_other_codings_are_refused() {
        let head = head_of("HTTP/1.1 200 OK\r\nTransfer-Encoding: Chunked\r\n\r\n")
            .unwrap()
            .unwrap();
        assert_eq!(head.framing, Framing::Chunked);
        for te in ["gzip", "gzip, chunked", "identity", "chunked, gzip"] {
            let err = head_of(&format!(
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: {te}\r\n\r\n"
            ))
            .unwrap_err();
            assert!(err.to_string().contains("transfer coding"), "{te}: {err}");
        }
    }

    #[test]
    fn content_codings_other_than_gzip_and_identity_are_refused() {
        let gz = head_of("HTTP/1.1 200 OK\r\nContent-Encoding: GZIP\r\nContent-Length: 0\r\n\r\n")
            .unwrap()
            .unwrap();
        assert!(gz.gzip);
        let id =
            head_of("HTTP/1.1 200 OK\r\nContent-Encoding: identity\r\nContent-Length: 0\r\n\r\n")
                .unwrap()
                .unwrap();
        assert!(!id.gzip);
        assert!(
            head_of("HTTP/1.1 200 OK\r\nContent-Encoding: br\r\nContent-Length: 0\r\n\r\n")
                .is_err()
        );
    }

    #[test]
    fn metadata_headers_are_captured_and_absent_ones_allocate_nothing() {
        let mut meta = ResponseMeta::default();
        let head = b"HTTP/1.1 400 Bad\r\nx-amzn-ErrorType: ThrottlingException:http://internal.amazon.com/\r\nx-amzn-requestid: REQ-1\r\nx-amz-request-id: REQ-2\r\nRetry-After: 7\r\nContent-Length: 0\r\n\r\n";
        parse_head(head, &mut meta).unwrap().unwrap();
        assert_eq!(meta.error_type(), Some("ThrottlingException"));
        assert_eq!(meta.request_id(), Some("REQ-2"));
        assert_eq!(meta.retry_after(), Some(7));
        assert_eq!(meta.content_encoding(), None);

        parse_head(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n", &mut meta)
            .unwrap()
            .unwrap();
        assert_eq!(meta, ResponseMeta::default());

        let mut fresh = ResponseMeta::default();
        parse_head(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n", &mut fresh)
            .unwrap()
            .unwrap();
        assert_eq!(fresh.error_type.capacity(), 0);
        assert_eq!(fresh.request_id.capacity(), 0);
        assert_eq!(fresh.content_encoding.capacity(), 0);
    }

    #[test]
    fn retry_after_as_a_date_is_not_a_number() {
        let mut meta = ResponseMeta::default();
        let head = b"HTTP/1.1 503 X\r\nRetry-After: Wed, 21 Oct 2015 07:28:00 GMT\r\nContent-Length: 0\r\n\r\n";
        parse_head(head, &mut meta).unwrap().unwrap();
        assert_eq!(meta.retry_after(), None);
    }

    /// Feeds `pieces` one after another, re-offering whatever each feed left unused, and
    /// returns the payload and whether the decoder finished.
    fn decode_pieces(pieces: &[&[u8]]) -> io::Result<(Vec<u8>, bool)> {
        let mut dec = ChunkDecoder::new();
        let mut out = Vec::new();
        for piece in pieces {
            let mut rest = *piece;
            while !rest.is_empty() && !dec.is_done() {
                let used = dec.feed(rest, &mut out)?;
                rest = &rest[used..];
            }
        }
        Ok((out, dec.is_done()))
    }

    const WIRE: &[u8] = b"5\r\nhello\r\n1a;name=\"v\"\r\nabcdefghijklmnopqrstuvwxyz\r\n6;x\r\n\xc3\xa9\xf0\x9f\x98\x80\r\n0\r\nX-Checksum: abc\r\nX-Other: d\r\n\r\n";
    const PAYLOAD: &[u8] = b"helloabcdefghijklmnopqrstuvwxyz\xc3\xa9\xf0\x9f\x98\x80";

    #[test]
    fn chunked_payload_is_the_same_however_the_input_is_split() {
        for split in 0..=WIRE.len() {
            let (a, b) = WIRE.split_at(split);
            let (out, done) = decode_pieces(&[a, b]).unwrap();
            assert!(done, "split {split}");
            assert_eq!(out, PAYLOAD, "split {split}");
        }
    }

    #[test]
    fn chunked_payload_decodes_one_byte_at_a_time() {
        let pieces: Vec<&[u8]> = WIRE.chunks(1).collect();
        let (out, done) = decode_pieces(&pieces).unwrap();
        assert!(done);
        assert_eq!(out, PAYLOAD);
    }

    #[test]
    fn a_multibyte_character_split_across_chunks_comes_out_whole() {
        // "é😀\n" is c3 a9 f0 9f 98 80 0a, cut inside both characters.
        let wire = b"1\r\n\xc3\r\n3\r\n\xa9\xf0\x9f\r\n2\r\n\x98\x80\r\n1\r\n\n\r\n0\r\n\r\n";
        let (out, done) = decode_pieces(&[&wire[..]]).unwrap();
        assert!(done);
        assert_eq!(out, "é😀\n".as_bytes());
    }

    #[test]
    fn the_message_ends_at_its_final_crlf_and_leaves_the_rest() {
        let mut dec = ChunkDecoder::new();
        let mut out = Vec::new();
        let input = b"1\r\nx\r\n0\r\n\r\nNEXT";
        let used = dec.feed(input, &mut out).unwrap();
        assert!(dec.is_done());
        assert_eq!(&input[used..], b"NEXT");
        assert_eq!(out, b"x");
    }

    #[test]
    fn upper_case_hex_leading_zeros_and_extensions_are_accepted() {
        let (out, done) = decode_pieces(&[b"000A ; a=b;c\r\n0123456789\r\n0\r\n\r\n"]).unwrap();
        assert!(done);
        assert_eq!(out, b"0123456789");
    }

    fn fails(wire: &[u8]) -> io::Error {
        decode_pieces(&[wire]).unwrap_err()
    }

    #[test]
    fn malformed_framing_is_an_error() {
        assert!(
            fails(b"g\r\n\r\n")
                .to_string()
                .contains("malformed chunk size")
        );
        assert!(fails(b"\r\n").to_string().contains("malformed chunk size"));
        assert!(fails(b"1\r\nxx\r\n").to_string().contains("CRLF"));
        assert!(
            fails(b"1\nx\r\n")
                .to_string()
                .contains("malformed chunk size")
        );
        assert!(
            fails(b"1\r\nx\r\n0\r\n\n")
                .to_string()
                .contains("malformed trailer")
        );
    }

    #[test]
    fn a_size_past_the_body_limit_is_an_error_before_any_payload_is_read() {
        let wire = format!("{:x}\r\n", MAX_BODY + 1);
        assert!(fails(wire.as_bytes()).to_string().contains("too large"));
        let wire = format!("{:X}\r\n", u64::MAX);
        assert!(fails(wire.as_bytes()).to_string().contains("too large"));
    }

    #[test]
    fn chunks_that_together_pass_the_body_limit_are_an_error() {
        let half = MAX_BODY / 2 + 1;
        let mut wire = format!("{half:x}\r\n").into_bytes();
        wire.resize(wire.len() + half, b'x');
        wire.extend_from_slice(format!("\r\n{half:x}\r\n").as_bytes());
        let err = decode_pieces(&[&wire[..]]).unwrap_err();
        assert!(err.to_string().contains("too large"), "{err}");
    }

    #[test]
    fn a_huge_size_line_is_an_error() {
        let mut wire = b"1;".to_vec();
        wire.resize(MAX_HEAD + 10, b'e');
        wire.extend_from_slice(b"\r\nx\r\n0\r\n\r\n");
        assert!(fails(&wire).to_string().contains("too large"));
        let mut long_digits = vec![b'0'; MAX_HEAD + 10];
        long_digits.extend_from_slice(b"1\r\n");
        assert!(fails(&long_digits).to_string().contains("too large"));
    }

    #[test]
    fn huge_trailers_are_an_error() {
        let mut wire = b"0\r\n".to_vec();
        wire.resize(3 + MAX_HEAD + 10, b'y');
        assert!(fails(&wire).to_string().contains("too large"));
    }

    #[test]
    fn gzip_bodies_inflate_and_are_capped_at_the_body_limit() {
        use flate2::{Compression, write::GzEncoder};
        use std::io::Write as _;
        let gz = |data: &[u8]| {
            let mut e = GzEncoder::new(Vec::new(), Compression::fast());
            e.write_all(data).unwrap();
            e.finish().unwrap()
        };
        let text = b"hello gzip ".repeat(100_000);
        let mut out = Vec::new();
        gunzip(&gz(&text), &mut out).unwrap();
        assert_eq!(out, text);
        let mut members = gz(b"ok");
        members.extend_from_slice(&gz(b" + second member"));
        gunzip(&members, &mut out).unwrap();
        assert_eq!(out, b"ok + second member");
        let mut tail = gz(b"ok");
        tail.extend_from_slice(b"trailing junk");
        assert!(gunzip(&tail, &mut out).is_err());
        gunzip(&[], &mut out).unwrap();
        assert!(out.is_empty());
        let err = gunzip(&gz(b"truncate me")[..8], &mut out).unwrap_err();
        assert!(err.to_string().contains("truncated"), "{err}");
        let bomb = gz(&vec![0u8; MAX_BODY + 1]);
        let err = gunzip(&bomb, &mut out).unwrap_err();
        assert!(err.to_string().contains("too large"), "{err}");
    }

    /// Accepts at most 16 bytes per write, then reports itself full once: a socket whose
    /// buffer runs out partway through a TLS record.
    struct Stingy<S> {
        inner: S,
        full: bool,
    }

    impl<S: AsyncRead + Unpin> AsyncRead for Stingy<S> {
        fn poll_read(
            self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            Pin::new(&mut self.get_mut().inner).poll_read(cx, buf)
        }
    }

    impl<S: AsyncWrite + Unpin> AsyncWrite for Stingy<S> {
        fn poll_write(
            self: Pin<&mut Self>,
            cx: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            let this = self.get_mut();
            if std::mem::take(&mut this.full) {
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            match Pin::new(&mut this.inner).poll_write(cx, &buf[..buf.len().min(16)]) {
                Poll::Ready(Ok(n)) => {
                    this.full = true;
                    Poll::Ready(Ok(n))
                }
                other => other,
            }
        }
        fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.get_mut().inner).poll_flush(cx)
        }
        fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
            Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
        }
    }

    /// A request that meets a full socket must be out of rustls when the write returns: a
    /// write that returns with records still queued sends nothing more until something
    /// writes again, so the request never reaches the peer.
    #[tokio::test]
    async fn a_request_leaves_rustls_before_its_write_returns() {
        let (client_io, server_io) = tokio::io::duplex(64 << 10);
        let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
        let server_cfg = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![ck.cert.der().clone()], key)
        .unwrap();
        // The peer finishes the handshake, keeps its end open, and then reads nothing more.
        let peer = tokio::spawn(async move {
            let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server_cfg));
            let _open = acceptor.accept(server_io).await;
            std::future::pending::<()>().await
        });
        let mut roots = rustls::RootCertStore::empty();
        roots.add(ck.cert.der().clone()).unwrap();
        let connector = tokio_rustls::TlsConnector::from(tls_config(roots).unwrap());
        let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
        let mut tls = connector
            .connect(
                name,
                Stingy {
                    inner: client_io,
                    full: false,
                },
            )
            .await
            .unwrap();

        write_flushed(&mut tls, b"GET /7/1 HTTP/1.1\r\n\r\n")
            .await
            .unwrap();
        let (_, conn) = tls.get_ref();
        assert!(!conn.wants_write(), "request left queued in rustls");
        peer.abort();
    }
}
