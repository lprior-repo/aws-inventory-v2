use crate::http1::{self, Http1Error, MAX_BODY};
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::OnceLock;

pub const CLIENT_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

pub const FRAME_HEADER_LEN: usize = 9;

pub const DEFAULT_MAX_FRAME_SIZE: u32 = 16_384;

pub const DEFAULT_HEADER_TABLE_SIZE: usize = 4_096;

pub const DEFAULT_INITIAL_WINDOW_SIZE: u32 = 65_535;

pub const TARGET_RECV_WINDOW: u32 = 1 << 20;

pub const INITIAL_BURST_STREAM_WINDOW: u32 = 4 * 1024 * 1024;

pub const INITIAL_BURST_CONN_WINDOW: u32 = 16 * 1024 * 1024;

const MAX_INITIAL_BURST_HEADER_BLOCK: usize = 256 * 1024;

const INITIAL_SETTINGS_PAYLOAD_LEN: usize = 18;

const WINDOW_UPDATE_PAYLOAD_LEN: usize = 4;

const DEFAULT_MAX_FRAME_SIZE_USIZE: usize = 16_384;

pub const USER_AGENT: &str = "aws-inv/2";

pub const X_AMZ_SECURITY_TOKEN: &str = "x-amz-security-token";

pub const ENV_COMPRESS_SESSION_TOKEN: &str = "INVENTORY_COMPRESS_SESSION_TOKEN";

pub const FLAG_END_STREAM: u8 = 0x01;
pub const FLAG_ACK: u8 = 0x01;
pub const FLAG_END_HEADERS: u8 = 0x04;
pub const FLAG_PADDED: u8 = 0x08;
pub const FLAG_PRIORITY: u8 = 0x20;

const SETTINGS_HEADER_TABLE_SIZE: u16 = 0x01;
const SETTINGS_ENABLE_PUSH: u16 = 0x02;
const SETTINGS_MAX_CONCURRENT_STREAMS: u16 = 0x03;
const SETTINGS_INITIAL_WINDOW_SIZE: u16 = 0x04;
const SETTINGS_MAX_FRAME_SIZE: u16 = 0x05;
const SETTINGS_MAX_HEADER_LIST_SIZE: u16 = 0x06;

const HPACK_ENTRY_OVERHEAD: usize = 32;

pub fn compress_session_token_enabled() -> bool {
    static CACHED: OnceLock<bool> = OnceLock::new();
    *CACHED.get_or_init(|| match std::env::var(ENV_COMPRESS_SESSION_TOKEN) {
        Ok(val) => {
            let v = val.trim();
            !(v.eq_ignore_ascii_case("0")
                || v.eq_ignore_ascii_case("false")
                || v.eq_ignore_ascii_case("no")
                || v.eq_ignore_ascii_case("off"))
        }
        Err(_) => false,
    })
}

fn is_stripped_sdk_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("amz-sdk-invocation-id")
        || name.eq_ignore_ascii_case("amz-sdk-request")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum H2Error {
    FrameTooLarge(u32),
    MalformedFrame(&'static str),
    HpackError(&'static str),
    StreamNotFound(u32),
    StreamClosed(u32),
    MaxConcurrentStreamsReached,
    ConnectionGoAway {
        last_stream_id: u32,
        error_code: u32,
    },
    BodyTooLarge,
    HeaderBlockTooLarge,
    GzipDecode(String),
    FlowControlOverflow,
    OutOfMemory,
}

impl fmt::Display for H2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooLarge(n) => write!(f, "HTTP/2 frame payload too large ({n} bytes)"),
            Self::MalformedFrame(msg) => write!(f, "malformed HTTP/2 frame: {msg}"),
            Self::HpackError(msg) => write!(f, "HPACK error: {msg}"),
            Self::StreamNotFound(id) => write!(f, "HTTP/2 stream {id} not found"),
            Self::StreamClosed(id) => write!(f, "HTTP/2 stream {id} already closed"),
            Self::MaxConcurrentStreamsReached => {
                write!(f, "HTTP/2 max concurrent streams limit reached")
            }
            Self::ConnectionGoAway {
                last_stream_id,
                error_code,
            } => write!(
                f,
                "HTTP/2 connection received GOAWAY (last_stream_id={last_stream_id}, error_code={error_code})"
            ),
            Self::BodyTooLarge => write!(f, "HTTP/2 response body exceeds {MAX_BODY} bytes"),
            Self::HeaderBlockTooLarge => write!(f, "HTTP/2 header block exceeds configured limit"),
            Self::GzipDecode(msg) => write!(f, "HTTP/2 gzip decode error: {msg}"),
            Self::FlowControlOverflow => write!(f, "HTTP/2 flow-control window overflow"),
            Self::OutOfMemory => write!(f, "HTTP/2 buffer allocation failed"),
        }
    }
}

impl std::error::Error for H2Error {}

impl From<Http1Error> for H2Error {
    fn from(err: Http1Error) -> Self {
        Self::GzipDecode(err.to_string())
    }
}

