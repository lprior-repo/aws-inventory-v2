use crate::creds::Credentials;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

pub const EMPTY_PAYLOAD_SHA256: &str =
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

pub const UNSIGNED_PAYLOAD: &str = "UNSIGNED-PAYLOAD";

const MAX_CACHE_ENTRIES: usize = 256;

pub const MAX_CANONICAL_REQUEST_BYTES: usize = 1024 * 1024;
pub const MAX_STRING_TO_SIGN_BYTES: usize = 4 * 1024;
pub const MAX_AUTHORIZATION_BYTES: usize = 8 * 1024;
pub const MAX_SIGNED_HEADERS_BYTES: usize = 4 * 1024;
pub const MAX_SESSION_TOKEN_BYTES: usize = 16 * 1024;
pub const MAX_SIGNED_HEADER_COUNT: usize = 128;
pub const MAX_QUERY_PARAM_COUNT: usize = 512;
pub const MAX_SCRATCH_TEXT_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SigV4Error {
    InvalidAmzDate(String),
    InvalidMethod(String),
    MissingHost,
    TimestampOutOfRange,
    BufferLimitExceeded {
        buffer: &'static str,
        requested: usize,
        limit: usize,
    },
    AllocationFailed {
        buffer: &'static str,
        requested: usize,
    },
}

impl fmt::Display for SigV4Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAmzDate(d) => {
                write!(f, "invalid x-amz-date (expected YYYYMMDDTHHMMSSZ): {d}")
            }
            Self::InvalidMethod(m) => write!(f, "invalid HTTP method: {m}"),
            Self::MissingHost => write!(f, "missing host header for SigV4 signing"),
            Self::TimestampOutOfRange => write!(f, "system timestamp out of supported range"),
            Self::BufferLimitExceeded {
                buffer,
                requested,
                limit,
            } => write!(
                f,
                "SigV4 buffer '{buffer}' limit exceeded: requested {requested} > max {limit}"
            ),
            Self::AllocationFailed { buffer, requested } => write!(
                f,
                "SigV4 buffer '{buffer}' allocation failed for {requested} bytes"
            ),
        }
    }
}

