use flate2::{Decompress, FlushDecompress, Status};
use std::fmt;
use std::io;

pub const MAX_HEAD: usize = 64 << 10;

pub const MAX_BODY: usize = 64 << 20;

pub const DEFAULT_BUF_CAP: usize = 256 << 10;

pub const LARGE_BUF_THRESHOLD: usize = 1 << 20;

pub const USER_AGENT: &str = "aws-inv/2";

const META_VALUE_MAX: usize = 1024;

const MAX_HEADERS: usize = 64;

#[derive(Debug)]
pub enum Http1Error {
    Io(io::Error),
    MalformedResponse(&'static str),
    /// The request head would not be a single well-formed HTTP/1.1 message
    /// (CR/LF/NUL injection, non-token method or header name, whitespace in
    /// the request target or host).
    InvalidRequest(&'static str),
    HeadTooLarge,
    BodyTooLarge,
    UnsupportedTransferEncoding,
    UnsupportedContentEncoding,
    InvalidChunk(&'static str),
    GzipDecode(&'static str),
    OutOfMemory,
    UnexpectedEof,
}

impl fmt::Display for Http1Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "http1 i/o error: {e}"),
            Self::MalformedResponse(msg) => write!(f, "malformed HTTP/1.1 response: {msg}"),
            Self::InvalidRequest(msg) => write!(f, "invalid HTTP/1.1 request: {msg}"),
            Self::HeadTooLarge => write!(f, "HTTP/1.1 response head exceeds {MAX_HEAD} bytes"),
            Self::BodyTooLarge => write!(f, "HTTP/1.1 response body exceeds {MAX_BODY} bytes"),
            Self::UnsupportedTransferEncoding => write!(f, "unsupported transfer-encoding"),
            Self::UnsupportedContentEncoding => write!(f, "unsupported content-encoding"),
            Self::InvalidChunk(msg) => write!(f, "invalid chunked encoding: {msg}"),
            Self::GzipDecode(msg) => write!(f, "gzip decompression failed: {msg}"),
            Self::OutOfMemory => write!(f, "buffer allocation failed (out of memory)"),
            Self::UnexpectedEof => write!(f, "unexpected EOF while reading HTTP/1.1 response"),
        }
    }
}

impl std::error::Error for Http1Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for Http1Error {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

fn try_reserve(buf: &mut Vec<u8>, extra: usize) -> Result<(), Http1Error> {
    buf.try_reserve(extra).map_err(|_| Http1Error::OutOfMemory)
}

fn is_stripped_sdk_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("amz-sdk-invocation-id")
        || name.eq_ignore_ascii_case("amz-sdk-request")
}

#[derive(Debug, Clone, Copy)]
pub struct Http1Request<'a> {
    pub method: &'a str,
    pub path_and_query: &'a str,
    pub host: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a [u8],
    pub accept_gzip: bool,
    pub keep_alive: bool,
}

impl<'a> Http1Request<'a> {
    pub fn new(
        method: &'a str,
        path_and_query: &'a str,
        host: &'a str,
        headers: &'a [(&'a str, &'a str)],
        body: &'a [u8],
    ) -> Self {
        Self {
            method,
            path_and_query,
            host,
            headers,
            body,
            accept_gzip: true,
            keep_alive: true,
        }
    }
}

fn format_usize_ascii(mut n: usize, buf: &mut [u8; 20]) -> &[u8] {
    if n == 0 {
        buf[19] = b'0';
        return &buf[19..];
    }
    let mut pos = 20usize;
    while n > 0 && pos > 0 {
        pos = pos.saturating_sub(1);
        let digit = (n % 10) as u8;
        if let Some(slot) = buf.get_mut(pos) {
            *slot = b'0'.saturating_add(digit);
        }
        n /= 10;
    }
    buf.get(pos..).unwrap_or(b"0")
}

/// RFC 9110 §5.6.2 `tchar`.
#[inline]
const fn is_tchar(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'#'
            | b'$'
            | b'%'
            | b'&'
            | b'\''
            | b'*'
            | b'+'
            | b'-'
            | b'.'
            | b'^'
            | b'_'
            | b'`'
            | b'|'
            | b'~'
            | b'0'..=b'9'
            | b'a'..=b'z'
            | b'A'..=b'Z'
    )
}

/// `token = 1*tchar` (RFC 9110 §5.6.2). Used for methods and field names.
#[inline]
pub(crate) fn is_http_token(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(|&b| is_tchar(b))
}

/// A field value may carry HTAB, SP, VCHAR and obs-text, but never the bytes
/// that terminate or corrupt a header line. Rejecting only CR, LF and NUL keeps
/// this a single SIMD scan on the hot path.
#[inline]
pub(crate) fn is_safe_field_value(v: &[u8]) -> bool {
    memchr::memchr3(b'\r', b'\n', 0, v).is_none()
}

/// Request targets and authorities must be one whitespace-free, control-free
/// word so that the request line cannot be split or extended.
#[inline]
pub(crate) fn is_safe_request_word(v: &[u8]) -> bool {
    !v.is_empty() && v.iter().all(|&b| b > b' ' && b != 0x7f)
}