fn try_reserve(buf: &mut Vec<u8>, extra: usize) -> Result<(), H2Error> {
    buf.try_reserve(extra).map_err(|_| H2Error::OutOfMemory)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameType {
    Data,
    Headers,
    Priority,
    RstStream,
    Settings,
    PushPromise,
    Ping,
    GoAway,
    WindowUpdate,
    Continuation,
    Unknown(u8),
}

impl FrameType {
    pub fn from_u8(b: u8) -> Self {
        match b {
            0x00 => Self::Data,
            0x01 => Self::Headers,
            0x02 => Self::Priority,
            0x03 => Self::RstStream,
            0x04 => Self::Settings,
            0x05 => Self::PushPromise,
            0x06 => Self::Ping,
            0x07 => Self::GoAway,
            0x08 => Self::WindowUpdate,
            0x09 => Self::Continuation,
            other => Self::Unknown(other),
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Data => 0x00,
            Self::Headers => 0x01,
            Self::Priority => 0x02,
            Self::RstStream => 0x03,
            Self::Settings => 0x04,
            Self::PushPromise => 0x05,
            Self::Ping => 0x06,
            Self::GoAway => 0x07,
            Self::WindowUpdate => 0x08,
            Self::Continuation => 0x09,
            Self::Unknown(b) => b,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameHeader {
    pub length: u32,
    pub frame_type: FrameType,
    pub flags: u8,
    pub stream_id: u32,
}

impl FrameHeader {
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), H2Error> {
        if self.length > 0x00FF_FFFF {
            return Err(H2Error::FrameTooLarge(self.length));
        }
        try_reserve(out, FRAME_HEADER_LEN)?;
        let len_bytes = self.length.to_be_bytes();
        out.push(len_bytes[1]);
        out.push(len_bytes[2]);
        out.push(len_bytes[3]);
        out.push(self.frame_type.to_u8());
        out.push(self.flags);
        let sid = (self.stream_id & 0x7FFF_FFFF).to_be_bytes();
        out.extend_from_slice(&sid);
        Ok(())
    }

    pub fn decode(buf: &[u8]) -> Option<Self> {
        let h = buf.get(..FRAME_HEADER_LEN)?;
        let length = u32::from_be_bytes([0, h[0], h[1], h[2]]);
        let frame_type = FrameType::from_u8(h[3]);
        let flags = h[4];
        let stream_id = u32::from_be_bytes([h[5], h[6], h[7], h[8]]) & 0x7FFF_FFFF;
        Some(Self {
            length,
            frame_type,
            flags,
            stream_id,
        })
    }
}

pub fn encode_frame(
    frame_type: FrameType,
    flags: u8,
    stream_id: u32,
    payload: &[u8],
    out: &mut Vec<u8>,
) -> Result<(), H2Error> {
    let length = u32::try_from(payload.len()).map_err(|_| H2Error::FrameTooLarge(u32::MAX))?;
    let hdr = FrameHeader {
        length,
        frame_type,
        flags,
        stream_id,
    };
    hdr.encode(out)?;
    try_reserve(out, payload.len())?;
    out.extend_from_slice(payload);
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct H2Settings {
    pub header_table_size: u32,
    pub enable_push: bool,
    pub max_concurrent_streams: u32,
    pub initial_window_size: u32,
    pub max_frame_size: u32,
    pub max_header_list_size: u32,
}

impl Default for H2Settings {
    fn default() -> Self {
        Self {
            header_table_size: DEFAULT_HEADER_TABLE_SIZE as u32,
            enable_push: false,
            max_concurrent_streams: 100,
            initial_window_size: DEFAULT_INITIAL_WINDOW_SIZE,
            max_frame_size: DEFAULT_MAX_FRAME_SIZE,
            max_header_list_size: 64 << 10,
        }
    }
}

const STATIC_TABLE: [(&str, &str); 61] = [
    (":authority", ""),
    (":method", "GET"),
    (":method", "POST"),
    (":path", "/"),
    (":path", "/index.html"),
    (":scheme", "http"),
    (":scheme", "https"),
    (":status", "200"),
    (":status", "204"),
    (":status", "206"),
    (":status", "304"),
    (":status", "400"),
    (":status", "404"),
    (":status", "500"),
    ("accept-charset", ""),
    ("accept-encoding", "gzip, deflate"),
    ("accept-language", ""),
    ("accept-ranges", ""),
    ("accept", ""),
    ("access-control-allow-origin", ""),
    ("age", ""),
    ("allow", ""),
    ("authorization", ""),
    ("cache-control", ""),
    ("content-disposition", ""),
    ("content-encoding", ""),
    ("content-language", ""),
    ("content-length", ""),
    ("content-location", ""),
    ("content-range", ""),
    ("content-type", ""),
    ("cookie", ""),
    ("date", ""),
    ("etag", ""),
    ("expect", ""),
    ("expires", ""),
    ("from", ""),
    ("host", ""),
    ("if-match", ""),
    ("if-modified-since", ""),
    ("if-none-match", ""),
    ("if-range", ""),
    ("if-unmodified-since", ""),
    ("last-modified", ""),
    ("link", ""),
    ("location", ""),
    ("max-forwards", ""),
    ("proxy-authenticate", ""),
    ("proxy-authorization", ""),
    ("range", ""),
    ("referer", ""),
    ("refresh", ""),
    ("retry-after", ""),
    ("server", ""),
    ("set-cookie", ""),
    ("strict-transport-security", ""),
    ("transfer-encoding", ""),
    ("user-agent", ""),
    ("vary", ""),
    ("via", ""),
    ("www-authenticate", ""),
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct DynamicEntry {
    name: String,
    value: String,
}

impl DynamicEntry {
    fn size(&self) -> usize {
        self.name
            .len()
            .saturating_add(self.value.len())
            .saturating_add(HPACK_ENTRY_OVERHEAD)
    }
}

#[derive(Debug, Clone)]
struct DynamicTable {
    entries: VecDeque<DynamicEntry>,
    size: usize,
    max_size: usize,
}

impl DynamicTable {
    fn new(max_size: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            size: 0,
            max_size,
        }
    }

    fn len(&self) -> usize {
        self.entries.len()
    }

    fn set_max_size(&mut self, new_max: usize) {
        self.max_size = new_max;
        self.evict_to_fit(0);
    }

    fn evict_to_fit(&mut self, incoming_size: usize) {
        while self.size.saturating_add(incoming_size) > self.max_size {
            if let Some(evicted) = self.entries.pop_back() {
                self.size = self.size.saturating_sub(evicted.size());
            } else {
                break;
            }
        }
    }

    fn insert(&mut self, name: String, value: String) {
        let entry = DynamicEntry { name, value };
        let entry_size = entry.size();
        if entry_size > self.max_size {
            self.entries.clear();
            self.size = 0;
            return;
        }
        self.evict_to_fit(entry_size);
        self.size = self.size.saturating_add(entry_size);
        self.entries.push_front(entry);
    }

    fn find_exact(&self, name: &str, value: &str) -> Option<usize> {
        for (idx, entry) in self.entries.iter().enumerate() {
            if entry.name == name && entry.value == value {
                return Some(STATIC_TABLE.len().saturating_add(1).saturating_add(idx));
            }
        }
        None
    }

    fn find_name(&self, name: &str) -> Option<usize> {
        for (idx, entry) in self.entries.iter().enumerate() {
            if entry.name == name {
                return Some(STATIC_TABLE.len().saturating_add(1).saturating_add(idx));
            }
        }
        None
    }

    fn get(&self, index_1based: usize) -> Option<(&str, &str)> {
        if index_1based == 0 {
            return None;
        }
        if index_1based <= STATIC_TABLE.len() {
            return STATIC_TABLE.get(index_1based.saturating_sub(1)).copied();
        }
        let dyn_idx = index_1based.saturating_sub(STATIC_TABLE.len().saturating_add(1));
        self.entries
            .get(dyn_idx)
            .map(|e| (e.name.as_str(), e.value.as_str()))
    }
}

fn find_static_exact(name: &str, value: &str) -> Option<usize> {
    for (idx, &(k, v)) in STATIC_TABLE.iter().enumerate() {
        if k == name && v == value {
            return Some(idx.saturating_add(1));
        }
    }
    None
}

fn find_static_name(name: &str) -> Option<usize> {
    for (idx, &(k, _)) in STATIC_TABLE.iter().enumerate() {
        if k == name {
            return Some(idx.saturating_add(1));
        }
    }
    None
}

fn encode_hpack_int(
    prefix_bits: u8,
    prefix_mask: u8,
    value: usize,
    out: &mut Vec<u8>,
) -> Result<(), H2Error> {
    let max_prefix = (1usize << prefix_bits).saturating_sub(1);
    if value < max_prefix {
        out.push(prefix_mask | (value as u8));
        return Ok(());
    }
    out.push(prefix_mask | (max_prefix as u8));
    let mut rem = value.saturating_sub(max_prefix);
    while rem >= 128 {
        out.push(((rem & 0x7F) as u8) | 0x80);
        rem >>= 7;
    }
    out.push(rem as u8);
    Ok(())
}

fn decode_hpack_int(buf: &[u8], prefix_bits: u8) -> Result<(usize, usize), H2Error> {
    let Some(&first) = buf.first() else {
        return Err(H2Error::HpackError("unexpected EOF decoding integer"));
    };
    let max_prefix = (1usize << prefix_bits).saturating_sub(1);
    let initial = usize::from(first) & max_prefix;
    if initial < max_prefix {
        return Ok((initial, 1));
    }

    let mut value = initial;
    let mut shift = 0u32;
    let mut pos = 1usize;
    loop {
        let Some(&b) = buf.get(pos) else {
            return Err(H2Error::HpackError("truncated multi-byte HPACK integer"));
        };
        pos = pos.saturating_add(1);
        if shift >= 28 {
            return Err(H2Error::HpackError("HPACK integer overflow"));
        }
        let chunk = usize::from(b & 0x7F)
            .checked_shl(shift)
            .ok_or(H2Error::HpackError("HPACK integer shift overflow"))?;
        value = value
            .checked_add(chunk)
            .ok_or(H2Error::HpackError("HPACK integer add overflow"))?;
        if (b & 0x80) == 0 {
            return Ok((value, pos));
        }
        shift = shift.saturating_add(7);
    }
}

fn encode_hpack_str(s: &[u8], out: &mut Vec<u8>) -> Result<(), H2Error> {
    encode_hpack_int(7, 0x00, s.len(), out)?;
    try_reserve(out, s.len())?;
    out.extend_from_slice(s);
    Ok(())
}

fn decode_hpack_str(buf: &[u8]) -> Result<(String, usize), H2Error> {
    let Some(&first) = buf.first() else {
        return Err(H2Error::HpackError("unexpected EOF decoding string"));
    };
    let huffman = (first & 0x80) != 0;
    let (len, prefix_len) = decode_hpack_int(buf, 7)?;
    let end = prefix_len
        .checked_add(len)
        .ok_or(H2Error::HpackError("HPACK string length overflow"))?;
    let raw = buf
        .get(prefix_len..end)
        .ok_or(H2Error::HpackError("truncated HPACK string"))?;
    let bytes = if huffman {
        decode_huffman(raw)?
    } else {
        raw.to_vec()
    };
    let text =
        String::from_utf8(bytes).map_err(|_| H2Error::HpackError("non-UTF-8 HPACK header"))?;
    Ok((text, end))
}

#[derive(Debug, Clone)]
pub struct HpackEncoder {
    dynamic: DynamicTable,
    compress_session_token: bool,
    pending_table_size_update: Option<usize>,
}

impl HpackEncoder {
    pub fn new(max_table_size: usize) -> Self {
        Self::with_compress_session_token(max_table_size, compress_session_token_enabled())
    }

    pub fn with_compress_session_token(
        max_table_size: usize,
        compress_session_token: bool,
    ) -> Self {
        Self {
            dynamic: DynamicTable::new(max_table_size),
            compress_session_token,
            pending_table_size_update: None,
        }
    }

    pub fn compress_session_token(&self) -> bool {
        self.compress_session_token
    }

    pub fn dynamic_table_len(&self) -> usize {
        self.dynamic.len()
    }

    pub fn set_max_table_size(&mut self, new_size: usize) {
        self.dynamic.set_max_size(new_size);
        self.pending_table_size_update = Some(new_size);
    }

    pub fn encode_request_headers(
        &mut self,
        method: &str,
        scheme: &str,
        authority: &str,
        path: &str,
        headers: &[(&str, &str)],
        out: &mut Vec<u8>,
    ) -> Result<(), H2Error> {
        self.flush_pending_table_update(out)?;

        let effective_path = if path.is_empty() { "/" } else { path };
        self.encode_single(":method", method, false, out)?;
        self.encode_single(":scheme", scheme, false, out)?;
        self.encode_single(":authority", authority, true, out)?;
        self.encode_single(":path", effective_path, false, out)?;
        self.encode_single("user-agent", USER_AGENT, true, out)?;

        let mut has_accept_encoding = false;
        for &(raw_name, value) in headers {
            if is_stripped_sdk_header(raw_name)
                || raw_name.eq_ignore_ascii_case("user-agent")
                || raw_name.eq_ignore_ascii_case("host")
                || raw_name.eq_ignore_ascii_case("connection")
                || raw_name.eq_ignore_ascii_case("transfer-encoding")
                || raw_name.starts_with(':')
            {
                continue;
            }
            if raw_name.eq_ignore_ascii_case("accept-encoding") {
                has_accept_encoding = true;
            }
            let lower = raw_name.to_ascii_lowercase();
            self.encode_regular(&lower, value, out)?;
        }

        if !has_accept_encoding {
            self.encode_single("accept-encoding", "gzip", true, out)?;
        }

        Ok(())
    }

    pub fn encode_headers(
        &mut self,
        headers: &[(&str, &str)],
        out: &mut Vec<u8>,
    ) -> Result<(), H2Error> {
        self.flush_pending_table_update(out)?;
        for &(raw_name, value) in headers {
            if is_stripped_sdk_header(raw_name) {
                continue;
            }
            let lower = raw_name.to_ascii_lowercase();
            if lower == "user-agent" {
                self.encode_single("user-agent", USER_AGENT, true, out)?;
            } else {
                self.encode_regular(&lower, value, out)?;
            }
        }
        Ok(())
    }

    fn flush_pending_table_update(&mut self, out: &mut Vec<u8>) -> Result<(), H2Error> {
        if let Some(new_size) = self.pending_table_size_update.take() {
            encode_hpack_int(5, 0x20, new_size, out)?;
        }
        Ok(())
    }

    fn encode_regular(
        &mut self,
        name: &str,
        value: &str,
        out: &mut Vec<u8>,
    ) -> Result<(), H2Error> {
        if name == X_AMZ_SECURITY_TOKEN {
            if self.compress_session_token {
                return self.encode_indexed_or_insert(name, value, out);
            }
            return self.encode_never_indexed(name, value, out);
        }

        if name == "authorization" || name == "cookie" {
            return self.encode_never_indexed(name, value, out);
        }

        let should_index = matches!(
            name,
            "user-agent" | "accept-encoding" | "content-type" | "x-amz-target" | ":authority"
        );
        self.encode_single(name, value, should_index, out)
    }

    fn encode_indexed_or_insert(
        &mut self,
        name: &str,
        value: &str,
        out: &mut Vec<u8>,
    ) -> Result<(), H2Error> {
        if let Some(idx) = self.dynamic.find_exact(name, value) {
            return encode_hpack_int(7, 0x80, idx, out);
        }
        if let Some(name_idx) = self
            .dynamic
            .find_name(name)
            .or_else(|| find_static_name(name))
        {
            encode_hpack_int(6, 0x40, name_idx, out)?;
            encode_hpack_str(value.as_bytes(), out)?;
        } else {
            out.push(0x40);
            encode_hpack_str(name.as_bytes(), out)?;
            encode_hpack_str(value.as_bytes(), out)?;
        }
        self.dynamic.insert(name.to_owned(), value.to_owned());
        Ok(())
    }

    fn encode_never_indexed(
        &self,
        name: &str,
        value: &str,
        out: &mut Vec<u8>,
    ) -> Result<(), H2Error> {
        if let Some(name_idx) = find_static_name(name).or_else(|| self.dynamic.find_name(name)) {
            encode_hpack_int(4, 0x10, name_idx, out)?;
        } else {
            out.push(0x10);
            encode_hpack_str(name.as_bytes(), out)?;
        }
        encode_hpack_str(value.as_bytes(), out)
    }

    fn encode_single(
        &mut self,
        name: &str,
        value: &str,
        allow_index: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), H2Error> {
        if let Some(idx) = find_static_exact(name, value) {
            return encode_hpack_int(7, 0x80, idx, out);
        }
        if let Some(idx) = self.dynamic.find_exact(name, value) {
            return encode_hpack_int(7, 0x80, idx, out);
        }
        if allow_index {
            return self.encode_indexed_or_insert(name, value, out);
        }
        if let Some(name_idx) = find_static_name(name).or_else(|| self.dynamic.find_name(name)) {
            encode_hpack_int(4, 0x00, name_idx, out)?;
        } else {
            out.push(0x00);
            encode_hpack_str(name.as_bytes(), out)?;
        }
        encode_hpack_str(value.as_bytes(), out)
    }
}

#[derive(Debug, Clone)]
pub struct HpackDecoder {
    dynamic: DynamicTable,
    max_allowed_table_size: usize,
}

impl HpackDecoder {
    pub fn new(max_table_size: usize) -> Self {
        Self {
            dynamic: DynamicTable::new(max_table_size),
            max_allowed_table_size: max_table_size,
        }
    }

    pub fn dynamic_table_len(&self) -> usize {
        self.dynamic.len()
    }

    pub fn set_max_table_size(&mut self, max_size: usize) {
        self.max_allowed_table_size = max_size;
        self.dynamic.set_max_size(max_size);
    }

    pub fn decode_block(&mut self, block: &[u8]) -> Result<Vec<(String, String)>, H2Error> {
        let mut headers = Vec::new();
        let mut pos = 0usize;

        while pos < block.len() {
            let slice = block
                .get(pos..)
                .ok_or(H2Error::HpackError("block cursor out of bounds"))?;
            let Some(&first) = slice.first() else {
                break;
            };

            if (first & 0x80) != 0 {
                let (idx, used) = decode_hpack_int(slice, 7)?;
                let (k, v) = self
                    .dynamic
                    .get(idx)
                    .ok_or(H2Error::HpackError("invalid indexed header reference"))?;
                headers.push((k.to_owned(), v.to_owned()));
                pos = pos.saturating_add(used);
            } else if (first & 0xC0) == 0x40 {
                let (name, value, used) = self.decode_literal(slice, 6)?;
                self.dynamic.insert(name.clone(), value.clone());
                headers.push((name, value));
                pos = pos.saturating_add(used);
            } else if (first & 0xE0) == 0x20 {
                let (new_size, used) = decode_hpack_int(slice, 5)?;
                if new_size > self.max_allowed_table_size {
                    return Err(H2Error::HpackError(
                        "dynamic table size update exceeds SETTINGS_HEADER_TABLE_SIZE",
                    ));
                }
                self.dynamic.set_max_size(new_size);
                pos = pos.saturating_add(used);
            } else {
                let (name, value, used) = self.decode_literal(slice, 4)?;
                headers.push((name, value));
                pos = pos.saturating_add(used);
            }
        }

        Ok(headers)
    }

    fn decode_literal(
        &self,
        slice: &[u8],
        prefix_bits: u8,
    ) -> Result<(String, String, usize), H2Error> {
        let (name_idx, mut pos) = decode_hpack_int(slice, prefix_bits)?;
        let name = if name_idx == 0 {
            let rem = slice
                .get(pos..)
                .ok_or(H2Error::HpackError("missing literal header name"))?;
            let (n, used) = decode_hpack_str(rem)?;
            pos = pos.saturating_add(used);
            n
        } else {
            let (n, _) = self
                .dynamic
                .get(name_idx)
                .ok_or(H2Error::HpackError("invalid literal header name index"))?;
            n.to_owned()
        };

        let rem = slice
            .get(pos..)
            .ok_or(H2Error::HpackError("missing literal header value"))?;
        let (value, used) = decode_hpack_str(rem)?;
        pos = pos.saturating_add(used);
        Ok((name, value, pos))
    }
}

const HUFFMAN_CODES: [(u32, u8); 256] = [
    (0x1ff8, 13),
    (0x7fffd8, 23),
    (0xfffffe2, 28),
    (0xfffffe3, 28),
    (0xfffffe4, 28),
    (0xfffffe5, 28),
    (0xfffffe6, 28),
    (0xfffffe7, 28),
    (0xfffffe8, 28),
    (0xffffea, 24),
    (0x3ffffffc, 30),
    (0xfffffe9, 28),
    (0xfffffea, 28),
    (0x3ffffffd, 30),
    (0xfffffeb, 28),
    (0xfffffec, 28),
    (0xfffffed, 28),
    (0xfffffee, 28),
    (0xfffffef, 28),
    (0xffffff0, 28),
    (0xffffff1, 28),
    (0xffffff2, 28),
    (0x3ffffffe, 30),
    (0xffffff3, 28),
    (0xffffff4, 28),
    (0xffffff5, 28),
    (0xffffff6, 28),
    (0xffffff7, 28),
    (0xffffff8, 28),
    (0xffffff9, 28),
    (0xffffffa, 28),
    (0xffffffb, 28),
    (0x14, 6),
    (0x3f8, 10),
    (0x3f9, 10),
    (0xffa, 12),
    (0x1ff9, 13),
    (0x15, 6),
    (0xf8, 8),
    (0x7fa, 11),
    (0x3fa, 10),
    (0x3fb, 10),
    (0xf9, 8),
    (0x7fb, 11),
    (0xfa, 8),
    (0x16, 6),
    (0x17, 6),
    (0x18, 6),
    (0x0, 5),
    (0x1, 5),
    (0x2, 5),
    (0x19, 6),
    (0x1a, 6),
    (0x1b, 6),
    (0x1c, 6),
    (0x1d, 6),
    (0x1e, 6),
    (0x1f, 6),
    (0x5c, 7),
    (0xfb, 8),
    (0x7ffc, 15),
    (0x20, 6),
    (0xffb, 12),
    (0x3fc, 10),
    (0x1ffa, 13),
    (0x21, 6),
    (0x5d, 7),
    (0x5e, 7),
    (0x5f, 7),
    (0x60, 7),
    (0x61, 7),
    (0x62, 7),
    (0x63, 7),
    (0x64, 7),
    (0x65, 7),
    (0x66, 7),
    (0x67, 7),
    (0x68, 7),
    (0x69, 7),
    (0x6a, 7),
    (0x6b, 7),
    (0x6c, 7),
    (0x6d, 7),
    (0x6e, 7),
    (0x6f, 7),
    (0x70, 7),
    (0x71, 7),
    (0x72, 7),
    (0xfc, 8),
    (0x73, 7),
    (0xfd, 8),
    (0x1ffb, 13),
    (0x7fff0, 19),
    (0x1ffc, 13),
    (0x3ffc, 14),
    (0x22, 6),
    (0x7ffd, 15),
    (0x3, 5),
    (0x23, 6),
    (0x4, 5),
    (0x24, 6),
    (0x5, 5),
    (0x25, 6),
    (0x26, 6),
    (0x27, 6),
    (0x6, 5),
    (0x74, 7),
    (0x75, 7),
    (0x28, 6),
    (0x29, 6),
    (0x2a, 6),
    (0x7, 5),
    (0x2b, 6),
    (0x76, 7),
    (0x2c, 6),
    (0x8, 5),
    (0x9, 5),
    (0x2d, 6),
    (0x77, 7),
    (0x78, 7),
    (0x79, 7),
    (0x7a, 7),
    (0x7b, 7),
    (0x7ffe, 15),
    (0x7fc, 11),
    (0x3ffd, 14),
    (0x1ffd, 13),
    (0xffffffc, 28),
    (0xfffe6, 20),
    (0x3fffd2, 22),
    (0xfffe7, 20),
    (0xfffe8, 20),
    (0x3fffd3, 22),
    (0x3fffd4, 22),
    (0x3fffd5, 22),
    (0x7fffd9, 23),
    (0x3fffd6, 22),
    (0x7fffda, 23),
    (0x7fffdb, 23),
    (0x7fffdc, 23),
    (0x7fffdd, 23),
    (0x7fffde, 23),
    (0xffffeb, 24),
    (0x7fffdf, 23),
    (0xffffec, 24),
    (0xffffed, 24),
    (0x3fffd7, 22),
    (0x7fffe0, 23),
    (0xffffee, 24),
    (0x7fffe1, 23),
    (0x7fffe2, 23),
    (0x7fffe3, 23),
    (0x7fffe4, 23),
    (0x1fffdc, 21),
    (0x3fffd8, 22),
    (0x7fffe5, 23),
    (0x3fffd9, 22),
    (0x7fffe6, 23),
    (0x7fffe7, 23),
    (0xffffef, 24),
    (0x3fffda, 22),
    (0x1fffdd, 21),
    (0xfffe9, 20),
    (0x3fffdb, 22),
    (0x3fffdc, 22),
    (0x7fffe8, 23),
    (0x7fffe9, 23),
    (0x1fffde, 21),
    (0x7fffea, 23),
    (0x3fffdd, 22),
    (0x3fffde, 22),
    (0xfffff0, 24),
    (0x1fffdf, 21),
    (0x3fffdf, 22),
    (0x7fffeb, 23),
    (0x7fffec, 23),
    (0x1fffe0, 21),
    (0x1fffe1, 21),
    (0x3fffe0, 22),
    (0x1fffe2, 21),
    (0x7fffed, 23),
    (0x3fffe1, 22),
    (0x7fffee, 23),
    (0x7fffef, 23),
    (0xfffea, 20),
    (0x3fffe2, 22),
    (0x3fffe3, 22),
    (0x3fffe4, 22),
    (0x7ffff0, 23),
    (0x3fffe5, 22),
    (0x3fffe6, 22),
    (0x7ffff1, 23),
    (0x3ffffe0, 26),
    (0x3ffffe1, 26),
    (0xfffeb, 20),
    (0x7fff1, 19),
    (0x3fffe7, 22),
    (0x7ffff2, 23),
    (0x3fffe8, 22),
    (0x1ffffec, 25),
    (0x3ffffe2, 26),
    (0x3ffffe3, 26),
    (0x3ffffe4, 26),
    (0x7ffffde, 27),
    (0x7ffffdf, 27),
    (0x3ffffe5, 26),
    (0xfffff1, 24),
    (0x1ffffed, 25),
    (0x7fff2, 19),
    (0x1fffe3, 21),
    (0x3ffffe6, 26),
    (0x7ffffe0, 27),
    (0x7ffffe1, 27),
    (0x3ffffe7, 26),
    (0x7ffffe2, 27),
    (0xfffff2, 24),
    (0x1fffe4, 21),
    (0x1fffe5, 21),
    (0x3ffffe8, 26),
    (0x3ffffe9, 26),
    (0xffffffd, 28),
    (0x7ffffe3, 27),
    (0x7ffffe4, 27),
    (0x7ffffe5, 27),
    (0xfffec, 20),
    (0xfffff3, 24),
    (0xfffed, 20),
    (0x1fffe6, 21),
    (0x3fffe9, 22),
    (0x1fffe7, 21),
    (0x1fffe8, 21),
    (0x7ffff3, 23),
    (0x3fffea, 22),
    (0x3fffeb, 22),
    (0x1ffffee, 25),
    (0x1ffffef, 25),
    (0xfffff4, 24),
    (0xfffff5, 24),
    (0x3ffffea, 26),
    (0x7ffff4, 23),
    (0x3ffffeb, 26),
    (0x7ffffe6, 27),
    (0x3ffffec, 26),
    (0x3ffffed, 26),
    (0x7ffffe7, 27),
    (0x7ffffe8, 27),
    (0x7ffffe9, 27),
    (0x7ffffea, 27),
    (0x7ffffeb, 27),
    (0xffffffe, 28),
    (0x7ffffec, 27),
    (0x7ffffed, 27),
    (0x7ffffee, 27),
    (0x7ffffef, 27),
    (0x7fffff0, 27),
    (0x3ffffee, 26),
];

#[derive(Debug, Clone, Copy, Default)]
struct HuffNode {
    left: u16,
    right: u16,
    symbol: Option<u8>,
}

fn huffman_trie() -> &'static [HuffNode] {
    static TRIE: OnceLock<Vec<HuffNode>> = OnceLock::new();
    TRIE.get_or_init(|| {
        let mut nodes = vec![HuffNode::default()];
        for (sym, &(code, bits)) in HUFFMAN_CODES.iter().enumerate() {
            let mut cur = 0usize;
            for shift in (0..bits).rev() {
                let bit = (code >> shift) & 1;
                let next_idx = if bit == 0 {
                    nodes[cur].left
                } else {
                    nodes[cur].right
                };
                if next_idx == 0 {
                    let new_idx = nodes.len() as u16;
                    nodes.push(HuffNode::default());
                    if bit == 0 {
                        nodes[cur].left = new_idx;
                    } else {
                        nodes[cur].right = new_idx;
                    }
                    cur = usize::from(new_idx);
                } else {
                    cur = usize::from(next_idx);
                }
            }
            nodes[cur].symbol = Some(sym as u8);
        }
        nodes
    })
}

fn decode_huffman(input: &[u8]) -> Result<Vec<u8>, H2Error> {
    let trie = huffman_trie();
    let mut out = Vec::with_capacity(input.len());
    let mut cur = 0usize;
    let mut bits_since_symbol = 0u8;
    let mut trailing_ones = true;

    for &byte in input {
        for shift in (0..8u8).rev() {
            let bit = (byte >> shift) & 1;
            if bit == 0 {
                trailing_ones = false;
            }
            let node = trie
                .get(cur)
                .ok_or(H2Error::HpackError("invalid huffman trie node"))?;
            let next = if bit == 0 { node.left } else { node.right };
            if next == 0 {
                return Err(H2Error::HpackError("invalid huffman code sequence"));
            }
            cur = usize::from(next);
            bits_since_symbol = bits_since_symbol.saturating_add(1);
            let next_node = trie
                .get(cur)
                .ok_or(H2Error::HpackError("invalid huffman trie node"))?;
            if let Some(sym) = next_node.symbol {
                out.push(sym);
                cur = 0;
                bits_since_symbol = 0;
                trailing_ones = true;
            }
        }
    }

    if cur != 0 && (bits_since_symbol > 7 || !trailing_ones) {
        return Err(H2Error::HpackError("invalid huffman EOS padding"));
    }

    Ok(out)
}

fn build_initial_settings_payload(
    initial_window_size: u32,
    header_table_size: u32,
) -> [u8; INITIAL_SETTINGS_PAYLOAD_LEN] {
    let [ep0, ep1] = SETTINGS_ENABLE_PUSH.to_be_bytes();
    let [iw0, iw1] = SETTINGS_INITIAL_WINDOW_SIZE.to_be_bytes();
    let [iwv0, iwv1, iwv2, iwv3] = initial_window_size.to_be_bytes();
    let [ht0, ht1] = SETTINGS_HEADER_TABLE_SIZE.to_be_bytes();
    let [htv0, htv1, htv2, htv3] = header_table_size.to_be_bytes();
    [
        ep0, ep1, 0, 0, 0, 0, iw0, iw1, iwv0, iwv1, iwv2, iwv3, ht0, ht1, htv0, htv1, htv2, htv3,
    ]
}

fn frame_count_for_len(
    payload_len: usize,
    max_frame: usize,
    emit_when_empty: bool,
) -> Result<usize, H2Error> {
    if max_frame == 0 {
        return Err(H2Error::MalformedFrame("max_frame_size must be non-zero"));
    }
    if payload_len == 0 {
        return Ok(usize::from(emit_when_empty));
    }
    let full = payload_len
        .checked_div(max_frame)
        .ok_or(H2Error::BodyTooLarge)?;
    let rem = payload_len
        .checked_rem(max_frame)
        .ok_or(H2Error::BodyTooLarge)?;
    if rem > 0 {
        full.checked_add(1).ok_or(H2Error::BodyTooLarge)
    } else {
        Ok(full)
    }
}

fn wire_bytes_for_payload(
    payload_len: usize,
    max_frame: usize,
    emit_when_empty: bool,
) -> Result<usize, H2Error> {
    let frames = frame_count_for_len(payload_len, max_frame, emit_when_empty)?;
    let header_bytes = frames
        .checked_mul(FRAME_HEADER_LEN)
        .ok_or(H2Error::OutOfMemory)?;
    header_bytes
        .checked_add(payload_len)
        .ok_or(H2Error::OutOfMemory)
}

fn initial_burst_wire_len(
    include_preface: bool,
    header_len: usize,
    body_len: usize,
    max_frame: usize,
) -> Result<usize, H2Error> {
    let preface_wire = if include_preface {
        CLIENT_PREFACE
            .len()
            .checked_add(FRAME_HEADER_LEN)
            .and_then(|n| n.checked_add(INITIAL_SETTINGS_PAYLOAD_LEN))
            .and_then(|n| n.checked_add(FRAME_HEADER_LEN))
            .and_then(|n| n.checked_add(WINDOW_UPDATE_PAYLOAD_LEN))
            .ok_or(H2Error::OutOfMemory)?
    } else {
        0
    };
    let header_wire = wire_bytes_for_payload(header_len, max_frame, true)?;
    let data_wire = wire_bytes_for_payload(body_len, max_frame, false)?;
    preface_wire
        .checked_add(header_wire)
        .and_then(|n| n.checked_add(data_wire))
        .ok_or(H2Error::OutOfMemory)
}

fn encode_header_frames_into(
    stream_id: u32,
    header_block: &[u8],
    max_frame: usize,
    has_body: bool,
    out: &mut Vec<u8>,
) -> Result<(), H2Error> {
    if header_block.is_empty() {
        let flags = if has_body {
            FLAG_END_HEADERS
        } else {
            FLAG_END_HEADERS | FLAG_END_STREAM
        };
        return encode_frame(FrameType::Headers, flags, stream_id, &[], out);
    }
    let total_chunks = frame_count_for_len(header_block.len(), max_frame, true)?;
    for (idx, chunk) in header_block.chunks(max_frame).enumerate() {
        let is_first = idx == 0;
        let is_last = idx.checked_add(1) == Some(total_chunks);
        let mut flags = 0u8;
        if is_last {
            flags |= FLAG_END_HEADERS;
        }
        if is_first && !has_body {
            flags |= FLAG_END_STREAM;
        }
        let ftype = if is_first {
            FrameType::Headers
        } else {
            FrameType::Continuation
        };
        encode_frame(ftype, flags, stream_id, chunk, out)?;
    }
    Ok(())
}

fn encode_data_frames_into(
    stream_id: u32,
    body: &[u8],
    max_frame: usize,
    out: &mut Vec<u8>,
) -> Result<(), H2Error> {
    if body.is_empty() {
        return Ok(());
    }
    let total_chunks = frame_count_for_len(body.len(), max_frame, false)?;
    for (idx, chunk) in body.chunks(max_frame).enumerate() {
        let is_last = idx.checked_add(1) == Some(total_chunks);
        let flags = if is_last { FLAG_END_STREAM } else { 0 };
        encode_frame(FrameType::Data, flags, stream_id, chunk, out)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamState {
    Open,
    HalfClosedLocal,
    HalfClosedRemote,
    Closed,
    Reset(u32),
}

#[derive(Debug, Clone)]
pub struct H2Stream {
    pub id: u32,
    pub state: StreamState,
    pub status: Option<u16>,
    pub response_headers: Vec<(String, String)>,
    pub response_body: Vec<u8>,
    pub send_window: i32,
    pub recv_window: i32,
    pub end_stream_received: bool,
}

impl H2Stream {
    pub fn new(id: u32, send_window: i32, recv_window: i32) -> Self {
        Self {
            id,
            state: StreamState::Open,
            status: None,
            response_headers: Vec::new(),
            response_body: Vec::new(),
            send_window,
            recv_window,
            end_stream_received: false,
        }
    }

    pub fn is_complete(&self) -> bool {
        self.end_stream_received
            || matches!(self.state, StreamState::Closed | StreamState::Reset(_))
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.response_headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    pub fn content_encoding(&self) -> Option<&str> {
        self.header("content-encoding")
    }

    pub fn decode_body_into(&self, out: &mut Vec<u8>) -> Result<(), H2Error> {
        let is_gzip = self.content_encoding().is_some_and(|v| {
            let t = v.trim();
            t.eq_ignore_ascii_case("gzip") || t.eq_ignore_ascii_case("x-gzip")
        });
        if is_gzip && !self.response_body.is_empty() {
            http1::decompress_gzip(&self.response_body, out)?;
            Ok(())
        } else {
            out.clear();
            try_reserve(out, self.response_body.len())?;
            out.extend_from_slice(&self.response_body);
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum H2Event {
    SettingsApplied,
    PingAck([u8; 8]),
    StreamHeaders(u32),
    StreamData {
        stream_id: u32,
        len: usize,
    },
    StreamComplete(u32),
    StreamReset {
        stream_id: u32,
        error_code: u32,
    },
    GoAway {
        last_stream_id: u32,
        error_code: u32,
    },
}

#[derive(Debug)]
struct PendingHeaderBlock {
    stream_id: u32,
    end_stream: bool,
    buf: Vec<u8>,
}

#[derive(Debug)]
pub struct H2Connection {
    next_stream_id: u32,
    local_settings: H2Settings,
    remote_settings: H2Settings,
    hpack_encoder: HpackEncoder,
    hpack_decoder: HpackDecoder,
    streams: BTreeMap<u32, H2Stream>,
    send_window: i32,
    recv_window: i32,
    goaway_last_stream_id: Option<u32>,
    goaway_error_code: Option<u32>,
    preface_sent: bool,
    send_buf: Vec<u8>,
    recv_buf: Vec<u8>,
    header_scratch: Vec<u8>,
    pending_headers: Option<PendingHeaderBlock>,
}

impl Default for H2Connection {
    fn default() -> Self {
        Self::new()
    }
}

impl H2Connection {
    pub fn new() -> Self {
        Self::with_compress_session_token(compress_session_token_enabled())
    }

    pub fn with_compress_session_token(compress_session_token: bool) -> Self {
        let local_settings = H2Settings::default();
        Self {
            next_stream_id: 1,
            local_settings,
            remote_settings: H2Settings::default(),
            hpack_encoder: HpackEncoder::with_compress_session_token(
                local_settings.header_table_size as usize,
                compress_session_token,
            ),
            hpack_decoder: HpackDecoder::new(local_settings.header_table_size as usize),
            streams: BTreeMap::new(),
            send_window: DEFAULT_INITIAL_WINDOW_SIZE as i32,
            recv_window: TARGET_RECV_WINDOW as i32,
            goaway_last_stream_id: None,
            goaway_error_code: None,
            preface_sent: false,
            send_buf: Vec::with_capacity(8192),
            recv_buf: Vec::with_capacity(16_384),
            header_scratch: Vec::with_capacity(2048),
            pending_headers: None,
        }
    }

    pub fn init_client_preface(&mut self) -> Result<(), H2Error> {
        if self.preface_sent {
            return Ok(());
        }
        try_reserve(&mut self.send_buf, CLIENT_PREFACE.len().saturating_add(64))?;
        self.send_buf.extend_from_slice(CLIENT_PREFACE);

        let mut settings_payload = [0u8; 18];
        settings_payload[0..2].copy_from_slice(&SETTINGS_ENABLE_PUSH.to_be_bytes());
        settings_payload[2..6].copy_from_slice(&0u32.to_be_bytes());
        settings_payload[6..8].copy_from_slice(&SETTINGS_INITIAL_WINDOW_SIZE.to_be_bytes());
        settings_payload[8..12].copy_from_slice(&TARGET_RECV_WINDOW.to_be_bytes());
        settings_payload[12..14].copy_from_slice(&SETTINGS_HEADER_TABLE_SIZE.to_be_bytes());
        settings_payload[14..18]
            .copy_from_slice(&self.local_settings.header_table_size.to_be_bytes());

        encode_frame(
            FrameType::Settings,
            0,
            0,
            &settings_payload,
            &mut self.send_buf,
        )?;

        let increment = TARGET_RECV_WINDOW.saturating_sub(DEFAULT_INITIAL_WINDOW_SIZE);
        if increment > 0 {
            let inc_bytes = (increment & 0x7FFF_FFFF).to_be_bytes();
            encode_frame(
                FrameType::WindowUpdate,
                0,
                0,
                &inc_bytes,
                &mut self.send_buf,
            )?;
        }

        self.preface_sent = true;
        Ok(())
    }

    pub fn hpack_encoder(&self) -> &HpackEncoder {
        &self.hpack_encoder
    }

    pub fn remote_settings(&self) -> H2Settings {
        self.remote_settings
    }

    pub fn active_stream_count(&self) -> usize {
        self.streams.values().filter(|s| !s.is_complete()).count()
    }

    pub fn max_concurrent_streams(&self) -> usize {
        self.remote_settings.max_concurrent_streams as usize
    }

    pub fn is_goaway(&self) -> bool {
        self.goaway_last_stream_id.is_some()
    }

    pub fn can_open_stream(&self) -> bool {
        !self.is_goaway()
            && self.active_stream_count() < self.max_concurrent_streams()
            && self.next_stream_id <= 0x7FFF_FFFD
    }

    pub fn open_request(
        &mut self,
        method: &str,
        authority: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<u32, H2Error> {
        if let Some(last_stream_id) = self.goaway_last_stream_id {
            return Err(H2Error::ConnectionGoAway {
                last_stream_id,
                error_code: self.goaway_error_code.unwrap_or(0),
            });
        }
        if !self.can_open_stream() {
            return Err(H2Error::MaxConcurrentStreamsReached);
        }
        if !self.preface_sent {
            self.init_client_preface()?;
        }

        let stream_id = self.next_stream_id;
        self.next_stream_id = self.next_stream_id.saturating_add(2);

        self.header_scratch.clear();
        self.hpack_encoder.encode_request_headers(
            method,
            "https",
            authority,
            path,
            headers,
            &mut self.header_scratch,
        )?;

        let max_frame =
            (self.remote_settings.max_frame_size as usize).max(DEFAULT_MAX_FRAME_SIZE as usize);
        let has_body = !body.is_empty();

        let mut offset = 0usize;
        let total = self.header_scratch.len();
        let mut first = true;
        loop {
            let chunk_end = offset.saturating_add(max_frame).min(total);
            let is_last = chunk_end >= total;
            let chunk = self
                .header_scratch
                .get(offset..chunk_end)
                .ok_or(H2Error::MalformedFrame("header chunk slice out of bounds"))?;
            let mut flags = 0u8;
            if is_last {
                flags |= FLAG_END_HEADERS;
            }
            if first && !has_body {
                flags |= FLAG_END_STREAM;
            }
            let ftype = if first {
                FrameType::Headers
            } else {
                FrameType::Continuation
            };
            encode_frame(ftype, flags, stream_id, chunk, &mut self.send_buf)?;
            first = false;
            offset = chunk_end;
            if is_last {
                break;
            }
        }

        if has_body {
            let mut body_off = 0usize;
            while body_off < body.len() {
                let end = body_off.saturating_add(max_frame).min(body.len());
                let is_last = end >= body.len();
                let chunk = body
                    .get(body_off..end)
                    .ok_or(H2Error::MalformedFrame("data chunk slice out of bounds"))?;
                let flags = if is_last { FLAG_END_STREAM } else { 0 };
                encode_frame(FrameType::Data, flags, stream_id, chunk, &mut self.send_buf)?;
                body_off = end;
            }
        }

        let mut stream = H2Stream::new(
            stream_id,
            self.remote_settings.initial_window_size as i32,
            TARGET_RECV_WINDOW as i32,
        );
        stream.state = StreamState::HalfClosedLocal;
        self.streams.insert(stream_id, stream);

        Ok(stream_id)
    }

    pub fn encode_initial_burst_into(
        &mut self,
        method: &str,
        authority: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        out: &mut Vec<u8>,
    ) -> Result<u32, H2Error> {
        if let Some(last_stream_id) = self.goaway_last_stream_id {
            return Err(H2Error::ConnectionGoAway {
                last_stream_id,
                error_code: self.goaway_error_code.unwrap_or(0),
            });
        }
        if !self.can_open_stream() {
            return Err(H2Error::MaxConcurrentStreamsReached);
        }
        if body.len() > MAX_BODY {
            return Err(H2Error::BodyTooLarge);
        }

        self.header_scratch.clear();
        self.hpack_encoder.encode_request_headers(
            method,
            "https",
            authority,
            path,
            headers,
            &mut self.header_scratch,
        )?;
        if self.header_scratch.len() > MAX_INITIAL_BURST_HEADER_BLOCK {
            return Err(H2Error::HpackError(
                "encoded request header block exceeds bound",
            ));
        }

        let max_frame = usize::try_from(self.remote_settings.max_frame_size)
            .unwrap_or(DEFAULT_MAX_FRAME_SIZE_USIZE)
            .max(DEFAULT_MAX_FRAME_SIZE_USIZE);
        let total_wire = initial_burst_wire_len(
            !self.preface_sent,
            self.header_scratch.len(),
            body.len(),
            max_frame,
        )?;
        out.try_reserve(total_wire)
            .map_err(|_| H2Error::OutOfMemory)?;

        if !self.preface_sent {
            self.encode_initial_preface_into(out)?;
        }

        let stream_id = self.next_stream_id;
        self.next_stream_id = self.next_stream_id.saturating_add(2);
        encode_header_frames_into(
            stream_id,
            &self.header_scratch,
            max_frame,
            !body.is_empty(),
            out,
        )?;
        encode_data_frames_into(stream_id, body, max_frame, out)?;

        let send_win = i32::try_from(self.remote_settings.initial_window_size)
            .map_err(|_| H2Error::FlowControlOverflow)?;
        let recv_win = i32::try_from(self.local_settings.initial_window_size)
            .map_err(|_| H2Error::FlowControlOverflow)?;
        let mut stream = H2Stream::new(stream_id, send_win, recv_win);
        stream.state = StreamState::HalfClosedLocal;
        self.streams.insert(stream_id, stream);

        Ok(stream_id)
    }

    fn encode_initial_preface_into(&mut self, out: &mut Vec<u8>) -> Result<(), H2Error> {
        out.extend_from_slice(CLIENT_PREFACE);

        let settings_payload = build_initial_settings_payload(
            INITIAL_BURST_STREAM_WINDOW,
            self.local_settings.header_table_size,
        );
        encode_frame(FrameType::Settings, 0, 0, &settings_payload, out)?;

        let increment = INITIAL_BURST_CONN_WINDOW
            .checked_sub(DEFAULT_INITIAL_WINDOW_SIZE)
            .ok_or(H2Error::FlowControlOverflow)?;
        let inc_bytes = (increment & 0x7FFF_FFFF).to_be_bytes();
        encode_frame(FrameType::WindowUpdate, 0, 0, &inc_bytes, out)?;

        self.local_settings.initial_window_size = INITIAL_BURST_STREAM_WINDOW;
        self.recv_window =
            i32::try_from(INITIAL_BURST_CONN_WINDOW).map_err(|_| H2Error::FlowControlOverflow)?;
        self.preface_sent = true;
        Ok(())
    }

    pub fn pending_send(&self) -> &[u8] {
        &self.send_buf
    }

    pub fn consume_sent(&mut self, n: usize) {
        let drain_len = n.min(self.send_buf.len());
        self.send_buf.drain(..drain_len);
    }

    pub fn stream(&self, stream_id: u32) -> Option<&H2Stream> {
        self.streams.get(&stream_id)
    }

    pub fn take_completed_stream(&mut self, stream_id: u32) -> Option<H2Stream> {
        let done = self
            .streams
            .get(&stream_id)
            .is_some_and(H2Stream::is_complete);
        if done {
            self.streams.remove(&stream_id)
        } else {
            None
        }
    }

    pub fn feed_bytes(&mut self, bytes: &[u8]) -> Result<Vec<H2Event>, H2Error> {
        if !bytes.is_empty() {
            try_reserve(&mut self.recv_buf, bytes.len())?;
            self.recv_buf.extend_from_slice(bytes);
        }

        let mut events = Vec::new();
        let mut cursor = 0usize;

        while let Some(rem) = self.recv_buf.get(cursor..) {
            let Some(hdr) = FrameHeader::decode(rem) else {
                break;
            };
            let frame_len = hdr.length as usize;
            let total_len = FRAME_HEADER_LEN.saturating_add(frame_len);
            if rem.len() < total_len {
                break;
            }
            let payload = rem
                .get(FRAME_HEADER_LEN..total_len)
                .ok_or(H2Error::MalformedFrame("frame payload slice out of bounds"))?
                .to_vec();
            cursor = cursor.saturating_add(total_len);

            self.handle_frame(hdr, &payload, &mut events)?;
        }

        if cursor > 0 {
            self.recv_buf.drain(..cursor);
        }

        Ok(events)
    }

    fn handle_frame(
        &mut self,
        hdr: FrameHeader,
        payload: &[u8],
        events: &mut Vec<H2Event>,
    ) -> Result<(), H2Error> {
        if let Some(pending) = &self.pending_headers
            && (hdr.frame_type != FrameType::Continuation || hdr.stream_id != pending.stream_id)
        {
            return Err(H2Error::MalformedFrame(
                "expected CONTINUATION frame for active header block",
            ));
        }

        match hdr.frame_type {
            FrameType::Settings => self.handle_settings(hdr, payload, events),
            FrameType::Ping => self.handle_ping(hdr, payload, events),
            FrameType::WindowUpdate => self.handle_window_update(hdr, payload),
            FrameType::GoAway => self.handle_goaway(payload, events),
            FrameType::RstStream => self.handle_rst_stream(hdr, payload, events),
            FrameType::Headers => self.handle_headers(hdr, payload, events),
            FrameType::Continuation => self.handle_continuation(hdr, payload, events),
            FrameType::Data => self.handle_data(hdr, payload, events),
            FrameType::PushPromise => Err(H2Error::MalformedFrame("server push disabled")),
            FrameType::Priority | FrameType::Unknown(_) => Ok(()),
        }
    }

    fn handle_settings(
        &mut self,
        hdr: FrameHeader,
        payload: &[u8],
        events: &mut Vec<H2Event>,
    ) -> Result<(), H2Error> {
        if (hdr.flags & FLAG_ACK) != 0 {
            return Ok(());
        }
        if payload.len().checked_rem(6) != Some(0) {
            return Err(H2Error::MalformedFrame(
                "SETTINGS payload not multiple of 6",
            ));
        }
        for chunk in payload.chunks_exact(6) {
            let id = u16::from_be_bytes([chunk[0], chunk[1]]);
            let val = u32::from_be_bytes([chunk[2], chunk[3], chunk[4], chunk[5]]);
            match id {
                SETTINGS_HEADER_TABLE_SIZE => {
                    self.remote_settings.header_table_size = val;
                    self.hpack_encoder
                        .set_max_table_size((val as usize).min(DEFAULT_HEADER_TABLE_SIZE));
                }
                SETTINGS_ENABLE_PUSH => {
                    self.remote_settings.enable_push = val != 0;
                }
                SETTINGS_MAX_CONCURRENT_STREAMS => {
                    self.remote_settings.max_concurrent_streams = val;
                }
                SETTINGS_INITIAL_WINDOW_SIZE => {
                    let new_window =
                        i32::try_from(val).map_err(|_| H2Error::FlowControlOverflow)?;
                    let old_window = i32::try_from(self.remote_settings.initial_window_size)
                        .map_err(|_| H2Error::FlowControlOverflow)?;
                    let delta = new_window
                        .checked_sub(old_window)
                        .ok_or(H2Error::FlowControlOverflow)?;
                    for stream in self.streams.values() {
                        stream
                            .send_window
                            .checked_add(delta)
                            .ok_or(H2Error::FlowControlOverflow)?;
                    }
                    for stream in self.streams.values_mut() {
                        stream.send_window += delta;
                    }
                    self.remote_settings.initial_window_size = val;
                }
                SETTINGS_MAX_FRAME_SIZE => {
                    if !(DEFAULT_MAX_FRAME_SIZE..=0x00FF_FFFF).contains(&val) {
                        return Err(H2Error::MalformedFrame("invalid SETTINGS_MAX_FRAME_SIZE"));
                    }
                    self.remote_settings.max_frame_size = val;
                }
                SETTINGS_MAX_HEADER_LIST_SIZE => {
                    self.remote_settings.max_header_list_size = val;
                }
                _ => {}
            }
        }
        encode_frame(FrameType::Settings, FLAG_ACK, 0, &[], &mut self.send_buf)?;
        events.push(H2Event::SettingsApplied);
        Ok(())
    }

    fn handle_ping(
        &mut self,
        hdr: FrameHeader,
        payload: &[u8],
        events: &mut Vec<H2Event>,
    ) -> Result<(), H2Error> {
        if payload.len() != 8 {
            return Err(H2Error::MalformedFrame("PING payload must be 8 bytes"));
        }
        let mut opaque = [0u8; 8];
        opaque.copy_from_slice(payload);
        if (hdr.flags & FLAG_ACK) != 0 {
            events.push(H2Event::PingAck(opaque));
        } else {
            encode_frame(FrameType::Ping, FLAG_ACK, 0, &opaque, &mut self.send_buf)?;
        }
        Ok(())
    }

    fn handle_window_update(&mut self, hdr: FrameHeader, payload: &[u8]) -> Result<(), H2Error> {
        if payload.len() != 4 {
            return Err(H2Error::MalformedFrame("WINDOW_UPDATE must be 4 bytes"));
        }
        let inc =
            u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) & 0x7FFF_FFFF;
        if inc == 0 {
            return Err(H2Error::MalformedFrame(
                "WINDOW_UPDATE increment cannot be 0",
            ));
        }
        let inc_i32 = i32::try_from(inc).map_err(|_| H2Error::FlowControlOverflow)?;
        if hdr.stream_id == 0 {
            self.send_window = self
                .send_window
                .checked_add(inc_i32)
                .ok_or(H2Error::FlowControlOverflow)?;
        } else if let Some(stream) = self.streams.get_mut(&hdr.stream_id) {
            stream.send_window = stream
                .send_window
                .checked_add(inc_i32)
                .ok_or(H2Error::FlowControlOverflow)?;
        }
        Ok(())
    }

    fn handle_goaway(&mut self, payload: &[u8], events: &mut Vec<H2Event>) -> Result<(), H2Error> {
        if payload.len() < 8 {
            return Err(H2Error::MalformedFrame(
                "GOAWAY payload shorter than 8 bytes",
            ));
        }
        let last_stream_id =
            u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) & 0x7FFF_FFFF;
        let error_code = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
        self.goaway_last_stream_id = Some(last_stream_id);
        self.goaway_error_code = Some(error_code);
        events.push(H2Event::GoAway {
            last_stream_id,
            error_code,
        });
        Ok(())
    }

    fn handle_rst_stream(
        &mut self,
        hdr: FrameHeader,
        payload: &[u8],
        events: &mut Vec<H2Event>,
    ) -> Result<(), H2Error> {
        if payload.len() != 4 {
            return Err(H2Error::MalformedFrame(
                "RST_STREAM payload must be 4 bytes",
            ));
        }
        let error_code = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
        if let Some(stream) = self.streams.get_mut(&hdr.stream_id) {
            stream.state = StreamState::Reset(error_code);
        }
        events.push(H2Event::StreamReset {
            stream_id: hdr.stream_id,
            error_code,
        });
        Ok(())
    }

    fn handle_headers(
        &mut self,
        hdr: FrameHeader,
        payload: &[u8],
        events: &mut Vec<H2Event>,
    ) -> Result<(), H2Error> {
        let mut start = 0usize;
        let mut end = payload.len();

        if (hdr.flags & FLAG_PADDED) != 0 {
            let Some(&pad_len) = payload.first() else {
                return Err(H2Error::MalformedFrame("padded HEADERS missing pad length"));
            };
            start = start.saturating_add(1);
            let pad = usize::from(pad_len);
            if start.saturating_add(pad) > end {
                return Err(H2Error::MalformedFrame("HEADERS padding exceeds payload"));
            }
            end = end.saturating_sub(pad);
        }

        if (hdr.flags & FLAG_PRIORITY) != 0 {
            if start.saturating_add(5) > end {
                return Err(H2Error::MalformedFrame("HEADERS priority fields truncated"));
            }
            start = start.saturating_add(5);
        }

        let fragment = payload.get(start..end).ok_or(H2Error::MalformedFrame(
            "HEADERS fragment slice out of bounds",
        ))?;
        let end_stream = (hdr.flags & FLAG_END_STREAM) != 0;

        if (hdr.flags & FLAG_END_HEADERS) != 0 {
            self.finish_header_block(hdr.stream_id, end_stream, fragment, events)
        } else {
            if fragment.len() > self.local_settings.max_header_list_size as usize {
                return Err(H2Error::HeaderBlockTooLarge);
            }
            self.pending_headers = Some(PendingHeaderBlock {
                stream_id: hdr.stream_id,
                end_stream,
                buf: fragment.to_vec(),
            });
            Ok(())
        }
    }

    fn handle_continuation(
        &mut self,
        hdr: FrameHeader,
        payload: &[u8],
        events: &mut Vec<H2Event>,
    ) -> Result<(), H2Error> {
        let Some(mut pending) = self.pending_headers.take() else {
            return Err(H2Error::MalformedFrame("unexpected CONTINUATION frame"));
        };
        let new_len = pending
            .buf
            .len()
            .checked_add(payload.len())
            .ok_or(H2Error::HeaderBlockTooLarge)?;
        if new_len > self.local_settings.max_header_list_size as usize {
            return Err(H2Error::HeaderBlockTooLarge);
        }
        try_reserve(&mut pending.buf, payload.len())?;
        pending.buf.extend_from_slice(payload);

        if (hdr.flags & FLAG_END_HEADERS) != 0 {
            self.finish_header_block(pending.stream_id, pending.end_stream, &pending.buf, events)
        } else {
            self.pending_headers = Some(pending);
            Ok(())
        }
    }

    fn finish_header_block(
        &mut self,
        stream_id: u32,
        end_stream: bool,
        block: &[u8],
        events: &mut Vec<H2Event>,
    ) -> Result<(), H2Error> {
        let decoded = self.hpack_decoder.decode_block(block)?;
        if let Some(stream) = self.streams.get_mut(&stream_id) {
            for (k, v) in decoded {
                if k == ":status" {
                    if let Ok(code) = v.parse::<u16>() {
                        stream.status = Some(code);
                    }
                } else {
                    stream.response_headers.push((k, v));
                }
            }
            events.push(H2Event::StreamHeaders(stream_id));
            if end_stream {
                stream.end_stream_received = true;
                stream.state = StreamState::Closed;
                events.push(H2Event::StreamComplete(stream_id));
            }
        }
        Ok(())
    }

    fn handle_data(
        &mut self,
        hdr: FrameHeader,
        payload: &[u8],
        events: &mut Vec<H2Event>,
    ) -> Result<(), H2Error> {
        let mut start = 0usize;
        let mut end = payload.len();

        if (hdr.flags & FLAG_PADDED) != 0 {
            let Some(&pad_len) = payload.first() else {
                return Err(H2Error::MalformedFrame("padded DATA missing pad length"));
            };
            start = start.saturating_add(1);
            let pad = usize::from(pad_len);
            if start.saturating_add(pad) > end {
                return Err(H2Error::MalformedFrame("DATA padding exceeds payload"));
            }
            end = end.saturating_sub(pad);
        }

        let data = payload
            .get(start..end)
            .ok_or(H2Error::MalformedFrame("DATA slice out of bounds"))?;
        let data_len = data.len();

        let flow_consumed =
            i32::try_from(payload.len()).map_err(|_| H2Error::FlowControlOverflow)?;
        let stream = self
            .streams
            .get_mut(&hdr.stream_id)
            .ok_or(H2Error::StreamClosed(hdr.stream_id))?;
        if !matches!(
            stream.state,
            StreamState::Open | StreamState::HalfClosedLocal
        ) {
            return Err(H2Error::StreamClosed(hdr.stream_id));
        }
        if flow_consumed > self.recv_window || flow_consumed > stream.recv_window {
            return Err(H2Error::FlowControlOverflow);
        }
        stream.recv_window = stream.recv_window.saturating_sub(flow_consumed);
        self.recv_window = self.recv_window.saturating_sub(flow_consumed);
        let half_target = (TARGET_RECV_WINDOW / 2) as i32;
        if self.recv_window < half_target {
            let replenish = (TARGET_RECV_WINDOW as i32).saturating_sub(self.recv_window);
            if replenish > 0 {
                let inc_bytes = ((replenish as u32) & 0x7FFF_FFFF).to_be_bytes();
                encode_frame(
                    FrameType::WindowUpdate,
                    0,
                    0,
                    &inc_bytes,
                    &mut self.send_buf,
                )?;
                self.recv_window = self.recv_window.saturating_add(replenish);
            }
        }

        let mut need_stream_window_update: Option<u32> = None;
        if let Some(stream) = self.streams.get_mut(&hdr.stream_id) {
            let new_len = stream
                .response_body
                .len()
                .checked_add(data_len)
                .ok_or(H2Error::BodyTooLarge)?;
            if new_len > MAX_BODY {
                return Err(H2Error::BodyTooLarge);
            }
            try_reserve(&mut stream.response_body, data_len)?;
            stream.response_body.extend_from_slice(data);
            events.push(H2Event::StreamData {
                stream_id: hdr.stream_id,
                len: data_len,
            });

            if (hdr.flags & FLAG_END_STREAM) != 0 {
                stream.end_stream_received = true;
                stream.state = StreamState::Closed;
                events.push(H2Event::StreamComplete(hdr.stream_id));
            } else {
                if stream.recv_window < half_target {
                    let replenish = (TARGET_RECV_WINDOW as i32).saturating_sub(stream.recv_window);
                    if replenish > 0 {
                        stream.recv_window = stream.recv_window.saturating_add(replenish);
                        need_stream_window_update = Some(replenish as u32);
                    }
                }
            }
        }

        if let Some(inc) = need_stream_window_update {
            let inc_bytes = (inc & 0x7FFF_FFFF).to_be_bytes();
            encode_frame(
                FrameType::WindowUpdate,
                0,
                hdr.stream_id,
                &inc_bytes,
                &mut self.send_buf,
            )?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_cannot_overdraw_either_window() {
        let mut conn = H2Connection::new();
        for (connection, stream) in [(1, 2), (2, 1)] {
            conn.recv_window = connection;
            conn.streams.insert(1, H2Stream::new(1, 100, stream));
            let hdr = FrameHeader {
                length: 2,
                frame_type: FrameType::Data,
                flags: FLAG_END_STREAM,
                stream_id: 1,
            };
            let before = conn.send_buf.len();
            assert!(matches!(
                conn.handle_data(hdr, b"xx", &mut Vec::new()),
                Err(H2Error::FlowControlOverflow)
            ));
            assert_eq!(conn.recv_window, connection);
            assert_eq!(conn.send_buf.len(), before);
        }
    }

    #[test]
    fn hpack_indexes_session_token_across_reused_connection() {
        let token = format!("IQoJb3JpZ2luX2VjE{}", "A9bC8dE7fG6hI5jK".repeat(75));
        assert!(token.len() > 1200);

        let mut enc = HpackEncoder::with_compress_session_token(DEFAULT_HEADER_TABLE_SIZE, true);
        let mut dec = HpackDecoder::new(DEFAULT_HEADER_TABLE_SIZE);

        let headers = [
            ("x-amz-security-token", token.as_str()),
            ("x-amz-date", "20261214T000000Z"),
            ("amz-sdk-invocation-id", "strip-me-1"),
            ("amz-sdk-request", "attempt=1; max=3"),
            ("user-agent", "aws-sdk-rust/1.99.0"),
        ];

        let mut block1 = Vec::new();
        enc.encode_request_headers(
            "POST",
            "https",
            "ec2.us-east-1.amazonaws.com",
            "/",
            &headers,
            &mut block1,
        )
        .unwrap();
        assert!(block1.len() > token.len());
        assert!(enc.dynamic_table_len() >= 1);

        let decoded1 = dec.decode_block(&block1).unwrap();
        assert!(
            decoded1
                .iter()
                .any(|(k, v)| k == "x-amz-security-token" && v == &token)
        );
        assert!(
            decoded1
                .iter()
                .any(|(k, v)| k == "user-agent" && v == "aws-inv/2")
        );
        assert!(!decoded1.iter().any(|(k, _)| k == "amz-sdk-invocation-id"));
        assert!(!decoded1.iter().any(|(k, _)| k == "amz-sdk-request"));

        let mut block2 = Vec::new();
        enc.encode_request_headers(
            "POST",
            "https",
            "ec2.us-east-1.amazonaws.com",
            "/",
            &headers,
            &mut block2,
        )
        .unwrap();
        assert!(
            block2.len() < 120,
            "expected compressed second header block < 120 bytes, got {}",
            block2.len()
        );

        let decoded2 = dec.decode_block(&block2).unwrap();
        assert!(
            decoded2
                .iter()
                .any(|(k, v)| k == "x-amz-security-token" && v == &token)
        );
        assert!(
            decoded2
                .iter()
                .any(|(k, v)| k == "user-agent" && v == "aws-inv/2")
        );
    }

    #[test]
    fn hpack_never_indexes_session_token_when_disabled() {
        let token = "FwoGZXIvYXdzEBYaD_test_session_token_value_1234567890".repeat(20);
        let mut enc = HpackEncoder::with_compress_session_token(DEFAULT_HEADER_TABLE_SIZE, false);
        let mut dec = HpackDecoder::new(DEFAULT_HEADER_TABLE_SIZE);

        let headers = [("x-amz-security-token", token.as_str())];

        let mut block1 = Vec::new();
        enc.encode_headers(&headers, &mut block1).unwrap();
        assert_eq!(enc.dynamic_table_len(), 0);
        assert_eq!(block1[0], 0x10);

        let mut block2 = Vec::new();
        enc.encode_headers(&headers, &mut block2).unwrap();
        assert_eq!(block1, block2);
        assert_eq!(enc.dynamic_table_len(), 0);

        let decoded = dec.decode_block(&block2).unwrap();
        assert_eq!(decoded, vec![("x-amz-security-token".to_owned(), token)]);
    }

    #[test]
    fn huffman_decodes_rfc7541_example() {
        let encoded = [
            0xf1, 0xe3, 0xc2, 0xe5, 0xf2, 0x3a, 0x6b, 0xa0, 0xab, 0x90, 0xf4, 0xff,
        ];
        let decoded = decode_huffman(&encoded).unwrap();
        assert_eq!(decoded, b"www.example.com");
    }

    #[test]
    fn h2_connection_multiplexes_streams_and_handles_frames() {
        let mut conn = H2Connection::with_compress_session_token(true);
        let s1 = conn
            .open_request(
                "POST",
                "sts.us-east-1.amazonaws.com",
                "/",
                &[("x-amz-security-token", "tok-shared-across-streams")],
                b"Action=GetCallerIdentity",
            )
            .unwrap();
        let s2 = conn
            .open_request(
                "POST",
                "sts.us-east-1.amazonaws.com",
                "/",
                &[("x-amz-security-token", "tok-shared-across-streams")],
                b"Action=GetCallerIdentity",
            )
            .unwrap();
        assert_eq!(s1, 1);
        assert_eq!(s2, 3);
        assert_eq!(conn.active_stream_count(), 2);
        assert!(conn.pending_send().starts_with(CLIENT_PREFACE));
        conn.consume_sent(conn.pending_send().len());

        let mut server_wire = Vec::new();
        encode_frame(FrameType::Settings, 0, 0, &[], &mut server_wire).unwrap();

        let mut resp_hpack = HpackEncoder::with_compress_session_token(4096, false);
        let mut resp_block = Vec::new();
        resp_hpack
            .encode_headers(
                &[(":status", "200"), ("x-amzn-requestid", "req-h2-001")],
                &mut resp_block,
            )
            .unwrap();
        encode_frame(
            FrameType::Headers,
            FLAG_END_HEADERS,
            s1,
            &resp_block,
            &mut server_wire,
        )
        .unwrap();
        encode_frame(
            FrameType::Data,
            FLAG_END_STREAM,
            s1,
            b"<GetCallerIdentityResponse/>",
            &mut server_wire,
        )
        .unwrap();

        let events = conn.feed_bytes(&server_wire).unwrap();
        assert!(events.contains(&H2Event::SettingsApplied));
        assert!(events.contains(&H2Event::StreamHeaders(s1)));
        assert!(events.contains(&H2Event::StreamComplete(s1)));

        assert!(!conn.pending_send().is_empty());

        let completed = conn.take_completed_stream(s1).unwrap();
        assert_eq!(completed.status, Some(200));
        assert_eq!(completed.header("x-amzn-requestid"), Some("req-h2-001"));
        assert_eq!(completed.response_body, b"<GetCallerIdentityResponse/>");
        assert_eq!(conn.active_stream_count(), 1);
    }

    #[test]
    fn settings_initial_window_updates_existing_stream_windows() {
        let mut conn = H2Connection::new();
        let stream_id = conn
            .open_request("POST", "example.com", "/", &[], b"")
            .unwrap();
        assert_eq!(
            conn.streams[&stream_id].send_window,
            DEFAULT_INITIAL_WINDOW_SIZE as i32
        );

        let payload = [0, 4, 0, 0, 0x80, 0];
        let mut frame = Vec::new();
        encode_frame(FrameType::Settings, 0, 0, &payload, &mut frame).unwrap();
        conn.feed_bytes(&frame).unwrap();
        assert_eq!(conn.remote_settings.initial_window_size, 0x8000);
        assert_eq!(conn.streams[&stream_id].send_window, 0x8000);
    }

    #[test]
    fn settings_initial_window_rejects_invalid_values_without_partial_updates() {
        let mut conn = H2Connection::new();
        let stream_id = conn
            .open_request("POST", "example.com", "/", &[], b"")
            .unwrap();
        let before = conn.streams[&stream_id].send_window;
        let payload = [0, 4, 0x80, 0, 0, 0];
        let mut frame = Vec::new();
        encode_frame(FrameType::Settings, 0, 0, &payload, &mut frame).unwrap();
        assert_eq!(conn.feed_bytes(&frame), Err(H2Error::FlowControlOverflow));
        assert_eq!(
            conn.remote_settings.initial_window_size,
            DEFAULT_INITIAL_WINDOW_SIZE
        );
        assert_eq!(conn.streams[&stream_id].send_window, before);
    }

    #[test]
    fn continuation_header_block_is_capped_across_frames() {
        let mut conn = H2Connection::new();
        conn.local_settings.max_header_list_size = 4;
        let mut first = Vec::new();
        encode_frame(FrameType::Headers, 0, 1, b"1234", &mut first).unwrap();
        conn.feed_bytes(&first).unwrap();
        let mut continuation = Vec::new();
        encode_frame(FrameType::Continuation, 0, 1, b"5", &mut continuation).unwrap();
        assert_eq!(
            conn.feed_bytes(&continuation),
            Err(H2Error::HeaderBlockTooLarge)
        );
    }

    #[test]
    fn encode_initial_burst_into_coalesces_preface_settings_window_headers_and_data() {
        let mut conn = H2Connection::with_compress_session_token(true);
        let token = format!("IQoJb3JpZ2luX2VjE{}", "A9bC8dE7fG6hI5jK".repeat(75));
        let headers = [
            ("x-amz-security-token", token.as_str()),
            ("x-amz-date", "20261215T000000Z"),
            ("amz-sdk-invocation-id", "strip-me"),
            ("content-type", "application/x-www-form-urlencoded"),
        ];
        let body = b"Action=DescribeInstances&Version=2016-11-15";

        let mut wire = Vec::new();
        let stream_id = conn
            .encode_initial_burst_into(
                "POST",
                "ec2.us-east-1.amazonaws.com",
                "/",
                &headers,
                body,
                &mut wire,
            )
            .unwrap();

        assert_eq!(stream_id, 1);
        assert_eq!(conn.active_stream_count(), 1);
        assert!(conn.pending_send().is_empty());
        assert!(conn.hpack_encoder().dynamic_table_len() >= 1);

        assert!(wire.starts_with(CLIENT_PREFACE));
        let mut cursor = CLIENT_PREFACE.len();

        let settings_hdr = FrameHeader::decode(&wire[cursor..]).unwrap();
        assert_eq!(settings_hdr.frame_type, FrameType::Settings);
        assert_eq!(settings_hdr.flags, 0);
        assert_eq!(settings_hdr.stream_id, 0);
        assert_eq!(settings_hdr.length as usize, INITIAL_SETTINGS_PAYLOAD_LEN);
        cursor += FRAME_HEADER_LEN;
        let settings_payload = &wire[cursor..cursor + settings_hdr.length as usize];
        cursor += settings_hdr.length as usize;
        let mut saw_initial_window = false;
        for pair in settings_payload.chunks_exact(6) {
            let id = u16::from_be_bytes([pair[0], pair[1]]);
            let val = u32::from_be_bytes([pair[2], pair[3], pair[4], pair[5]]);
            if id == SETTINGS_INITIAL_WINDOW_SIZE {
                assert_eq!(val, 4 * 1024 * 1024);
                saw_initial_window = true;
            }
        }
        assert!(saw_initial_window);

        let wu_hdr = FrameHeader::decode(&wire[cursor..]).unwrap();
        assert_eq!(wu_hdr.frame_type, FrameType::WindowUpdate);
        assert_eq!(wu_hdr.flags, 0);
        assert_eq!(wu_hdr.stream_id, 0);
        assert_eq!(wu_hdr.length, 4);
        cursor += FRAME_HEADER_LEN;
        let wu_inc = u32::from_be_bytes([
            wire[cursor],
            wire[cursor + 1],
            wire[cursor + 2],
            wire[cursor + 3],
        ]) & 0x7FFF_FFFF;
        assert_eq!(wu_inc, (16 * 1024 * 1024) - DEFAULT_INITIAL_WINDOW_SIZE);
        cursor += 4;

        let h_hdr = FrameHeader::decode(&wire[cursor..]).unwrap();
        assert_eq!(h_hdr.frame_type, FrameType::Headers);
        assert_eq!(h_hdr.flags, FLAG_END_HEADERS);
        assert_eq!(h_hdr.stream_id, stream_id);
        cursor += FRAME_HEADER_LEN;
        let h_block = &wire[cursor..cursor + h_hdr.length as usize];
        cursor += h_hdr.length as usize;

        let mut dec = HpackDecoder::new(DEFAULT_HEADER_TABLE_SIZE);
        let decoded = dec.decode_block(h_block).unwrap();
        assert!(decoded.iter().any(|(k, v)| k == ":method" && v == "POST"));
        assert!(decoded.iter().any(|(k, v)| k == ":scheme" && v == "https"));
        assert!(
            decoded
                .iter()
                .any(|(k, v)| k == ":authority" && v == "ec2.us-east-1.amazonaws.com")
        );
        assert!(decoded.iter().any(|(k, v)| k == ":path" && v == "/"));
        assert!(
            decoded
                .iter()
                .any(|(k, v)| k == "user-agent" && v == USER_AGENT)
        );
        assert!(
            decoded
                .iter()
                .any(|(k, v)| k == "x-amz-security-token" && v == &token)
        );
        assert!(!decoded.iter().any(|(k, _)| k == "amz-sdk-invocation-id"));

        let d_hdr = FrameHeader::decode(&wire[cursor..]).unwrap();
        assert_eq!(d_hdr.frame_type, FrameType::Data);
        assert_eq!(d_hdr.flags, FLAG_END_STREAM);
        assert_eq!(d_hdr.stream_id, stream_id);
        assert_eq!(d_hdr.length as usize, body.len());
        cursor += FRAME_HEADER_LEN;
        assert_eq!(&wire[cursor..cursor + d_hdr.length as usize], body);
        cursor += d_hdr.length as usize;
        assert_eq!(cursor, wire.len());

        let s2 = conn
            .open_request("POST", "ec2.us-east-1.amazonaws.com", "/", &headers, body)
            .unwrap();
        assert_eq!(s2, 3);
        assert!(!conn.pending_send().starts_with(CLIENT_PREFACE));
        assert!(
            conn.pending_send().len() < 200,
            "expected compressed follow-up request < 200 bytes, got {}",
            conn.pending_send().len()
        );
    }

    #[test]
    fn encode_initial_burst_into_without_body_sets_end_stream_on_headers() {
        let mut conn = H2Connection::with_compress_session_token(true);
        let mut wire = Vec::new();
        let stream_id = conn
            .encode_initial_burst_into(
                "GET",
                "s3.us-east-1.amazonaws.com",
                "/",
                &[("x-amz-security-token", "tok-short")],
                &[],
                &mut wire,
            )
            .unwrap();
        assert_eq!(stream_id, 1);

        let cursor = CLIENT_PREFACE.len()
            + FRAME_HEADER_LEN
            + INITIAL_SETTINGS_PAYLOAD_LEN
            + FRAME_HEADER_LEN
            + WINDOW_UPDATE_PAYLOAD_LEN;
        let h_hdr = FrameHeader::decode(&wire[cursor..]).unwrap();
        assert_eq!(h_hdr.frame_type, FrameType::Headers);
        assert_eq!(h_hdr.flags, FLAG_END_HEADERS | FLAG_END_STREAM);
        assert_eq!(h_hdr.stream_id, 1);
        assert_eq!(
            cursor + FRAME_HEADER_LEN + h_hdr.length as usize,
            wire.len()
        );
    }
}