impl std::error::Error for SigV4Error {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedHeaders {
    pub authorization: String,
    pub amz_date: String,
    pub payload_hash: String,
    pub security_token: Option<String>,
    pub signed_header_names: String,
    pub signature: String,
}

impl SignedHeaders {
    pub fn as_header_pairs(&self, include_content_sha256: bool) -> Vec<(&'static str, &str)> {
        let mut pairs = Vec::with_capacity(4);
        pairs.push(("x-amz-date", self.amz_date.as_str()));
        if include_content_sha256 {
            pairs.push(("x-amz-content-sha256", self.payload_hash.as_str()));
        }
        if let Some(ref token) = self.security_token {
            pairs.push(("x-amz-security-token", token.as_str()));
        }
        pairs.push(("authorization", self.authorization.as_str()));
        pairs
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SignableRequest<'a> {
    pub method: &'a str,
    pub host: &'a str,
    pub path: &'a str,
    pub query: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub payload: &'a [u8],
    pub region: &'a str,
    pub service: &'a str,
    pub amz_date: &'a str,
    pub sign_payload_hash_header: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HeaderSpan {
    name_start: usize,
    name_end: usize,
    val_start: usize,
    val_end: usize,
    order: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct QuerySpan {
    key_start: usize,
    key_end: usize,
    val_start: usize,
    val_end: usize,
}

#[derive(Clone, Debug, Default)]
pub struct SigV4Scratch {
    pub authorization: String,
    pub amz_date: String,
    pub session_token: String,
    pub has_session_token: bool,
    pub content_sha256: String,
    pub signed_headers: String,
    pub signature: String,
    canonical_request: Vec<u8>,
    string_to_sign: Vec<u8>,
    header_text: String,
    header_entries: Vec<HeaderSpan>,
    query_decode_buf: Vec<u8>,
    query_encoded_buf: String,
    query_pairs: Vec<QuerySpan>,
}

impl SigV4Scratch {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.authorization.clear();
        self.amz_date.clear();
        self.session_token.clear();
        self.has_session_token = false;
        self.content_sha256.clear();
        self.signed_headers.clear();
        self.signature.clear();
        self.canonical_request.clear();
        self.string_to_sign.clear();
        self.header_text.clear();
        self.header_entries.clear();
        self.query_decode_buf.clear();
        self.query_encoded_buf.clear();
        self.query_pairs.clear();
    }

    #[must_use]
    pub fn authorization(&self) -> &str {
        self.authorization.as_str()
    }

    #[must_use]
    pub fn amz_date(&self) -> &str {
        self.amz_date.as_str()
    }

    #[must_use]
    pub fn session_token(&self) -> Option<&str> {
        if self.has_session_token {
            Some(self.session_token.as_str())
        } else {
            None
        }
    }

    #[must_use]
    pub fn content_sha256(&self) -> &str {
        self.content_sha256.as_str()
    }

    #[must_use]
    pub fn signed_headers(&self) -> &str {
        self.signed_headers.as_str()
    }

    #[must_use]
    pub fn signature(&self) -> &str {
        self.signature.as_str()
    }

    #[must_use]
    pub fn canonical_request(&self) -> &[u8] {
        self.canonical_request.as_slice()
    }

    #[must_use]
    pub fn string_to_sign(&self) -> &[u8] {
        self.string_to_sign.as_slice()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AmzDateCache {
    cached_secs: Option<u64>,
    buf: [u8; 16],
}

impl Default for AmzDateCache {
    fn default() -> Self {
        Self::new()
    }
}

impl AmzDateCache {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cached_secs: None,
            buf: [0u8; 16],
        }
    }

    pub fn format_unix_secs(&mut self, secs: u64) -> Result<&str, SigV4Error> {
        if self.cached_secs != Some(secs) {
            self.buf = format_amz_date_bytes(secs)?;
            self.cached_secs = Some(secs);
        }
        std::str::from_utf8(&self.buf).map_err(|_| SigV4Error::TimestampOutOfRange)
    }

    pub fn format_system_time(&mut self, time: SystemTime) -> Result<&str, SigV4Error> {
        let secs = time
            .duration_since(UNIX_EPOCH)
            .map_err(|_| SigV4Error::TimestampOutOfRange)?
            .as_secs();
        self.format_unix_secs(secs)
    }

    pub fn format_bytes(&mut self, time: SystemTime) -> Result<[u8; 16], SigV4Error> {
        let _ = self.format_system_time(time)?;
        Ok(self.buf)
    }

    pub fn now(&mut self) -> Result<&str, SigV4Error> {
        self.format_system_time(SystemTime::now())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SigningKeyCacheEntry {
    secret_fingerprint: [u8; 32],
    yyyymmdd: String,
    region: String,
    service: String,
    derived_key: [u8; 32],
}

#[derive(Clone, Debug, Default)]
pub struct SigningKeyCache {
    entries: Vec<SigningKeyCacheEntry>,
}

impl SigningKeyCache {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn get_or_derive(
        &mut self,
        secret_access_key: &str,
        yyyymmdd: &str,
        region: &str,
        service: &str,
    ) -> [u8; 32] {
        let secret_fingerprint = sha256(secret_access_key.as_bytes());
        for entry in self.entries.iter().take(MAX_CACHE_ENTRIES) {
            if entry.yyyymmdd == yyyymmdd
                && entry.service == service
                && entry.region == region
                && entry.secret_fingerprint == secret_fingerprint
            {
                return entry.derived_key;
            }
        }

        let derived = derive_signing_key(secret_access_key, yyyymmdd, region, service);
        if self.entries.len() >= MAX_CACHE_ENTRIES {
            self.entries.clear();
        }
        if self.entries.try_reserve(1).is_ok() {
            self.entries.push(SigningKeyCacheEntry {
                secret_fingerprint,
                yyyymmdd: yyyymmdd.to_owned(),
                region: region.to_owned(),
                service: service.to_owned(),
                derived_key: derived,
            });
        }
        derived
    }

    #[must_use]
    pub fn contains(
        &self,
        secret_access_key: &str,
        yyyymmdd: &str,
        region: &str,
        service: &str,
    ) -> bool {
        let secret_fingerprint = sha256(secret_access_key.as_bytes());
        for entry in self.entries.iter().take(MAX_CACHE_ENTRIES) {
            if entry.yyyymmdd == yyyymmdd
                && entry.service == service
                && entry.region == region
                && entry.secret_fingerprint == secret_fingerprint
            {
                return true;
            }
        }
        false
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[derive(Clone, Debug, Default)]
pub struct SigV4Signer {
    cache: SigningKeyCache,
}

impl SigV4Signer {
    #[must_use]
    pub fn new() -> Self {
        Self {
            cache: SigningKeyCache::new(),
        }
    }

    #[must_use]
    pub fn key_cache(&self) -> &SigningKeyCache {
        &self.cache
    }

    pub fn key_cache_mut(&mut self) -> &mut SigningKeyCache {
        &mut self.cache
    }

    pub fn sign_request_into(
        &mut self,
        creds: &Credentials,
        req: &SignableRequest<'_>,
        scratch: &mut SigV4Scratch,
    ) -> Result<(), SigV4Error> {
        let payload_hex_buf;
        let payload_hash = if req.payload.is_empty() {
            EMPTY_PAYLOAD_SHA256
        } else {
            payload_hex_buf = encode_lower_hex_32(&sha256(req.payload));
            std::str::from_utf8(&payload_hex_buf).unwrap_or(EMPTY_PAYLOAD_SHA256)
        };
        self.sign_with_payload_hash_into(
            creds,
            req.method,
            req.host,
            req.path,
            req.query,
            req.headers,
            payload_hash,
            req.region,
            req.service,
            req.amz_date,
            req.sign_payload_hash_header || req.service == "s3",
            scratch,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sign_with_payload_hash_into(
        &mut self,
        creds: &Credentials,
        method: &str,
        host: &str,
        path: &str,
        query: &str,
        extra_headers: &[(&str, &str)],
        payload_hash: &str,
        region: &str,
        service: &str,
        amz_date: &str,
        sign_payload_hash_header: bool,
        scratch: &mut SigV4Scratch,
    ) -> Result<(), SigV4Error> {
        if method.is_empty() {
            return Err(SigV4Error::InvalidMethod(method.to_owned()));
        }
        if host.is_empty() {
            return Err(SigV4Error::MissingHost);
        }
        let yyyymmdd = validate_amz_date(amz_date)?;

        scratch.clear();
        push_str_bounded(&mut scratch.amz_date, amz_date, 16, "amz_date")?;
        push_str_bounded(
            &mut scratch.content_sha256,
            payload_hash,
            64,
            "content_sha256",
        )?;
        if let Some(ref token) = creds.session_token {
            push_str_bounded(
                &mut scratch.session_token,
                token,
                MAX_SESSION_TOKEN_BYTES,
                "session_token",
            )?;
            scratch.has_session_token = true;
        }

        collect_headers_into(
            host,
            amz_date,
            payload_hash,
            creds.session_token.as_deref(),
            sign_payload_hash_header,
            extra_headers,
            &mut scratch.header_text,
            &mut scratch.header_entries,
        )?;
        build_canonical_request_into(method, service, path, query, payload_hash, scratch)?;

        let canonical_hash_buf = encode_lower_hex_32(&sha256(&scratch.canonical_request));
        build_string_to_sign_into(
            amz_date,
            yyyymmdd,
            region,
            service,
            &canonical_hash_buf,
            &mut scratch.string_to_sign,
        )?;

        let signing_key =
            self.cache
                .get_or_derive(&creds.secret_access_key, yyyymmdd, region, service);
        let sig_bytes = hmac_sha256(&signing_key, &scratch.string_to_sign);
        let sig_hex = encode_lower_hex_32(&sig_bytes);
        let sig_str = std::str::from_utf8(&sig_hex).map_err(|_| SigV4Error::TimestampOutOfRange)?;
        push_str_bounded(&mut scratch.signature, sig_str, 64, "signature")?;

        build_authorization_into(
            &creds.access_key_id,
            yyyymmdd,
            region,
            service,
            &scratch.signed_headers,
            sig_str,
            &mut scratch.authorization,
        )
    }

    pub fn sign_request(
        &mut self,
        creds: &Credentials,
        req: &SignableRequest<'_>,
    ) -> Result<SignedHeaders, SigV4Error> {
        let mut scratch = SigV4Scratch::new();
        self.sign_request_into(creds, req, &mut scratch)?;
        Ok(scratch_to_signed_headers(scratch))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn sign_with_payload_hash(
        &mut self,
        creds: &Credentials,
        method: &str,
        host: &str,
        path: &str,
        query: &str,
        extra_headers: &[(&str, &str)],
        payload_hash: &str,
        region: &str,
        service: &str,
        amz_date: &str,
        sign_payload_hash_header: bool,
    ) -> Result<SignedHeaders, SigV4Error> {
        let mut scratch = SigV4Scratch::new();
        self.sign_with_payload_hash_into(
            creds,
            method,
            host,
            path,
            query,
            extra_headers,
            payload_hash,
            region,
            service,
            amz_date,
            sign_payload_hash_header,
            &mut scratch,
        )?;
        Ok(scratch_to_signed_headers(scratch))
    }
}

fn scratch_to_signed_headers(scratch: SigV4Scratch) -> SignedHeaders {
    let security_token = if scratch.has_session_token {
        Some(scratch.session_token)
    } else {
        None
    };
    SignedHeaders {
        authorization: scratch.authorization,
        amz_date: scratch.amz_date,
        payload_hash: scratch.content_sha256,
        security_token,
        signed_header_names: scratch.signed_headers,
        signature: scratch.signature,
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_headers_into(
    host: &str,
    amz_date: &str,
    payload_hash: &str,
    session_token: Option<&str>,
    sign_payload_hash_header: bool,
    extra_headers: &[(&str, &str)],
    header_text: &mut String,
    header_entries: &mut Vec<HeaderSpan>,
) -> Result<(), SigV4Error> {
    let mut order: usize = 0;
    append_normalized_header(header_text, header_entries, "host", host, &mut order)?;
    append_raw_header(
        header_text,
        header_entries,
        "x-amz-date",
        amz_date,
        &mut order,
    )?;
    if sign_payload_hash_header {
        append_raw_header(
            header_text,
            header_entries,
            "x-amz-content-sha256",
            payload_hash,
            &mut order,
        )?;
    }
    if let Some(token) = session_token {
        append_normalized_header(
            header_text,
            header_entries,
            "x-amz-security-token",
            token,
            &mut order,
        )?;
    }

    for &(name, value) in extra_headers {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            continue;
        }
        let name_start = header_text.len();
        push_ascii_lowercase_bounded(header_text, trimmed, MAX_SCRATCH_TEXT_BYTES, "header_text")?;
        let name_end = header_text.len();
        let lower = header_text.get(name_start..name_end).unwrap_or("");
        if is_excluded_header(lower)
            || matches!(
                lower,
                "host" | "x-amz-date" | "x-amz-security-token" | "x-amz-content-sha256"
            )
        {
            header_text.truncate(name_start);
            continue;
        }
        let val_start = header_text.len();
        normalize_header_value_into(value, header_text, MAX_SCRATCH_TEXT_BYTES, "header_text")?;
        let val_end = header_text.len();
        reserve_vec(header_entries, 1, MAX_SIGNED_HEADER_COUNT, "header_entries")?;
        header_entries.push(HeaderSpan {
            name_start,
            name_end,
            val_start,
            val_end,
            order,
        });
        order = order.saturating_add(1);
    }

    header_entries.sort_unstable_by(|a, b| {
        let na = header_text.get(a.name_start..a.name_end).unwrap_or("");
        let nb = header_text.get(b.name_start..b.name_end).unwrap_or("");
        na.cmp(nb).then_with(|| a.order.cmp(&b.order))
    });
    Ok(())
}

fn append_normalized_header(
    header_text: &mut String,
    header_entries: &mut Vec<HeaderSpan>,
    lower_name: &str,
    value: &str,
    order: &mut usize,
) -> Result<(), SigV4Error> {
    let name_start = header_text.len();
    push_str_bounded(
        header_text,
        lower_name,
        MAX_SCRATCH_TEXT_BYTES,
        "header_text",
    )?;
    let name_end = header_text.len();
    let val_start = header_text.len();
    normalize_header_value_into(value, header_text, MAX_SCRATCH_TEXT_BYTES, "header_text")?;
    let val_end = header_text.len();
    reserve_vec(header_entries, 1, MAX_SIGNED_HEADER_COUNT, "header_entries")?;
    header_entries.push(HeaderSpan {
        name_start,
        name_end,
        val_start,
        val_end,
        order: *order,
    });
    *order = order.saturating_add(1);
    Ok(())
}

fn append_raw_header(
    header_text: &mut String,
    header_entries: &mut Vec<HeaderSpan>,
    lower_name: &str,
    value: &str,
    order: &mut usize,
) -> Result<(), SigV4Error> {
    let name_start = header_text.len();
    push_str_bounded(
        header_text,
        lower_name,
        MAX_SCRATCH_TEXT_BYTES,
        "header_text",
    )?;
    let name_end = header_text.len();
    let val_start = header_text.len();
    push_str_bounded(header_text, value, MAX_SCRATCH_TEXT_BYTES, "header_text")?;
    let val_end = header_text.len();
    reserve_vec(header_entries, 1, MAX_SIGNED_HEADER_COUNT, "header_entries")?;
    header_entries.push(HeaderSpan {
        name_start,
        name_end,
        val_start,
        val_end,
        order: *order,
    });
    *order = order.saturating_add(1);
    Ok(())
}

fn build_canonical_request_into(
    method: &str,
    service: &str,
    path: &str,
    query: &str,
    payload_hash: &str,
    scratch: &mut SigV4Scratch,
) -> Result<(), SigV4Error> {
    push_bytes_bounded(
        &mut scratch.canonical_request,
        method.as_bytes(),
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;
    push_bytes_bounded(
        &mut scratch.canonical_request,
        b"\n",
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;
    write_canonical_uri_into(service, path, &mut scratch.canonical_request)?;
    push_bytes_bounded(
        &mut scratch.canonical_request,
        b"\n",
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;
    write_canonical_query_into(
        query,
        &mut scratch.query_decode_buf,
        &mut scratch.query_encoded_buf,
        &mut scratch.query_pairs,
        &mut scratch.canonical_request,
    )?;
    push_bytes_bounded(
        &mut scratch.canonical_request,
        b"\n",
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;
    write_canonical_headers_and_signed_names(
        &scratch.header_text,
        &scratch.header_entries,
        &mut scratch.canonical_request,
        &mut scratch.signed_headers,
    )?;
    push_bytes_bounded(
        &mut scratch.canonical_request,
        b"\n",
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;
    push_bytes_bounded(
        &mut scratch.canonical_request,
        scratch.signed_headers.as_bytes(),
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;
    push_bytes_bounded(
        &mut scratch.canonical_request,
        b"\n",
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;
    push_bytes_bounded(
        &mut scratch.canonical_request,
        payload_hash.as_bytes(),
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )
}

fn write_canonical_headers_and_signed_names(
    header_text: &str,
    entries: &[HeaderSpan],
    canonical_request: &mut Vec<u8>,
    signed_headers: &mut String,
) -> Result<(), SigV4Error> {
    let mut prev_name: Option<&str> = None;
    for entry in entries.iter().take(MAX_SIGNED_HEADER_COUNT) {
        let name = header_text
            .get(entry.name_start..entry.name_end)
            .unwrap_or("");
        let val = header_text
            .get(entry.val_start..entry.val_end)
            .unwrap_or("");
        if prev_name == Some(name) {
            push_bytes_bounded(
                canonical_request,
                b",",
                MAX_CANONICAL_REQUEST_BYTES,
                "canonical_request",
            )?;
            push_bytes_bounded(
                canonical_request,
                val.as_bytes(),
                MAX_CANONICAL_REQUEST_BYTES,
                "canonical_request",
            )?;
        } else {
            if prev_name.is_some() {
                push_bytes_bounded(
                    canonical_request,
                    b"\n",
                    MAX_CANONICAL_REQUEST_BYTES,
                    "canonical_request",
                )?;
                push_str_bounded(
                    signed_headers,
                    ";",
                    MAX_SIGNED_HEADERS_BYTES,
                    "signed_headers",
                )?;
            }
            push_str_bounded(
                signed_headers,
                name,
                MAX_SIGNED_HEADERS_BYTES,
                "signed_headers",
            )?;
            push_bytes_bounded(
                canonical_request,
                name.as_bytes(),
                MAX_CANONICAL_REQUEST_BYTES,
                "canonical_request",
            )?;
            push_bytes_bounded(
                canonical_request,
                b":",
                MAX_CANONICAL_REQUEST_BYTES,
                "canonical_request",
            )?;
            push_bytes_bounded(
                canonical_request,
                val.as_bytes(),
                MAX_CANONICAL_REQUEST_BYTES,
                "canonical_request",
            )?;
            prev_name = Some(name);
        }
    }
    if prev_name.is_some() {
        push_bytes_bounded(
            canonical_request,
            b"\n",
            MAX_CANONICAL_REQUEST_BYTES,
            "canonical_request",
        )?;
    }
    Ok(())
}

fn build_string_to_sign_into(
    amz_date: &str,
    yyyymmdd: &str,
    region: &str,
    service: &str,
    canonical_hash_hex: &[u8; 64],
    out: &mut Vec<u8>,
) -> Result<(), SigV4Error> {
    let needed = 17usize
        .saturating_add(amz_date.len())
        .saturating_add(1)
        .saturating_add(yyyymmdd.len())
        .saturating_add(1)
        .saturating_add(region.len())
        .saturating_add(1)
        .saturating_add(service.len())
        .saturating_add(14)
        .saturating_add(canonical_hash_hex.len());
    reserve_bytes(out, needed, MAX_STRING_TO_SIGN_BYTES, "string_to_sign")?;
    out.extend_from_slice(b"AWS4-HMAC-SHA256\n");
    out.extend_from_slice(amz_date.as_bytes());
    out.push(b'\n');
    out.extend_from_slice(yyyymmdd.as_bytes());
    out.push(b'/');
    out.extend_from_slice(region.as_bytes());
    out.push(b'/');
    out.extend_from_slice(service.as_bytes());
    out.extend_from_slice(b"/aws4_request\n");
    out.extend_from_slice(canonical_hash_hex);
    Ok(())
}

fn build_authorization_into(
    access_key_id: &str,
    yyyymmdd: &str,
    region: &str,
    service: &str,
    signed_headers: &str,
    signature: &str,
    out: &mut String,
) -> Result<(), SigV4Error> {
    let needed = 28usize
        .saturating_add(access_key_id.len())
        .saturating_add(1)
        .saturating_add(yyyymmdd.len())
        .saturating_add(1)
        .saturating_add(region.len())
        .saturating_add(1)
        .saturating_add(service.len())
        .saturating_add(29)
        .saturating_add(signed_headers.len())
        .saturating_add(12)
        .saturating_add(signature.len());
    reserve_str(out, needed, MAX_AUTHORIZATION_BYTES, "authorization")?;
    out.push_str("AWS4-HMAC-SHA256 Credential=");
    out.push_str(access_key_id);
    out.push('/');
    out.push_str(yyyymmdd);
    out.push('/');
    out.push_str(region);
    out.push('/');
    out.push_str(service);
    out.push_str("/aws4_request, SignedHeaders=");
    out.push_str(signed_headers);
    out.push_str(", Signature=");
    out.push_str(signature);
    Ok(())
}

#[must_use]
pub fn is_excluded_header(lower_name: &str) -> bool {
    lower_name == "user-agent"
        || lower_name.starts_with("amz-sdk-")
        || matches!(
            lower_name,
            "authorization"
                | "connection"
                | "keep-alive"
                | "proxy-authenticate"
                | "proxy-authorization"
                | "te"
                | "trailers"
                | "transfer-encoding"
                | "upgrade"
                | "expect"
                | "accept-encoding"
                | "x-amzn-trace-id"
        )
}

#[must_use]
pub fn canonical_uri(service: &str, path: &str) -> String {
    if path.is_empty() {
        return "/".to_owned();
    }
    let mut buf = Vec::with_capacity(path.len().saturating_add(16));
    if write_canonical_uri_into(service, path, &mut buf).is_err() {
        return "/".to_owned();
    }
    String::from_utf8(buf).unwrap_or_else(|_| "/".to_owned())
}

fn write_canonical_uri_into(
    service: &str,
    path: &str,
    out: &mut Vec<u8>,
) -> Result<(), SigV4Error> {
    if path.is_empty() {
        return push_bytes_bounded(out, b"/", MAX_CANONICAL_REQUEST_BYTES, "canonical_request");
    }

    let bytes = path.as_bytes();
    let encoded_len = canonical_uri_encoded_len(service, bytes);
    reserve_bytes(
        out,
        encoded_len,
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;

    if !path.starts_with('/') {
        out.push(b'/');
    }

    if service == "s3" {
        let mut i: usize = 0;
        while let Some(&b) = bytes.get(i) {
            if b == b'%' {
                if let (Some(&h1), Some(&h2)) = (
                    bytes.get(i.saturating_add(1)),
                    bytes.get(i.saturating_add(2)),
                ) {
                    if h1.is_ascii_hexdigit() && h2.is_ascii_hexdigit() {
                        out.push(b'%');
                        out.push(h1.to_ascii_uppercase());
                        out.push(h2.to_ascii_uppercase());
                        i = i.saturating_add(3);
                        continue;
                    }
                }
            }
            if is_uri_unreserved(b) || b == b'/' {
                out.push(b);
            } else {
                push_percent_encoded_bytes(out, b);
            }
            i = i.saturating_add(1);
        }
    } else {
        for &b in bytes {
            if is_uri_unreserved(b) || b == b'/' {
                out.push(b);
            } else {
                push_percent_encoded_bytes(out, b);
            }
        }
    }
    Ok(())
}

fn canonical_uri_encoded_len(service: &str, bytes: &[u8]) -> usize {
    let mut len: usize = usize::from(bytes.first().copied() != Some(b'/'));
    if service == "s3" {
        let mut i: usize = 0;
        while let Some(&b) = bytes.get(i) {
            if b == b'%' {
                if let (Some(&h1), Some(&h2)) = (
                    bytes.get(i.saturating_add(1)),
                    bytes.get(i.saturating_add(2)),
                ) {
                    if h1.is_ascii_hexdigit() && h2.is_ascii_hexdigit() {
                        len = len.saturating_add(3);
                        i = i.saturating_add(3);
                        continue;
                    }
                }
            }
            let step: usize = if is_uri_unreserved(b) || b == b'/' {
                1
            } else {
                3
            };
            len = len.saturating_add(step);
            i = i.saturating_add(1);
        }
    } else {
        for &b in bytes {
            let step: usize = if is_uri_unreserved(b) || b == b'/' {
                1
            } else {
                3
            };
            len = len.saturating_add(step);
        }
    }
    len
}

#[must_use]
pub fn canonical_query_string(query: &str) -> String {
    let mut decode_buf = Vec::new();
    let mut encoded_buf = String::new();
    let mut pairs = Vec::new();
    let mut out = Vec::new();
    if write_canonical_query_into(
        query,
        &mut decode_buf,
        &mut encoded_buf,
        &mut pairs,
        &mut out,
    )
    .is_err()
    {
        return String::new();
    }
    String::from_utf8(out).unwrap_or_default()
}

fn write_canonical_query_into(
    query: &str,
    decode_buf: &mut Vec<u8>,
    encoded_buf: &mut String,
    pairs: &mut Vec<QuerySpan>,
    out: &mut Vec<u8>,
) -> Result<(), SigV4Error> {
    let trimmed = query.strip_prefix('?').unwrap_or(query);
    if trimmed.is_empty() {
        return Ok(());
    }

    encoded_buf.clear();
    pairs.clear();

    for segment in trimmed.split('&') {
        if segment.is_empty() {
            continue;
        }
        let (raw_k, raw_v) = match segment.split_once('=') {
            Some((k, v)) => (k, v),
            None => (segment, ""),
        };

        decode_buf.clear();
        percent_decode_into(raw_k, decode_buf)?;
        let key_start = encoded_buf.len();
        uri_encode_bytes_into(decode_buf, true, encoded_buf)?;
        let key_end = encoded_buf.len();

        decode_buf.clear();
        percent_decode_into(raw_v, decode_buf)?;
        let val_start = encoded_buf.len();
        uri_encode_bytes_into(decode_buf, true, encoded_buf)?;
        let val_end = encoded_buf.len();

        reserve_vec(pairs, 1, MAX_QUERY_PARAM_COUNT, "query_pairs")?;
        pairs.push(QuerySpan {
            key_start,
            key_end,
            val_start,
            val_end,
        });
    }

    pairs.sort_unstable_by(|a, b| {
        let ka = encoded_buf.get(a.key_start..a.key_end).unwrap_or("");
        let kb = encoded_buf.get(b.key_start..b.key_end).unwrap_or("");
        let va = encoded_buf.get(a.val_start..a.val_end).unwrap_or("");
        let vb = encoded_buf.get(b.val_start..b.val_end).unwrap_or("");
        (ka, va).cmp(&(kb, vb))
    });

    let sep_len = pairs.len().saturating_mul(2);
    let total_len = encoded_buf.len().saturating_add(sep_len);
    reserve_bytes(
        out,
        total_len,
        MAX_CANONICAL_REQUEST_BYTES,
        "canonical_request",
    )?;
    for (idx, pair) in pairs.iter().take(MAX_QUERY_PARAM_COUNT).enumerate() {
        if idx > 0 {
            out.push(b'&');
        }
        let k = encoded_buf.get(pair.key_start..pair.key_end).unwrap_or("");
        let v = encoded_buf.get(pair.val_start..pair.val_end).unwrap_or("");
        out.extend_from_slice(k.as_bytes());
        out.push(b'=');
        out.extend_from_slice(v.as_bytes());
    }
    Ok(())
}

#[must_use]
pub fn canonical_query_from_pairs(pairs: &[(&str, &str)]) -> String {
    if pairs.is_empty() {
        return String::new();
    }
    let mut encoded: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| {
            (
                uri_encode_bytes(k.as_bytes(), true),
                uri_encode_bytes(v.as_bytes(), true),
            )
        })
        .collect();
    encoded.sort_unstable();

    let mut out = String::new();
    for (idx, (k, v)) in encoded.iter().enumerate() {
        if idx > 0 {
            out.push('&');
        }
        out.push_str(k);
        out.push('=');
        out.push_str(v);
    }
    out
}

pub fn format_amz_date(time: SystemTime) -> Result<String, SigV4Error> {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map_err(|_| SigV4Error::TimestampOutOfRange)?
        .as_secs();
    let bytes = format_amz_date_bytes(secs)?;
    String::from_utf8(bytes.to_vec()).map_err(|_| SigV4Error::TimestampOutOfRange)
}

fn format_amz_date_bytes(secs: u64) -> Result<[u8; 16], SigV4Error> {
    let days_u64 = secs
        .checked_div(86_400)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let days = i64::try_from(days_u64).map_err(|_| SigV4Error::TimestampOutOfRange)?;
    let sod = secs
        .checked_rem(86_400)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let hour = u32::try_from(sod.checked_div(3_600).unwrap_or(0))
        .map_err(|_| SigV4Error::TimestampOutOfRange)?;
    let minute = u32::try_from(
        sod.checked_rem(3_600)
            .unwrap_or(0)
            .checked_div(60)
            .unwrap_or(0),
    )
    .map_err(|_| SigV4Error::TimestampOutOfRange)?;
    let second = u32::try_from(sod.checked_rem(60).unwrap_or(0))
        .map_err(|_| SigV4Error::TimestampOutOfRange)?;

    let (year_i64, month, day) = civil_from_days(days)?;
    if !(0..=9999).contains(&year_i64) {
        return Err(SigV4Error::TimestampOutOfRange);
    }
    let year = u32::try_from(year_i64).map_err(|_| SigV4Error::TimestampOutOfRange)?;

    Ok([
        ascii_digit(year.checked_div(1000).unwrap_or(0)),
        ascii_digit(year.checked_div(100).unwrap_or(0)),
        ascii_digit(year.checked_div(10).unwrap_or(0)),
        ascii_digit(year),
        ascii_digit(month.checked_div(10).unwrap_or(0)),
        ascii_digit(month),
        ascii_digit(day.checked_div(10).unwrap_or(0)),
        ascii_digit(day),
        b'T',
        ascii_digit(hour.checked_div(10).unwrap_or(0)),
        ascii_digit(hour),
        ascii_digit(minute.checked_div(10).unwrap_or(0)),
        ascii_digit(minute),
        ascii_digit(second.checked_div(10).unwrap_or(0)),
        ascii_digit(second),
        b'Z',
    ])
}

#[inline]
fn ascii_digit(value: u32) -> u8 {
    let d = u8::try_from(value.checked_rem(10).unwrap_or(0)).unwrap_or(0);
    b'0'.wrapping_add(d)
}

#[must_use]
pub fn derive_signing_key(
    secret_access_key: &str,
    yyyymmdd: &str,
    region: &str,
    service: &str,
) -> [u8; 32] {
    let k_date = hmac_sha256_prefixed(b"AWS4", secret_access_key.as_bytes(), yyyymmdd.as_bytes());
    let k_region = hmac_sha256(&k_date, region.as_bytes());
    let k_service = hmac_sha256(&k_region, service.as_bytes());
    hmac_sha256(&k_service, b"aws4_request")
}

#[must_use]
pub fn hex_sha256(data: &[u8]) -> String {
    if data.is_empty() {
        return EMPTY_PAYLOAD_SHA256.to_owned();
    }
    to_lower_hex(&sha256(data))
}

#[inline]
const fn lower_hex_nibble(nibble: u8) -> u8 {
    let n = nibble & 0x0f;
    if n < 10 {
        b'0'.wrapping_add(n)
    } else {
        b'a'.wrapping_add(n.wrapping_sub(10))
    }
}

#[inline]
const fn upper_hex_nibble(nibble: u8) -> u8 {
    let n = nibble & 0x0f;
    if n < 10 {
        b'0'.wrapping_add(n)
    } else {
        b'A'.wrapping_add(n.wrapping_sub(10))
    }
}

fn encode_lower_hex_32(digest: &[u8; 32]) -> [u8; 64] {
    let mut out = [0u8; 64];
    for (pair, &byte) in out.chunks_exact_mut(2).zip(digest.iter()) {
        if let [hi, lo] = pair {
            *hi = lower_hex_nibble(byte >> 4);
            *lo = lower_hex_nibble(byte);
        }
    }
    out
}

fn to_lower_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for &b in bytes {
        out.push(char::from(lower_hex_nibble(b >> 4)));
        out.push(char::from(lower_hex_nibble(b)));
    }
    out
}

fn validate_amz_date(amz_date: &str) -> Result<&str, SigV4Error> {
    let Some(bytes): Option<&[u8; 16]> = amz_date.as_bytes().try_into().ok() else {
        return Err(SigV4Error::InvalidAmzDate(amz_date.to_owned()));
    };
    let [
        d0,
        d1,
        d2,
        d3,
        d4,
        d5,
        d6,
        d7,
        t_sep,
        h0,
        h1,
        m0,
        m1,
        s0,
        s1,
        z_sep,
    ] = bytes;
    let valid = d0.is_ascii_digit()
        && d1.is_ascii_digit()
        && d2.is_ascii_digit()
        && d3.is_ascii_digit()
        && d4.is_ascii_digit()
        && d5.is_ascii_digit()
        && d6.is_ascii_digit()
        && d7.is_ascii_digit()
        && *t_sep == b'T'
        && h0.is_ascii_digit()
        && h1.is_ascii_digit()
        && m0.is_ascii_digit()
        && m1.is_ascii_digit()
        && s0.is_ascii_digit()
        && s1.is_ascii_digit()
        && *z_sep == b'Z';
    if !valid {
        return Err(SigV4Error::InvalidAmzDate(amz_date.to_owned()));
    }
    amz_date
        .get(..8)
        .ok_or_else(|| SigV4Error::InvalidAmzDate(amz_date.to_owned()))
}

fn normalize_header_value_into(
    value: &str,
    out: &mut String,
    limit: usize,
    name: &'static str,
) -> Result<(), SigV4Error> {
    let trimmed = value.trim();
    reserve_str(out, trimmed.len(), limit, name)?;
    let mut prev_space = false;
    for ch in trimmed.chars() {
        if ch.is_ascii_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    Ok(())
}

fn push_ascii_lowercase_bounded(
    out: &mut String,
    input: &str,
    limit: usize,
    name: &'static str,
) -> Result<(), SigV4Error> {
    reserve_str(out, input.len(), limit, name)?;
    for ch in input.chars() {
        out.push(ch.to_ascii_lowercase());
    }
    Ok(())
}

#[inline]
const fn is_uri_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~')
}

#[inline]
fn push_percent_encoded_bytes(out: &mut Vec<u8>, b: u8) {
    out.push(b'%');
    out.push(upper_hex_nibble(b >> 4));
    out.push(upper_hex_nibble(b));
}

#[inline]
fn push_percent_encoded_str(out: &mut String, b: u8) {
    out.push('%');
    out.push(char::from(upper_hex_nibble(b >> 4)));
    out.push(char::from(upper_hex_nibble(b)));
}

fn uri_encode_bytes(input: &[u8], encode_slash: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input {
        if is_uri_unreserved(b) || (!encode_slash && b == b'/') {
            out.push(char::from(b));
        } else {
            push_percent_encoded_str(&mut out, b);
        }
    }
    out
}

fn uri_encode_bytes_into(
    input: &[u8],
    encode_slash: bool,
    out: &mut String,
) -> Result<(), SigV4Error> {
    let mut needed: usize = 0;
    for &b in input {
        let step: usize = if is_uri_unreserved(b) || (!encode_slash && b == b'/') {
            1
        } else {
            3
        };
        needed = needed.saturating_add(step);
    }
    reserve_str(out, needed, MAX_SCRATCH_TEXT_BYTES, "query_encoded_buf")?;
    for &b in input {
        if is_uri_unreserved(b) || (!encode_slash && b == b'/') {
            out.push(char::from(b));
        } else {
            push_percent_encoded_str(out, b);
        }
    }
    Ok(())
}

fn percent_decode_into(input: &str, out: &mut Vec<u8>) -> Result<(), SigV4Error> {
    let bytes = input.as_bytes();
    reserve_bytes(out, bytes.len(), MAX_SCRATCH_TEXT_BYTES, "query_decode_buf")?;
    let mut i: usize = 0;
    while let Some(&b) = bytes.get(i) {
        if b == b'%' {
            if let (Some(&h1), Some(&h2)) = (
                bytes.get(i.saturating_add(1)),
                bytes.get(i.saturating_add(2)),
            ) {
                if let (Some(hi), Some(lo)) = (hex_val(h1), hex_val(h2)) {
                    out.push((hi << 4) | lo);
                    i = i.saturating_add(3);
                    continue;
                }
            }
        }
        out.push(b);
        i = i.saturating_add(1);
    }
    Ok(())
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b.wrapping_sub(b'0')),
        b'a'..=b'f' => Some(b.wrapping_sub(b'a').wrapping_add(10)),
        b'A'..=b'F' => Some(b.wrapping_sub(b'A').wrapping_add(10)),
        _ => None,
    }
}

fn civil_from_days(z: i64) -> Result<(i64, u32, u32), SigV4Error> {
    let z = z
        .checked_add(719_468)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let era_num = if z >= 0 {
        z
    } else {
        z.checked_sub(146_096)
            .ok_or(SigV4Error::TimestampOutOfRange)?
    };
    let era = era_num
        .checked_div(146_097)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let era_days = era
        .checked_mul(146_097)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let doe_i64 = z
        .checked_sub(era_days)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let doe = u64::try_from(doe_i64).map_err(|_| SigV4Error::TimestampOutOfRange)?;
    let yoe = doe
        .saturating_sub(doe.checked_div(1_460).unwrap_or(0))
        .saturating_add(doe.checked_div(36_524).unwrap_or(0))
        .saturating_sub(doe.checked_div(146_096).unwrap_or(0))
        .checked_div(365)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let yoe_i64 = i64::try_from(yoe).map_err(|_| SigV4Error::TimestampOutOfRange)?;
    let y = era
        .checked_mul(400)
        .and_then(|e| e.checked_add(yoe_i64))
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let days_in_yoe = yoe
        .saturating_mul(365)
        .saturating_add(yoe.checked_div(4).unwrap_or(0))
        .saturating_sub(yoe.checked_div(100).unwrap_or(0));
    let doy = doe.saturating_sub(days_in_yoe);
    let mp = doy
        .saturating_mul(5)
        .saturating_add(2)
        .checked_div(153)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let d_offset = mp
        .saturating_mul(153)
        .saturating_add(2)
        .checked_div(5)
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let d = doy.saturating_sub(d_offset).saturating_add(1);
    let m = if mp < 10 {
        mp.saturating_add(3)
    } else {
        mp.saturating_sub(9)
    };
    let year = y
        .checked_add(i64::from(m <= 2))
        .ok_or(SigV4Error::TimestampOutOfRange)?;
    let month = u32::try_from(m).map_err(|_| SigV4Error::TimestampOutOfRange)?;
    let day = u32::try_from(d).map_err(|_| SigV4Error::TimestampOutOfRange)?;
    Ok((year, month, day))
}

fn reserve_bytes(
    buf: &mut Vec<u8>,
    additional: usize,
    limit: usize,
    name: &'static str,
) -> Result<(), SigV4Error> {
    let required = buf
        .len()
        .checked_add(additional)
        .ok_or(SigV4Error::BufferLimitExceeded {
            buffer: name,
            requested: usize::MAX,
            limit,
        })?;
    if required > limit {
        return Err(SigV4Error::BufferLimitExceeded {
            buffer: name,
            requested: required,
            limit,
        });
    }
    if buf.capacity() < required {
        buf.try_reserve(additional)
            .map_err(|_| SigV4Error::AllocationFailed {
                buffer: name,
                requested: required,
            })?;
    }
    Ok(())
}

fn reserve_str(
    buf: &mut String,
    additional: usize,
    limit: usize,
    name: &'static str,
) -> Result<(), SigV4Error> {
    let required = buf
        .len()
        .checked_add(additional)
        .ok_or(SigV4Error::BufferLimitExceeded {
            buffer: name,
            requested: usize::MAX,
            limit,
        })?;
    if required > limit {
        return Err(SigV4Error::BufferLimitExceeded {
            buffer: name,
            requested: required,
            limit,
        });
    }
    if buf.capacity() < required {
        buf.try_reserve(additional)
            .map_err(|_| SigV4Error::AllocationFailed {
                buffer: name,
                requested: required,
            })?;
    }
    Ok(())
}

fn reserve_vec<T>(
    buf: &mut Vec<T>,
    additional: usize,
    limit: usize,
    name: &'static str,
) -> Result<(), SigV4Error> {
    let required = buf
        .len()
        .checked_add(additional)
        .ok_or(SigV4Error::BufferLimitExceeded {
            buffer: name,
            requested: usize::MAX,
            limit,
        })?;
    if required > limit {
        return Err(SigV4Error::BufferLimitExceeded {
            buffer: name,
            requested: required,
            limit,
        });
    }
    if buf.capacity() < required {
        buf.try_reserve(additional)
            .map_err(|_| SigV4Error::AllocationFailed {
                buffer: name,
                requested: required,
            })?;
    }
    Ok(())
}

fn push_bytes_bounded(
    buf: &mut Vec<u8>,
    data: &[u8],
    limit: usize,
    name: &'static str,
) -> Result<(), SigV4Error> {
    reserve_bytes(buf, data.len(), limit, name)?;
    buf.extend_from_slice(data);
    Ok(())
}

fn push_str_bounded(
    buf: &mut String,
    data: &str,
    limit: usize,
    name: &'static str,
) -> Result<(), SigV4Error> {
    reserve_str(buf, data.len(), limit, name)?;
    buf.push_str(data);
    Ok(())
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

struct Sha256State {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bytes: u64,
}

impl Sha256State {
    const fn new() -> Self {
        Self {
            state: SHA256_H0,
            buf: [0u8; 64],
            buf_len: 0,
            total_bytes: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bytes = self
            .total_bytes
            .wrapping_add(u64::try_from(data.len()).unwrap_or(u64::MAX));

        if self.buf_len > 0 {
            let need = 64usize.saturating_sub(self.buf_len);
            let take = data.len().min(need);
            let end = self.buf_len.saturating_add(take);
            if let (Some(dst), Some(src)) = (self.buf.get_mut(self.buf_len..end), data.get(..take))
            {
                dst.copy_from_slice(src);
                self.buf_len = end;
            }
            data = data.get(take..).unwrap_or(&[]);
            if self.buf_len == 64 {
                let block = self.buf;
                sha256_compress(&mut self.state, &block);
                self.buf_len = 0;
            }
        }

        let chunks = data.chunks_exact(64);
        let rem = chunks.remainder();
        for chunk in chunks {
            if let Ok(block) = <&[u8; 64]>::try_from(chunk) {
                sha256_compress(&mut self.state, block);
            }
        }

        if !rem.is_empty() {
            if let Some(dst) = self.buf.get_mut(..rem.len()) {
                dst.copy_from_slice(rem);
                self.buf_len = rem.len();
            }
        }
    }

    fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.total_bytes.wrapping_mul(8);
        let mut pad = [0u8; 128];
        if let (Some(dst), Some(src)) = (pad.get_mut(..self.buf_len), self.buf.get(..self.buf_len))
        {
            dst.copy_from_slice(src);
        }
        if let Some(marker) = pad.get_mut(self.buf_len) {
            *marker = 0x80;
        }

        let pad_len: usize = if self.buf_len < 56 { 64 } else { 128 };
        let len_start = pad_len.saturating_sub(8);
        if let Some(len_dst) = pad.get_mut(len_start..pad_len) {
            len_dst.copy_from_slice(&bit_len.to_be_bytes());
        }

        if let Some(first_slice) = pad.get(..64) {
            if let Ok(first) = <&[u8; 64]>::try_from(first_slice) {
                sha256_compress(&mut self.state, first);
            }
        }
        if pad_len == 128 {
            if let Some(second_slice) = pad.get(64..128) {
                if let Ok(second) = <&[u8; 64]>::try_from(second_slice) {
                    sha256_compress(&mut self.state, second);
                }
            }
        }

        let mut out = [0u8; 32];
        for (chunk, word) in out.chunks_exact_mut(4).zip(self.state.iter()) {
            chunk.copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

#[must_use]
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256State::new();
    hasher.update(data);
    hasher.finalize()
}

fn sha256_compress(state: &mut [u32; 8], block: &[u8; 64]) {
    let mut w = [0u32; 64];
    for (slot, chunk) in w.iter_mut().take(16).zip(block.chunks_exact(4)) {
        if let [b0, b1, b2, b3] = chunk {
            *slot = u32::from_be_bytes([*b0, *b1, *b2, *b3]);
        }
    }
    for i in 16..64usize {
        let w_m15 = w.get(i.saturating_sub(15)).copied().unwrap_or(0);
        let w_m2 = w.get(i.saturating_sub(2)).copied().unwrap_or(0);
        let w_m16 = w.get(i.saturating_sub(16)).copied().unwrap_or(0);
        let w_m7 = w.get(i.saturating_sub(7)).copied().unwrap_or(0);
        let s0 = w_m15.rotate_right(7) ^ w_m15.rotate_right(18) ^ (w_m15 >> 3);
        let s1 = w_m2.rotate_right(17) ^ w_m2.rotate_right(19) ^ (w_m2 >> 10);
        if let Some(slot) = w.get_mut(i) {
            *slot = w_m16.wrapping_add(s0).wrapping_add(w_m7).wrapping_add(s1);
        }
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;

    for (&k, &wi) in SHA256_K.iter().zip(w.iter()) {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let temp1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(k)
            .wrapping_add(wi);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let temp2 = s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(temp1);
        d = c;
        c = b;
        b = a;
        a = temp1.wrapping_add(temp2);
    }

    let [s0, s1, s2, s3, s4, s5, s6, s7] = state;
    *s0 = s0.wrapping_add(a);
    *s1 = s1.wrapping_add(b);
    *s2 = s2.wrapping_add(c);
    *s3 = s3.wrapping_add(d);
    *s4 = s4.wrapping_add(e);
    *s5 = s5.wrapping_add(f);
    *s6 = s6.wrapping_add(g);
    *s7 = s7.wrapping_add(h);
}

#[must_use]
pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    hmac_sha256_prefixed(&[], key, data)
}

fn hmac_sha256_prefixed(key_prefix: &[u8], key_rest: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    let total_key_len = key_prefix.len().saturating_add(key_rest.len());
    if total_key_len > 64 {
        let mut kh = Sha256State::new();
        kh.update(key_prefix);
        kh.update(key_rest);
        let hashed = kh.finalize();
        if let Some(dst) = key_block.get_mut(..32) {
            dst.copy_from_slice(&hashed);
        }
    } else {
        if let Some(dst) = key_block.get_mut(..key_prefix.len()) {
            dst.copy_from_slice(key_prefix);
        }
        if let Some(dst) = key_block.get_mut(key_prefix.len()..total_key_len) {
            dst.copy_from_slice(key_rest);
        }
    }

    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for ((ip, op), &kb) in ipad.iter_mut().zip(opad.iter_mut()).zip(key_block.iter()) {
        *ip ^= kb;
        *op ^= kb;
    }

    let mut inner = Sha256State::new();
    inner.update(&ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256State::new();
    outer.update(&opad);
    outer.update(&inner_hash);
    outer.finalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_payload_sha256_matches_computed_digest() {
        let computed = to_lower_hex(&sha256(b""));
        assert_eq!(computed, EMPTY_PAYLOAD_SHA256);
        assert_eq!(hex_sha256(b""), EMPTY_PAYLOAD_SHA256);
    }

    #[test]
    fn aws_sigv4_iam_list_users_test_vector() {
        let creds = Credentials::new(
            "AKIDEXAMPLE",
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
            None,
        );
        let mut signer = SigV4Signer::new();
        let signed = signer
            .sign_request(
                &creds,
                &SignableRequest {
                    method: "GET",
                    host: "iam.amazonaws.com",
                    path: "/",
                    query: "Action=ListUsers&Version=2010-05-08",
                    headers: &[(
                        "Content-Type",
                        "application/x-www-form-urlencoded; charset=utf-8",
                    )],
                    payload: b"",
                    region: "us-east-1",
                    service: "iam",
                    amz_date: "20150830T123600Z",
                    sign_payload_hash_header: false,
                },
            )
            .unwrap();

        assert_eq!(signed.signed_header_names, "content-type;host;x-amz-date");
        assert_eq!(
            signed.signature,
            "5d672d79c15b13162d9279b0855cfba6789a8edb4c82c400e06b5924a6f2b5d7"
        );
        assert_eq!(
            signed.authorization,
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/iam/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=5d672d79c15b13162d9279b0855cfba6789a8edb4c82c400e06b5924a6f2b5d7"
        );
    }

    #[test]
    fn aws_sigv4_s3_get_object_test_vector() {
        let creds = Credentials::new(
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            None,
        );
        let mut signer = SigV4Signer::new();
        let signed = signer
            .sign_request(
                &creds,
                &SignableRequest {
                    method: "GET",
                    host: "examplebucket.s3.amazonaws.com",
                    path: "/test.txt",
                    query: "",
                    headers: &[("Range", "bytes=0-9")],
                    payload: b"",
                    region: "us-east-1",
                    service: "s3",
                    amz_date: "20130524T000000Z",
                    sign_payload_hash_header: true,
                },
            )
            .unwrap();

        assert_eq!(
            signed.signed_header_names,
            "host;range;x-amz-content-sha256;x-amz-date"
        );
        assert_eq!(
            signed.signature,
            "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn canonical_uri_handles_s3_vs_non_s3_double_encoding() {
        assert_eq!(canonical_uri("ec2", "/a%20b/c"), "/a%2520b/c");
        assert_eq!(
            canonical_uri("lambda", "/2015-03-31/functions/arn%3Aaws"),
            "/2015-03-31/functions/arn%253Aaws"
        );

        assert_eq!(canonical_uri("s3", "/a%20b/c%2fd"), "/a%20b/c%2Fd");
        assert_eq!(canonical_uri("s3", "/my file.txt"), "/my%20file.txt");
        assert_eq!(canonical_uri("s3", ""), "/");
    }

    #[test]
    fn canonical_query_sorts_and_encodes() {
        assert_eq!(
            canonical_query_string("b=2&a=hello%20world&a=1&empty"),
            "a=1&a=hello%20world&b=2&empty="
        );
        assert_eq!(
            canonical_query_from_pairs(&[("prefix", "a/b"), ("list-type", "2")]),
            "list-type=2&prefix=a%2Fb"
        );
    }

    #[test]
    fn never_signs_user_agent_or_amz_sdk_headers() {
        let creds = Credentials::new("AKIDEXAMPLE", "SECRETEXAMPLE", Some("TOK".to_owned()));
        let mut signer = SigV4Signer::new();
        let signed = signer
            .sign_request(
                &creds,
                &SignableRequest {
                    method: "POST",
                    host: "sts.us-east-1.amazonaws.com",
                    path: "/",
                    query: "",
                    headers: &[
                        ("User-Agent", "aws-inventory-uring/0.1"),
                        ("amz-sdk-invocation-id", "1234-5678"),
                        ("Amz-Sdk-Request", "attempt=1"),
                        (
                            "X-Amz-Target",
                            "AWSSecurityTokenServiceV20110615.GetCallerIdentity",
                        ),
                    ],
                    payload: b"Action=GetCallerIdentity&Version=2011-06-15",
                    region: "us-east-1",
                    service: "sts",
                    amz_date: "20261214T223353Z",
                    sign_payload_hash_header: false,
                },
            )
            .unwrap();

        assert!(!signed.signed_header_names.contains("user-agent"));
        assert!(!signed.signed_header_names.contains("amz-sdk-"));
        assert_eq!(
            signed.signed_header_names,
            "host;x-amz-date;x-amz-security-token;x-amz-target"
        );
    }

    #[test]
    fn signing_key_cache_reuses_and_isolates_by_day_region_service_and_secret() {
        let mut cache = SigningKeyCache::new();
        assert!(cache.is_empty());

        let k1 = cache.get_or_derive("secret-a", "20261214", "us-east-1", "ec2");
        assert_eq!(cache.len(), 1);
        assert!(cache.contains("secret-a", "20261214", "us-east-1", "ec2"));

        let k1_again = cache.get_or_derive("secret-a", "20261214", "us-east-1", "ec2");
        assert_eq!(k1, k1_again);
        assert_eq!(cache.len(), 1);

        let k_other_day = cache.get_or_derive("secret-a", "20261215", "us-east-1", "ec2");
        assert_ne!(k1, k_other_day);
        assert_eq!(cache.len(), 2);

        let k_other_secret = cache.get_or_derive("secret-b", "20261214", "us-east-1", "ec2");
        assert_ne!(k1, k_other_secret);
        assert_eq!(cache.len(), 3);
    }

    #[test]
    fn formats_amz_date() {
        let ts = UNIX_EPOCH + std::time::Duration::from_secs(1_440_938_160);
        assert_eq!(format_amz_date(ts).unwrap(), "20150830T123600Z");
    }

    #[test]
    fn amz_date_cache_formats_stack_buffer_and_caches_per_second() {
        let mut cache = AmzDateCache::new();
        let ts1 = UNIX_EPOCH + std::time::Duration::from_secs(1_440_938_160);
        let ts1_same_sec = ts1 + std::time::Duration::from_millis(750);
        let ts2 = UNIX_EPOCH + std::time::Duration::from_secs(1_440_938_161);

        assert_eq!(cache.format_system_time(ts1).unwrap(), "20150830T123600Z");
        assert_eq!(
            cache.format_system_time(ts1_same_sec).unwrap(),
            "20150830T123600Z"
        );
        assert_eq!(cache.format_bytes(ts1).unwrap(), *b"20150830T123600Z");
        assert_eq!(cache.format_system_time(ts2).unwrap(), "20150830T123601Z");
        assert_eq!(
            cache.format_unix_secs(1_440_938_161).unwrap(),
            "20150830T123601Z"
        );
    }

    #[test]
    fn sign_request_into_matches_sign_request_across_reused_scratch() {
        let creds_no_token = Credentials::new(
            "AKIDEXAMPLE",
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
            None,
        );
        let creds_with_token = Credentials::new(
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            Some("FwoGZXIvYXdzEBYaDExampleSessionToken".to_owned()),
        );

        let requests: Vec<(&Credentials, SignableRequest<'_>)> = vec![
            (
                &creds_no_token,
                SignableRequest {
                    method: "GET",
                    host: "iam.amazonaws.com",
                    path: "/",
                    query: "Action=ListUsers&Version=2010-05-08",
                    headers: &[(
                        "Content-Type",
                        "application/x-www-form-urlencoded; charset=utf-8",
                    )],
                    payload: b"",
                    region: "us-east-1",
                    service: "iam",
                    amz_date: "20150830T123600Z",
                    sign_payload_hash_header: false,
                },
            ),
            (
                &creds_with_token,
                SignableRequest {
                    method: "POST",
                    host: "sts.us-east-1.amazonaws.com",
                    path: "/a%20b/c",
                    query: "b=2&a=hello%20world&a=1&empty",
                    headers: &[
                        ("X-Custom", "  first   value "),
                        ("x-custom", "second"),
                        ("User-Agent", "ignored/1.0"),
                        ("amz-sdk-request", "attempt=1"),
                    ],
                    payload: b"Action=GetCallerIdentity&Version=2011-06-15",
                    region: "us-east-1",
                    service: "sts",
                    amz_date: "20261214T223353Z",
                    sign_payload_hash_header: true,
                },
            ),
            (
                &creds_no_token,
                SignableRequest {
                    method: "GET",
                    host: "examplebucket.s3.amazonaws.com",
                    path: "/my file/test%2f1.txt",
                    query: "list-type=2&prefix=a%2Fb",
                    headers: &[("Range", "bytes=0-9")],
                    payload: b"",
                    region: "us-east-1",
                    service: "s3",
                    amz_date: "20130524T000000Z",
                    sign_payload_hash_header: true,
                },
            ),
        ];

        let mut signer_alloc = SigV4Signer::new();
        let mut signer_scratch = SigV4Signer::new();
        let mut scratch = SigV4Scratch::new();

        for _pass in 0..3 {
            for (creds, req) in &requests {
                let expected = signer_alloc.sign_request(creds, req).unwrap();
                signer_scratch
                    .sign_request_into(creds, req, &mut scratch)
                    .unwrap();

                assert_eq!(
                    scratch.authorization.as_bytes(),
                    expected.authorization.as_bytes()
                );
                assert_eq!(scratch.amz_date, expected.amz_date);
                assert_eq!(scratch.content_sha256, expected.payload_hash);
                assert_eq!(scratch.session_token(), expected.security_token.as_deref());
                assert_eq!(scratch.signed_headers, expected.signed_header_names);
                assert_eq!(scratch.signature, expected.signature);
            }
        }
    }

    #[test]
    fn sign_request_into_warm_calls_do_not_reallocate_scratch() {
        let creds = Credentials::new(
            "AKIDEXAMPLE",
            "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY",
            Some("SESSIONTOKEN123456".to_owned()),
        );
        let req = SignableRequest {
            method: "POST",
            host: "ec2.us-east-1.amazonaws.com",
            path: "/",
            query: "Action=DescribeInstances&Version=2016-11-15",
            headers: &[("Content-Type", "application/x-www-form-urlencoded")],
            payload: b"MaxResults=100",
            region: "us-east-1",
            service: "ec2",
            amz_date: "20261215T001111Z",
            sign_payload_hash_header: true,
        };

        let mut signer = SigV4Signer::new();
        let mut scratch = SigV4Scratch::new();

        signer
            .sign_request_into(&creds, &req, &mut scratch)
            .unwrap();
        let expected_auth = scratch.authorization.clone();

        let auth_cap = scratch.authorization.capacity();
        let auth_ptr = scratch.authorization.as_ptr();
        let canon_cap = scratch.canonical_request.capacity();
        let canon_ptr = scratch.canonical_request.as_ptr();
        let sts_cap = scratch.string_to_sign.capacity();
        let sts_ptr = scratch.string_to_sign.as_ptr();
        let sh_cap = scratch.signed_headers.capacity();
        let sh_ptr = scratch.signed_headers.as_ptr();
        let tok_cap = scratch.session_token.capacity();
        let tok_ptr = scratch.session_token.as_ptr();
        let sha_cap = scratch.content_sha256.capacity();
        let sha_ptr = scratch.content_sha256.as_ptr();

        for _ in 0..10 {
            signer
                .sign_request_into(&creds, &req, &mut scratch)
                .unwrap();
            assert_eq!(scratch.authorization, expected_auth);
            assert_eq!(scratch.authorization.capacity(), auth_cap);
            assert_eq!(scratch.authorization.as_ptr(), auth_ptr);
            assert_eq!(scratch.canonical_request.capacity(), canon_cap);
            assert_eq!(scratch.canonical_request.as_ptr(), canon_ptr);
            assert_eq!(scratch.string_to_sign.capacity(), sts_cap);
            assert_eq!(scratch.string_to_sign.as_ptr(), sts_ptr);
            assert_eq!(scratch.signed_headers.capacity(), sh_cap);
            assert_eq!(scratch.signed_headers.as_ptr(), sh_ptr);
            assert_eq!(scratch.session_token.capacity(), tok_cap);
            assert_eq!(scratch.session_token.as_ptr(), tok_ptr);
            assert_eq!(scratch.content_sha256.capacity(), sha_cap);
            assert_eq!(scratch.content_sha256.as_ptr(), sha_ptr);
        }
    }

    #[test]
    fn scratch_enforces_header_count_bound() {
        let creds = Credentials::new("AKIDEXAMPLE", "SECRETEXAMPLE", None);
        let mut signer = SigV4Signer::new();
        let mut scratch = SigV4Scratch::new();
        let many_headers: Vec<(&str, &str)> = vec![("x-test", "1"); MAX_SIGNED_HEADER_COUNT];
        let req = SignableRequest {
            method: "GET",
            host: "ec2.us-east-1.amazonaws.com",
            path: "/",
            query: "",
            headers: &many_headers,
            payload: b"",
            region: "us-east-1",
            service: "ec2",
            amz_date: "20261215T001111Z",
            sign_payload_hash_header: false,
        };
        let err = signer
            .sign_request_into(&creds, &req, &mut scratch)
            .unwrap_err();
        assert!(matches!(
            err,
            SigV4Error::BufferLimitExceeded {
                buffer: "header_entries",
                ..
            }
        ));
    }
}