fn validate_request(req: &Http1Request<'_>, path: &str, has_host: bool) -> Result<(), Http1Error> {
    if !is_http_token(req.method.as_bytes()) {
        return Err(Http1Error::InvalidRequest("method is not an HTTP token"));
    }
    if !is_safe_request_word(path.as_bytes()) {
        return Err(Http1Error::InvalidRequest(
            "request target contains whitespace or control bytes",
        ));
    }
    if !has_host && !is_safe_request_word(req.host.as_bytes()) {
        return Err(Http1Error::InvalidRequest(
            "host contains whitespace or control bytes",
        ));
    }
    for &(k, v) in req.headers {
        if is_stripped_sdk_header(k) {
            continue;
        }
        if !is_http_token(k.as_bytes()) {
            return Err(Http1Error::InvalidRequest(
                "header name is not an HTTP token",
            ));
        }
        if !is_safe_field_value(v.as_bytes()) {
            return Err(Http1Error::InvalidRequest(
                "header value contains CR, LF or NUL",
            ));
        }
    }
    Ok(())
}

pub fn serialize_request_head(req: &Http1Request<'_>, out: &mut Vec<u8>) -> Result<(), Http1Error> {
    out.clear();

    let mut has_host = false;
    let mut has_user_agent = false;
    let mut has_accept_encoding = false;
    let mut has_connection = false;
    let mut has_content_length = false;

    let mut est = req
        .method
        .len()
        .saturating_add(req.path_and_query.len())
        .saturating_add(req.host.len())
        .saturating_add(160);

    for &(k, v) in req.headers {
        if is_stripped_sdk_header(k) {
            continue;
        }
        if k.eq_ignore_ascii_case("host") {
            has_host = true;
        } else if k.eq_ignore_ascii_case("user-agent") {
            has_user_agent = true;
        } else if k.eq_ignore_ascii_case("accept-encoding") {
            has_accept_encoding = true;
        } else if k.eq_ignore_ascii_case("connection") {
            has_connection = true;
        } else if k.eq_ignore_ascii_case("content-length") {
            has_content_length = true;
        }
        est = est
            .saturating_add(k.len())
            .saturating_add(v.len())
            .saturating_add(4);
    }

    let path = if req.path_and_query.is_empty() {
        "/"
    } else {
        req.path_and_query
    };

    validate_request(req, path, has_host)?;

    try_reserve(out, est)?;

    out.extend_from_slice(req.method.as_bytes());
    out.push(b' ');
    out.extend_from_slice(path.as_bytes());
    out.extend_from_slice(b" HTTP/1.1\r\n");

    if !has_host {
        out.extend_from_slice(b"host: ");
        out.extend_from_slice(req.host.as_bytes());
        out.extend_from_slice(b"\r\n");
    }

    if !has_user_agent {
        out.extend_from_slice(b"user-agent: ");
        out.extend_from_slice(USER_AGENT.as_bytes());
        out.extend_from_slice(b"\r\n");
    }

    if req.accept_gzip && !has_accept_encoding {
        out.extend_from_slice(b"accept-encoding: gzip\r\n");
    }

    if !has_connection {
        if req.keep_alive {
            out.extend_from_slice(b"connection: keep-alive\r\n");
        } else {
            out.extend_from_slice(b"connection: close\r\n");
        }
    }

    let needs_content_length = !req.body.is_empty()
        || req.method.eq_ignore_ascii_case("POST")
        || req.method.eq_ignore_ascii_case("PUT")
        || req.method.eq_ignore_ascii_case("PATCH");

    if needs_content_length && !has_content_length {
        let mut num_buf = [0u8; 20];
        let digits = format_usize_ascii(req.body.len(), &mut num_buf);
        out.extend_from_slice(b"content-length: ");
        out.extend_from_slice(digits);
        out.extend_from_slice(b"\r\n");
    }

    for &(k, v) in req.headers {
        if is_stripped_sdk_header(k) {
            continue;
        }
        out.extend_from_slice(k.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(v.as_bytes());
        out.extend_from_slice(b"\r\n");
    }

    out.extend_from_slice(b"\r\n");
    Ok(())
}

pub fn serialize_request(req: &Http1Request<'_>, out: &mut Vec<u8>) -> Result<(), Http1Error> {
    serialize_request_head(req, out)?;
    if !req.body.is_empty() {
        try_reserve(out, req.body.len())?;
        out.extend_from_slice(req.body);
    }
    Ok(())
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ResponseMeta {
    error_type: Vec<u8>,
    request_id: Vec<u8>,
    retry_after: Option<u64>,
    content_encoding: Vec<u8>,
    content_type: Vec<u8>,
    etag: Vec<u8>,
}

impl ResponseMeta {
    pub fn reset(&mut self) {
        self.error_type.clear();
        self.request_id.clear();
        self.retry_after = None;
        self.content_encoding.clear();
        self.content_type.clear();
        self.etag.clear();
    }

    pub fn error_type(&self) -> Option<&str> {
        let whole = bytes_to_str(&self.error_type)?;
        let code = whole.split(':').next().unwrap_or(whole).trim();
        (!code.is_empty()).then_some(code)
    }

    pub fn request_id(&self) -> Option<&str> {
        bytes_to_str(&self.request_id)
    }

    pub fn retry_after(&self) -> Option<u64> {
        self.retry_after
    }

    pub fn content_encoding(&self) -> Option<&str> {
        bytes_to_str(&self.content_encoding)
    }

    pub fn content_type(&self) -> Option<&str> {
        bytes_to_str(&self.content_type)
    }

    pub fn etag(&self) -> Option<&str> {
        bytes_to_str(&self.etag)
    }
}

fn bytes_to_str(v: &[u8]) -> Option<&str> {
    if v.is_empty() {
        None
    } else {
        std::str::from_utf8(v).ok()
    }
}

fn capture_header(dst: &mut Vec<u8>, value: &[u8]) {
    dst.clear();
    let trimmed = value.trim_ascii();
    let len = trimmed.len().min(META_VALUE_MAX);
    if let Some(slice) = trimmed.get(..len) {
        dst.extend_from_slice(slice);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyFraming {
    Length(usize),
    Chunked,
    CloseDelimited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResponseHead {
    pub status: u16,
    pub head_len: usize,
    pub framing: BodyFraming,
    pub gzip: bool,
    pub keep_alive: bool,
}

/// RFC 9112 §6.1/§7: the only transfer coding this client decodes is
/// `chunked`, and it must be the sole (and therefore final) coding. Anything
/// else ("gzip, chunked", "chunked, gzip", "identity", repeated "chunked")
/// would otherwise be framed incorrectly.
fn parse_transfer_coding(value: &[u8], already_chunked: bool) -> Result<(), Http1Error> {
    if already_chunked || !value.trim_ascii().eq_ignore_ascii_case(b"chunked") {
        return Err(Http1Error::UnsupportedTransferEncoding);
    }
    Ok(())
}

/// `Content-Length = 1*DIGIT` (RFC 9110 §8.6). `str::parse` would also accept
/// a leading `+`, which other parsers on the path may read differently.
fn parse_content_length(value: &[u8]) -> Result<usize, Http1Error> {
    const INVALID: Http1Error = Http1Error::MalformedResponse("invalid content-length");
    let digits = value.trim_ascii();
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(INVALID);
    }
    digits.iter().try_fold(0usize, |acc, &d| {
        acc.checked_mul(10)
            .and_then(|v| v.checked_add(usize::from(d.wrapping_sub(b'0'))))
            .ok_or(INVALID)
    })
}

fn header_list_contains(list: &[u8], token: &[u8]) -> bool {
    list.split(|&b| b == b',')
        .any(|item| item.trim_ascii().eq_ignore_ascii_case(token))
}

fn parse_content_coding(value: &[u8]) -> Result<bool, Http1Error> {
    let v = value.trim_ascii();
    if v.is_empty() || v.eq_ignore_ascii_case(b"identity") {
        Ok(false)
    } else if v.eq_ignore_ascii_case(b"gzip") || v.eq_ignore_ascii_case(b"x-gzip") {
        Ok(true)
    } else {
        Err(Http1Error::UnsupportedContentEncoding)
    }
}

fn is_bodiless_status(status: u16) -> bool {
    (100..200).contains(&status) || status == 204 || status == 304
}

pub fn parse_response_head(
    buf: &[u8],
    meta: &mut ResponseMeta,
) -> Result<Option<ResponseHead>, Http1Error> {
    let mut headers = [httparse::EMPTY_HEADER; MAX_HEADERS];
    let mut resp = httparse::Response::new(&mut headers);
    let parsed = resp
        .parse(buf)
        .map_err(|_| Http1Error::MalformedResponse("httparse rejected response head"))?;

    let httparse::Status::Complete(head_len) = parsed else {
        if buf.len() > MAX_HEAD {
            return Err(Http1Error::HeadTooLarge);
        }
        return Ok(None);
    };

    if head_len > MAX_HEAD {
        return Err(Http1Error::HeadTooLarge);
    }

    meta.reset();

    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    let mut gzip = false;
    let mut conn_close = false;
    let mut conn_keep_alive = false;

    for h in resp.headers.iter() {
        let name = h.name;
        if name.eq_ignore_ascii_case("content-length") {
            let parsed_len = parse_content_length(h.value)?;
            if let Some(prev) = content_length
                && prev != parsed_len
            {
                return Err(Http1Error::MalformedResponse("conflicting content-length"));
            }
            content_length = Some(parsed_len);
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            parse_transfer_coding(h.value, chunked)?;
            chunked = true;
        } else if name.eq_ignore_ascii_case("content-encoding") {
            gzip = parse_content_coding(h.value)?;
            capture_header(&mut meta.content_encoding, h.value);
        } else if name.eq_ignore_ascii_case("connection") {
            conn_close |= header_list_contains(h.value, b"close");
            conn_keep_alive |= header_list_contains(h.value, b"keep-alive");
        } else if name.eq_ignore_ascii_case("x-amzn-errortype") {
            capture_header(&mut meta.error_type, h.value);
        } else if name.eq_ignore_ascii_case("x-amz-request-id")
            || name.eq_ignore_ascii_case("x-amzn-requestid")
        {
            capture_header(&mut meta.request_id, h.value);
        } else if name.eq_ignore_ascii_case("retry-after") {
            meta.retry_after = std::str::from_utf8(h.value)
                .ok()
                .and_then(|v| v.trim().parse::<u64>().ok());
        } else if name.eq_ignore_ascii_case("content-type") {
            capture_header(&mut meta.content_type, h.value);
        } else if name.eq_ignore_ascii_case("etag") {
            capture_header(&mut meta.etag, h.value);
        }
    }

    // RFC 9112 §6.3 item 3: both framings present is a smuggling/desync
    // signal. Fail the exchange rather than guess, so the connection is not
    // reused with an ambiguous body boundary.
    if chunked && content_length.is_some() {
        return Err(Http1Error::MalformedResponse(
            "both transfer-encoding and content-length present",
        ));
    }

    let status = resp
        .code
        .ok_or(Http1Error::MalformedResponse("missing status code"))?;
    let is_http10 = resp.version == Some(0);
    let mut keep_alive = if is_http10 {
        conn_keep_alive && !conn_close
    } else {
        !conn_close
    };

    let framing = if is_bodiless_status(status) {
        BodyFraming::Length(0)
    } else if chunked {
        BodyFraming::Chunked
    } else if let Some(n) = content_length {
        if n > MAX_BODY {
            return Err(Http1Error::BodyTooLarge);
        }
        BodyFraming::Length(n)
    } else {
        keep_alive = false;
        BodyFraming::CloseDelimited
    };

    Ok(Some(ResponseHead {
        status,
        head_len,
        framing,
        gzip,
        keep_alive,
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChunkState {
    Size { value: usize, any_digit: bool },
    Ext { value: usize },
    SizeLf { value: usize },
    Data(usize),
    DataCr,
    DataLf,
    Trailer { line_start: bool },
    TrailerLf,
    Done,
}

#[derive(Debug)]
pub struct ChunkDecoder {
    state: ChunkState,
    total_payload: usize,
    line_bytes: usize,
}

impl Default for ChunkDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkDecoder {
    pub fn new() -> Self {
        Self {
            state: ChunkState::Size {
                value: 0,
                any_digit: false,
            },
            total_payload: 0,
            line_bytes: 0,
        }
    }

    pub fn reset(&mut self) {
        self.state = ChunkState::Size {
            value: 0,
            any_digit: false,
        };
        self.total_payload = 0;
        self.line_bytes = 0;
    }

    pub fn is_done(&self) -> bool {
        self.state == ChunkState::Done
    }

    pub fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<usize, Http1Error> {
        let mut i = 0usize;
        while i < input.len() {
            if let ChunkState::Data(left) = self.state {
                let avail = input.len().saturating_sub(i);
                let n = left.min(avail);
                let slice = input
                    .get(i..i.saturating_add(n))
                    .ok_or(Http1Error::InvalidChunk("chunk slice out of bounds"))?;
                try_reserve(out, n)?;
                out.extend_from_slice(slice);
                i = i.saturating_add(n);
                self.state = if n == left {
                    ChunkState::DataCr
                } else {
                    ChunkState::Data(left.saturating_sub(n))
                };
                continue;
            }

            let Some(&b) = input.get(i) else {
                break;
            };
            i = i.saturating_add(1);

            match self.state {
                ChunkState::Size { value, any_digit } => {
                    self.line_bytes = self.line_bytes.saturating_add(1);
                    if self.line_bytes > MAX_HEAD {
                        return Err(Http1Error::InvalidChunk("chunk size line too long"));
                    }
                    if let Some(digit) = hex_digit(b) {
                        let next = value
                            .checked_mul(16)
                            .and_then(|v| v.checked_add(usize::from(digit)))
                            .ok_or(Http1Error::BodyTooLarge)?;
                        if next > MAX_BODY {
                            return Err(Http1Error::BodyTooLarge);
                        }
                        self.state = ChunkState::Size {
                            value: next,
                            any_digit: true,
                        };
                    } else if b == b';' || b == b' ' || b == b'\t' {
                        if !any_digit {
                            return Err(Http1Error::InvalidChunk("missing chunk size digits"));
                        }
                        self.state = ChunkState::Ext { value };
                    } else if b == b'\r' {
                        if !any_digit {
                            return Err(Http1Error::InvalidChunk("empty chunk size line"));
                        }
                        self.state = ChunkState::SizeLf { value };
                    } else {
                        return Err(Http1Error::InvalidChunk("invalid byte in chunk size"));
                    }
                }
                ChunkState::Ext { value } => {
                    self.line_bytes = self.line_bytes.saturating_add(1);
                    if self.line_bytes > MAX_HEAD {
                        return Err(Http1Error::InvalidChunk("chunk extension too long"));
                    }
                    if b == b'\r' {
                        self.state = ChunkState::SizeLf { value };
                    }
                }
                ChunkState::SizeLf { value } => {
                    if b != b'\n' {
                        return Err(Http1Error::InvalidChunk("expected LF after chunk size CR"));
                    }
                    self.line_bytes = 0;
                    if value == 0 {
                        self.state = ChunkState::Trailer { line_start: true };
                    } else {
                        let new_total = self
                            .total_payload
                            .checked_add(value)
                            .ok_or(Http1Error::BodyTooLarge)?;
                        if new_total > MAX_BODY {
                            return Err(Http1Error::BodyTooLarge);
                        }
                        self.total_payload = new_total;
                        self.state = ChunkState::Data(value);
                    }
                }
                ChunkState::Data(_) => {}
                ChunkState::DataCr => {
                    if b != b'\r' {
                        return Err(Http1Error::InvalidChunk("expected CR after chunk data"));
                    }
                    self.state = ChunkState::DataLf;
                }
                ChunkState::DataLf => {
                    if b != b'\n' {
                        return Err(Http1Error::InvalidChunk("expected LF after chunk data CR"));
                    }
                    self.line_bytes = 0;
                    self.state = ChunkState::Size {
                        value: 0,
                        any_digit: false,
                    };
                }
                ChunkState::Trailer { line_start } => {
                    self.line_bytes = self.line_bytes.saturating_add(1);
                    if self.line_bytes > MAX_HEAD {
                        return Err(Http1Error::InvalidChunk("chunk trailers too large"));
                    }
                    if line_start && b == b'\r' {
                        self.state = ChunkState::TrailerLf;
                    } else if b == b'\n' {
                        self.state = ChunkState::Trailer { line_start: true };
                    } else {
                        self.state = ChunkState::Trailer { line_start: false };
                    }
                }
                ChunkState::TrailerLf => {
                    if b != b'\n' {
                        return Err(Http1Error::InvalidChunk(
                            "expected LF ending chunk trailers",
                        ));
                    }
                    self.state = ChunkState::Done;
                    break;
                }
                ChunkState::Done => {
                    i = i.saturating_sub(1);
                    break;
                }
            }
        }
        Ok(i)
    }
}

fn hex_digit(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub struct GzipDecoder {
    decompress: Decompress,
}

impl fmt::Debug for GzipDecoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GzipDecoder")
            .field("total_in", &self.decompress.total_in())
            .field("total_out", &self.decompress.total_out())
            .finish()
    }
}

impl Default for GzipDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl GzipDecoder {
    pub fn new() -> Self {
        Self {
            decompress: Decompress::new_gzip(15),
        }
    }

    pub fn decompress_into(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(), Http1Error> {
        out.clear();
        if input.is_empty() {
            return Ok(());
        }

        let mut offset = 0usize;
        while offset < input.len() {
            self.decompress.reset(true);
            let mut member_done = false;

            while !member_done {
                if out.len() >= MAX_BODY {
                    return Err(Http1Error::BodyTooLarge);
                }

                let spare_need = 16_384usize.min(MAX_BODY.saturating_sub(out.len()));
                if out.capacity().saturating_sub(out.len()) < spare_need {
                    try_reserve(out, spare_need)?;
                }

                let before_in = self.decompress.total_in();
                let before_out = self.decompress.total_out();
                let remaining = input
                    .get(offset..)
                    .ok_or(Http1Error::GzipDecode("input slice out of bounds"))?;

                let status = self
                    .decompress
                    .decompress_vec(remaining, out, FlushDecompress::Finish)
                    .map_err(|_| Http1Error::GzipDecode("corrupt gzip stream"))?;

                let consumed = (self.decompress.total_in().saturating_sub(before_in)) as usize;
                let produced = (self.decompress.total_out().saturating_sub(before_out)) as usize;
                offset = offset.saturating_add(consumed);

                if out.len() > MAX_BODY {
                    return Err(Http1Error::BodyTooLarge);
                }

                match status {
                    Status::StreamEnd => {
                        member_done = true;
                    }
                    Status::Ok | Status::BufError => {
                        if consumed == 0 && produced == 0 {
                            if offset >= input.len() {
                                return Err(Http1Error::GzipDecode("truncated gzip stream"));
                            }
                            if out.capacity().saturating_sub(out.len()) == 0 {
                                if out.len() >= MAX_BODY {
                                    return Err(Http1Error::BodyTooLarge);
                                }
                                try_reserve(out, 32_768)?;
                            }
                        }
                    }
                }
            }

            if offset < input.len() {
                let next_magic = input.get(offset..offset.saturating_add(2));
                if next_magic != Some(&[0x1f, 0x8b]) {
                    return Err(Http1Error::GzipDecode("trailing garbage after gzip stream"));
                }
            }
        }

        Ok(())
    }
}

pub fn decompress_gzip(input: &[u8], out: &mut Vec<u8>) -> Result<(), Http1Error> {
    let mut dec = GzipDecoder::new();
    dec.decompress_into(input, out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeProgress {
    NeedMore,
    Complete { consumed: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BodyLocation {
    None,
    Wire { start: usize, end: usize },
    Chunked,
    Inflated,
}

#[derive(Debug)]
pub struct Http1Decoder {
    read_buf: Vec<u8>,
    chunk_buf: Vec<u8>,
    inflate_buf: Vec<u8>,
    meta: ResponseMeta,
    chunk_decoder: ChunkDecoder,
    gzip_decoder: GzipDecoder,
    head: Option<ResponseHead>,
    body_loc: BodyLocation,
    chunk_cursor: usize,
}

impl Default for Http1Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Http1Decoder {
    pub fn new() -> Self {
        Self {
            read_buf: Vec::with_capacity(DEFAULT_BUF_CAP),
            chunk_buf: Vec::new(),
            inflate_buf: Vec::new(),
            meta: ResponseMeta::default(),
            chunk_decoder: ChunkDecoder::new(),
            gzip_decoder: GzipDecoder::new(),
            head: None,
            body_loc: BodyLocation::None,
            chunk_cursor: 0,
        }
    }

    pub fn reset(&mut self) {
        self.read_buf.clear();
        self.chunk_buf.clear();
        self.inflate_buf.clear();
        self.meta.reset();
        self.chunk_decoder.reset();
        self.head = None;
        self.body_loc = BodyLocation::None;
        self.chunk_cursor = 0;
    }

    pub fn trim(&mut self) {
        trim_vec(&mut self.read_buf);
        trim_vec(&mut self.chunk_buf);
        trim_vec(&mut self.inflate_buf);
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Result<DecodeProgress, Http1Error> {
        let prev_len = self.read_buf.len();
        if !bytes.is_empty() {
            try_reserve(&mut self.read_buf, bytes.len())?;
            self.read_buf.extend_from_slice(bytes);
        }

        if self.head.is_none() {
            if let Some(head) = parse_response_head(&self.read_buf, &mut self.meta)? {
                self.chunk_cursor = head.head_len;
                self.head = Some(head);
            } else {
                return Ok(DecodeProgress::NeedMore);
            }
        }

        let Some(head) = self.head else {
            return Ok(DecodeProgress::NeedMore);
        };

        match head.framing {
            BodyFraming::Length(len) => {
                let end = head
                    .head_len
                    .checked_add(len)
                    .ok_or(Http1Error::BodyTooLarge)?;
                if self.read_buf.len() < end {
                    return Ok(DecodeProgress::NeedMore);
                }
                if head.gzip && len > 0 {
                    let wire_body = self
                        .read_buf
                        .get(head.head_len..end)
                        .ok_or(Http1Error::MalformedResponse("body slice out of bounds"))?;
                    self.gzip_decoder
                        .decompress_into(wire_body, &mut self.inflate_buf)?;
                    self.body_loc = BodyLocation::Inflated;
                } else {
                    self.body_loc = BodyLocation::Wire {
                        start: head.head_len,
                        end,
                    };
                }
                let consumed = end.saturating_sub(prev_len).min(bytes.len());
                Ok(DecodeProgress::Complete { consumed })
            }
            BodyFraming::Chunked => {
                if self.chunk_cursor < self.read_buf.len() {
                    let slice = self
                        .read_buf
                        .get(self.chunk_cursor..)
                        .ok_or(Http1Error::InvalidChunk("chunk cursor out of bounds"))?;
                    let used = self.chunk_decoder.feed(slice, &mut self.chunk_buf)?;
                    self.chunk_cursor = self.chunk_cursor.saturating_add(used);
                }
                if !self.chunk_decoder.is_done() {
                    return Ok(DecodeProgress::NeedMore);
                }
                if head.gzip && !self.chunk_buf.is_empty() {
                    self.gzip_decoder
                        .decompress_into(&self.chunk_buf, &mut self.inflate_buf)?;
                    self.body_loc = BodyLocation::Inflated;
                } else {
                    self.body_loc = BodyLocation::Chunked;
                }
                let consumed = self.chunk_cursor.saturating_sub(prev_len).min(bytes.len());
                Ok(DecodeProgress::Complete { consumed })
            }
            BodyFraming::CloseDelimited => {
                let body_len = self.read_buf.len().saturating_sub(head.head_len);
                if body_len > MAX_BODY {
                    return Err(Http1Error::BodyTooLarge);
                }
                Ok(DecodeProgress::NeedMore)
            }
        }
    }

    pub fn finish_eof(&mut self) -> Result<bool, Http1Error> {
        let Some(head) = self.head else {
            return if self.read_buf.is_empty() {
                Ok(false)
            } else {
                Err(Http1Error::UnexpectedEof)
            };
        };

        match head.framing {
            BodyFraming::CloseDelimited => {
                let end = self.read_buf.len();
                let wire_body =
                    self.read_buf
                        .get(head.head_len..end)
                        .ok_or(Http1Error::MalformedResponse(
                            "close-delimited slice invalid",
                        ))?;
                if head.gzip && !wire_body.is_empty() {
                    self.gzip_decoder
                        .decompress_into(wire_body, &mut self.inflate_buf)?;
                    self.body_loc = BodyLocation::Inflated;
                } else {
                    self.body_loc = BodyLocation::Wire {
                        start: head.head_len,
                        end,
                    };
                }
                Ok(true)
            }
            _ => Err(Http1Error::UnexpectedEof),
        }
    }

    pub fn head(&self) -> Option<ResponseHead> {
        self.head
    }

    pub fn status(&self) -> u16 {
        self.head.map_or(0, |h| h.status)
    }

    pub fn keep_alive(&self) -> bool {
        self.head.is_some_and(|h| h.keep_alive)
    }

    pub fn meta(&self) -> &ResponseMeta {
        &self.meta
    }

    pub fn body(&self) -> &[u8] {
        match self.body_loc {
            BodyLocation::None => &[],
            BodyLocation::Wire { start, end } => self.read_buf.get(start..end).unwrap_or(&[]),
            BodyLocation::Chunked => &self.chunk_buf,
            BodyLocation::Inflated => &self.inflate_buf,
        }
    }

    pub fn take_body(&mut self) -> Vec<u8> {
        match self.body_loc {
            BodyLocation::None => Vec::new(),
            BodyLocation::Wire { start, end } => {
                self.read_buf.get(start..end).unwrap_or(&[]).to_vec()
            }
            BodyLocation::Chunked => std::mem::take(&mut self.chunk_buf),
            BodyLocation::Inflated => std::mem::take(&mut self.inflate_buf),
        }
    }
}

fn trim_vec(buf: &mut Vec<u8>) {
    if buf.capacity() > LARGE_BUF_THRESHOLD {
        buf.clear();
        buf.shrink_to(DEFAULT_BUF_CAP);
    }
}

pub fn decode_response_once(
    wire: &[u8],
) -> Result<(ResponseHead, ResponseMeta, Vec<u8>), Http1Error> {
    let mut dec = Http1Decoder::new();
    match dec.feed(wire)? {
        DecodeProgress::Complete { .. } => {
            let head = dec.head().ok_or(Http1Error::UnexpectedEof)?;
            let meta = dec.meta().clone();
            let body = dec.take_body();
            Ok((head, meta, body))
        }
        DecodeProgress::NeedMore => {
            if dec.finish_eof()? {
                let head = dec.head().ok_or(Http1Error::UnexpectedEof)?;
                let meta = dec.meta().clone();
                let body = dec.take_body();
                Ok((head, meta, body))
            } else {
                Err(Http1Error::UnexpectedEof)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;

    fn gzip_bytes(data: &[u8]) -> Vec<u8> {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(data).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn serialize_request_strips_sdk_headers_and_sets_defaults() {
        let mut buf = Vec::with_capacity(512);
        let req = Http1Request::new(
            "POST",
            "/?Action=DescribeInstances&Version=2016-11-15",
            "ec2.us-east-1.amazonaws.com",
            &[
                ("amz-sdk-invocation-id", "should-be-stripped"),
                ("amz-sdk-request", "attempt=1"),
                ("x-amz-date", "20261214T000000Z"),
                ("content-type", "application/x-www-form-urlencoded"),
            ],
            b"Action=DescribeInstances",
        );

        serialize_request(&req, &mut buf).unwrap();
        let text = std::str::from_utf8(&buf).unwrap();

        assert!(
            text.starts_with("POST /?Action=DescribeInstances&Version=2016-11-15 HTTP/1.1\r\n")
        );
        assert!(text.contains("host: ec2.us-east-1.amazonaws.com\r\n"));
        assert!(text.contains("user-agent: aws-inv/2\r\n"));
        assert!(text.contains("accept-encoding: gzip\r\n"));
        assert!(text.contains("connection: keep-alive\r\n"));
        assert!(text.contains("content-length: 24\r\n"));
        assert!(text.contains("x-amz-date: 20261214T000000Z\r\n"));
        assert!(!text.contains("amz-sdk-invocation-id"));
        assert!(!text.contains("amz-sdk-request"));
        assert!(text.ends_with("\r\n\r\nAction=DescribeInstances"));
    }

    #[test]
    fn decode_chunked_response_split_byte_by_byte() {
        let wire = concat!(
            "HTTP/1.1 200 OK\r\n",
            "Transfer-Encoding: chunked\r\n",
            "x-amz-request-id: req-12345\r\n",
            "\r\n",
            "5;ext=1\r\nhello\r\n",
            "6\r\n world\r\n",
            "0\r\n",
            "X-Trailer: ignored\r\n",
            "\r\n",
        )
        .as_bytes();

        let mut dec = Http1Decoder::new();
        let mut completed = false;
        for byte in wire.chunks(1) {
            if let DecodeProgress::Complete { consumed } = dec.feed(byte).unwrap() {
                assert_eq!(consumed, 1);
                completed = true;
                break;
            }
        }
        assert!(completed);
        assert_eq!(dec.status(), 200);
        assert!(dec.keep_alive());
        assert_eq!(dec.meta().request_id(), Some("req-12345"));
        assert_eq!(dec.body(), b"hello world");
    }

    #[test]
    fn decode_chunked_gzip_into_reusable_buffers() {
        let payload = b"<DescribeInstancesResponse><instanceId>i-0123456789abcdef0</instanceId></DescribeInstancesResponse>";
        let gz = gzip_bytes(payload);

        let split = gz.len() / 2;
        let mut wire = Vec::new();
        wire.extend_from_slice(
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Encoding: gzip\r\nConnection: keep-alive\r\n\r\n",
        );
        wire.extend_from_slice(format!("{:x}\r\n", split).as_bytes());
        wire.extend_from_slice(&gz[..split]);
        wire.extend_from_slice(b"\r\n");
        wire.extend_from_slice(format!("{:x}\r\n", gz.len() - split).as_bytes());
        wire.extend_from_slice(&gz[split..]);
        wire.extend_from_slice(b"\r\n0\r\n\r\n");

        let mut dec = Http1Decoder::new();
        let progress = dec.feed(&wire).unwrap();
        assert_eq!(
            progress,
            DecodeProgress::Complete {
                consumed: wire.len()
            }
        );
        assert_eq!(dec.status(), 200);
        assert!(dec.keep_alive());
        assert_eq!(dec.meta().content_encoding(), Some("gzip"));
        assert_eq!(dec.body(), payload);

        dec.reset();
        let payload2 = br#"{"Reservations":[]}"#;
        let gz2 = gzip_bytes(payload2);
        let mut wire2 = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Encoding: gzip\r\nx-amzn-errortype: ThrottlingException:http://internal\r\nRetry-After: 3\r\n\r\n",
            gz2.len()
        )
        .into_bytes();
        wire2.extend_from_slice(&gz2);

        let progress2 = dec.feed(&wire2).unwrap();
        assert_eq!(
            progress2,
            DecodeProgress::Complete {
                consumed: wire2.len()
            }
        );
        assert_eq!(dec.body(), payload2);
        assert_eq!(dec.meta().error_type(), Some("ThrottlingException"));
        assert_eq!(dec.meta().retry_after(), Some(3));
    }

    #[test]
    fn decode_bodiless_and_connection_close() {
        let wire = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n";
        let (head, _meta, body) = decode_response_once(wire).unwrap();
        assert_eq!(head.status, 204);
        assert!(!head.keep_alive);
        assert!(body.is_empty());
    }

    /// Regression tests for request-head injection and response framing.
    mod hardening {
        #![allow(clippy::unwrap_used, clippy::panic, clippy::let_underscore_must_use)]
        use super::*;

        fn head_err(wire: &[u8]) -> Http1Error {
            let mut meta = ResponseMeta::default();
            match parse_response_head(wire, &mut meta) {
                Err(e) => e,
                Ok(head) => panic!("expected parse error, got {head:?}"),
            }
        }

        fn serialize_err(req: &Http1Request<'_>) -> Http1Error {
            let mut buf = Vec::new();
            match serialize_request(req, &mut buf) {
                Err(e) => e,
                Ok(()) => panic!(
                    "expected serialize error, got {:?}",
                    String::from_utf8_lossy(&buf)
                ),
            }
        }

        #[test]
        fn serialize_rejects_crlf_and_nul_injection() {
            let ok_headers: &[(&str, &str)] = &[("x-amz-date", "20261214T000000Z")];
            let cases: Vec<Http1Request<'_>> = vec![
                Http1Request::new("GET", "/", "h", &[("x-a", "v\r\nx-evil: 1")], b""),
                Http1Request::new("GET", "/", "h", &[("x-a", "v\nx-evil: 1")], b""),
                Http1Request::new("GET", "/", "h", &[("x-a", "v\rx")], b""),
                Http1Request::new("GET", "/", "h", &[("x-a", "v\0x")], b""),
                Http1Request::new("GET", "/", "h", &[("x-a\r\nx-evil", "1")], b""),
                Http1Request::new("GET", "/", "h", &[("x a", "1")], b""),
                Http1Request::new("GET", "/", "h", &[("x:a", "1")], b""),
                Http1Request::new("GET", "/", "h", &[("", "1")], b""),
                Http1Request::new("GET", "/a\r\nx-evil: 1", "h", ok_headers, b""),
                Http1Request::new("GET", "/a b", "h", ok_headers, b""),
                Http1Request::new("GET", "/a\tb", "h", ok_headers, b""),
                Http1Request::new("GET / HTTP/1.1\r\n", "/", "h", ok_headers, b""),
                Http1Request::new("GE T", "/", "h", ok_headers, b""),
                Http1Request::new("", "/", "h", ok_headers, b""),
                Http1Request::new("GET", "/", "h\r\nx-evil: 1", ok_headers, b""),
                Http1Request::new("GET", "/", "h o", ok_headers, b""),
                Http1Request::new("GET", "/", "", ok_headers, b""),
            ];
            for req in &cases {
                assert!(
                    matches!(serialize_err(req), Http1Error::InvalidRequest(_)),
                    "{req:?}"
                );
            }

            // A caller-supplied host header is validated as a value, so the
            // authority argument may be empty when one is present.
            let mut buf = Vec::new();
            let explicit_host = Http1Request::new("GET", "/", "", &[("host", "example.com")], b"");
            serialize_request(&explicit_host, &mut buf).unwrap();
            assert!(buf.starts_with(b"GET / HTTP/1.1\r\n"));

            // Tabs and obs-text are legal inside field values.
            let tabbed = Http1Request::new("GET", "/?a=%20", "h", &[("x-a", "a\tb\u{e9}")], b"");
            serialize_request(&tabbed, &mut buf).unwrap();
        }

        #[test]
        fn rejects_transfer_encoding_with_content_length() {
            let err = head_err(
                b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nTransfer-Encoding: chunked\r\n\r\n",
            );
            assert!(matches!(err, Http1Error::MalformedResponse(_)), "{err:?}");
            let err = head_err(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Length: 5\r\n\r\n",
            );
            assert!(matches!(err, Http1Error::MalformedResponse(_)), "{err:?}");
        }

        #[test]
        fn rejects_transfer_codings_other_than_single_chunked() {
            for te in [
                "gzip, chunked",
                "chunked, gzip",
                "gzip",
                "identity",
                "chunked, chunked",
                "",
            ] {
                let wire = format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: {te}\r\n\r\n");
                let err = head_err(wire.as_bytes());
                assert!(
                    matches!(err, Http1Error::UnsupportedTransferEncoding),
                    "{te:?}: {err:?}"
                );
            }
            let err = head_err(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n",
            );
            assert!(
                matches!(err, Http1Error::UnsupportedTransferEncoding),
                "{err:?}"
            );
            let err = head_err(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: gzip\r\nTransfer-Encoding: chunked\r\n\r\n",
            );
            assert!(
                matches!(err, Http1Error::UnsupportedTransferEncoding),
                "{err:?}"
            );

            let mut meta = ResponseMeta::default();
            let head = parse_response_head(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding:  Chunked \r\n\r\n",
                &mut meta,
            )
            .unwrap()
            .unwrap();
            assert_eq!(head.framing, BodyFraming::Chunked);
        }

        #[test]
        fn content_length_must_be_plain_digits() {
            for cl in ["+5", "-0", "5 5", "0x5", "5,5", "", "5a", "\u{663}"] {
                let wire = format!("HTTP/1.1 200 OK\r\nContent-Length: {cl}\r\n\r\nhello");
                let err = head_err(wire.as_bytes());
                assert!(
                    matches!(err, Http1Error::MalformedResponse(_)),
                    "{cl:?}: {err:?}"
                );
            }
            let err =
                head_err(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 6\r\n\r\nhello");
            assert!(matches!(err, Http1Error::MalformedResponse(_)), "{err:?}");
            let err =
                head_err(b"HTTP/1.1 200 OK\r\nContent-Length: 99999999999999999999999999\r\n\r\n");
            assert!(matches!(err, Http1Error::MalformedResponse(_)), "{err:?}");

            let mut meta = ResponseMeta::default();
            let head = parse_response_head(
                b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nContent-Length: 5\r\n\r\nhello",
                &mut meta,
            )
            .unwrap()
            .unwrap();
            assert_eq!(head.framing, BodyFraming::Length(5));
            let head = parse_response_head(
                b"HTTP/1.1 200 OK\r\nContent-Length: 005\r\n\r\nhello",
                &mut meta,
            )
            .unwrap()
            .unwrap();
            assert_eq!(head.framing, BodyFraming::Length(5));
        }
    }

    #[test]
    fn rejects_invalid_chunk_size() {
        let mut chunk_dec = ChunkDecoder::new();
        let mut out = Vec::new();
        let err = chunk_dec.feed(b"ZZZ\r\n", &mut out).unwrap_err();
        assert!(matches!(err, Http1Error::InvalidChunk(_)));
    }
}
