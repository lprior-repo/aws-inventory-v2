use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const MAX_RETRY_AFTER_MS: u64 = 300_000;

pub const CREDENTIAL_PROVIDER_THROTTLED: &str = "AWS credential provider was throttled";

pub const THROTTLING_ERROR_CODES: &[&str] = &[
    "Throttling",
    "ThrottlingException",
    "ThrottledException",
    "RequestThrottledException",
    "TooManyRequestsException",
    "ProvisionedThroughputExceededException",
    "TransactionInProgressException",
    "RequestLimitExceeded",
    "BandwidthLimitExceeded",
    "LimitExceededException",
    "RequestThrottled",
    "SlowDown",
    "PriorRequestNotComplete",
    "EC2ThrottledException",
];

pub const TRANSIENT_ERROR_CODES: &[&str] = &["RequestTimeout", "RequestTimeoutException"];

const _: () = assert!(std::mem::size_of::<WireError>() <= 128);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum AwsProtocol {
    AwsJson1_0,
    AwsJson1_1,
    RestJson1,
    AwsQuery,
    Ec2Query,
    RestXml,
    RpcV2Cbor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum WireErrorKind {
    Throttled,
    Transient,
    Denied,
    UnsupportedType,
    EndpointAbsent,
    Timeout,
    Cancelled,
    Permanent,
    InvalidConfig,
}

impl WireErrorKind {
    pub const fn is_retryable(self) -> bool {
        matches!(self, Self::Throttled | Self::Transient | Self::Timeout)
    }
}

pub trait HeaderPair {
    fn header_name(&self) -> &str;
    fn header_value(&self) -> &str;
}

impl<K: AsRef<str>, V: AsRef<str>> HeaderPair for (K, V) {
    fn header_name(&self) -> &str {
        self.0.as_ref()
    }

    fn header_value(&self) -> &str {
        self.1.as_ref()
    }
}

impl<K: AsRef<str>, V: AsRef<str>> HeaderPair for &(K, V) {
    fn header_name(&self) -> &str {
        self.0.as_ref()
    }

    fn header_value(&self) -> &str {
        self.1.as_ref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WireError {
    pub kind: WireErrorKind,
    pub status: Option<u16>,
    pub service_code: Option<Box<str>>,
    pub header_code: Option<Box<str>>,
    pub message: Box<str>,
    service_message: Option<Box<str>>,
    pub request_id: Option<Box<str>>,
    pub retry_after: Option<Duration>,
    pub header_body_codes_disagree: bool,
}

impl Display for WireError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for WireError {}

impl WireError {
    pub fn service_message(&self) -> &str {
        self.service_message.as_deref().unwrap_or(&self.message)
    }

    pub fn service_code(&self) -> Option<&str> {
        self.service_code.as_deref()
    }

    pub fn header_code(&self) -> Option<&str> {
        self.header_code.as_deref()
    }

    pub const fn header_body_codes_disagree(&self) -> bool {
        self.header_body_codes_disagree
    }

    pub const fn is_retryable(&self) -> bool {
        self.kind.is_retryable()
    }

    pub fn throttled(message: impl Into<Box<str>>, retry_after: Option<Duration>) -> Self {
        Self::simple(WireErrorKind::Throttled, message, retry_after)
    }

    pub fn transient(message: impl Into<Box<str>>, retry_after: Option<Duration>) -> Self {
        Self::simple(WireErrorKind::Transient, message, retry_after)
    }

    pub fn denied(message: impl Into<Box<str>>) -> Self {
        Self::simple(WireErrorKind::Denied, message, None)
    }

    pub fn endpoint_absent(message: impl Into<Box<str>>) -> Self {
        Self::simple(WireErrorKind::EndpointAbsent, message, None)
    }

    pub fn timeout(message: impl Into<Box<str>>) -> Self {
        Self::simple(WireErrorKind::Timeout, message, None)
    }

    pub fn cancelled(message: impl Into<Box<str>>) -> Self {
        Self::simple(WireErrorKind::Cancelled, message, None)
    }

    pub fn permanent(message: impl Into<Box<str>>) -> Self {
        Self::simple(WireErrorKind::Permanent, message, None)
    }

    pub fn invalid_config(message: impl Into<Box<str>>) -> Self {
        Self::simple(WireErrorKind::InvalidConfig, message, None)
    }

    fn simple(
        kind: WireErrorKind,
        message: impl Into<Box<str>>,
        retry_after: Option<Duration>,
    ) -> Self {
        Self {
            kind,
            status: None,
            service_code: None,
            header_code: None,
            message: message.into(),
            service_message: None,
            request_id: None,
            retry_after: retry_after.map(clamp_retry_after),
            header_body_codes_disagree: false,
        }
    }
}

pub const fn header_body_codes_disagree(error: &WireError) -> bool {
    error.header_body_codes_disagree
}

pub fn classify_http_error<H>(
    status: u16,
    headers: H,
    body: &[u8],
    protocol: AwsProtocol,
) -> WireError
where
    H: IntoIterator,
    H::Item: HeaderPair,
{
    classify_http_error_at(status, headers, body, protocol, SystemTime::now())
}

pub fn classify_http_error_at<H>(
    status: u16,
    headers: H,
    body: &[u8],
    protocol: AwsProtocol,
    now: SystemTime,
) -> WireError
where
    H: IntoIterator,
    H::Item: HeaderPair,
{
    let hdrs = extract_header_info(headers);
    let parsed = parse_error_body(status, body, protocol);

    let body_code = parsed.code;
    let header_code = hdrs.primary_error_type();

    let codes_disagree = match body_code.as_deref() {
        Some(bc) => {
            let norm_body = normalized_code(bc);
            hdrs.error_types
                .iter()
                .flatten()
                .map(|hc| normalized_code(hc))
                .any(|norm_hdr| !norm_hdr.is_empty() && norm_hdr != norm_body)
        }
        None => false,
    };

    let service_code = body_code.or_else(|| header_code.clone());
    let kind = classify_status_and_code(Some(status), service_code.as_deref());

    let retry_after = if kind.is_retryable() {
        hdrs.retry_after(now)
    } else {
        None
    };

    let raw_service_message = parsed.message;
    let message: String = if let Some(code) = service_code.as_deref() {
        aws_service_error_message(kind, code, raw_service_message.as_deref())
    } else if let Some(msg) = raw_service_message
        .as_deref()
        .filter(|m| !m.trim().is_empty())
    {
        msg.to_owned()
    } else {
        fallback_status_message(status)
    };

    let request_id = hdrs.request_id.or(parsed.request_id);

    WireError {
        kind,
        status: Some(status),
        service_code: service_code.map(String::into_boxed_str),
        header_code: header_code.map(String::into_boxed_str),
        message: message.into_boxed_str(),
        service_message: raw_service_message.map(String::into_boxed_str),
        request_id: request_id.map(String::into_boxed_str),
        retry_after,
        header_body_codes_disagree: codes_disagree,
    }
}

pub fn classify_status_and_code(status: Option<u16>, code: Option<&str>) -> WireErrorKind {
    let code = code.map(normalized_code);

    if status == Some(429)
        || code.is_some_and(|c| c == "TooManyRequests" || THROTTLING_ERROR_CODES.contains(&c))
    {
        return WireErrorKind::Throttled;
    }
    if status == Some(503) {
        return WireErrorKind::Transient;
    }
    if matches!(status, Some(408 | 504)) {
        return WireErrorKind::Timeout;
    }
    if status == Some(501) {
        return WireErrorKind::UnsupportedType;
    }

    match code {
        Some(
            "AccessDenied"
            | "AccessDeniedException"
            | "Unauthorized"
            | "UnauthorizedOperation"
            | "UnauthorizedException"
            | "UnrecognizedClient"
            | "UnrecognizedClientException"
            | "InvalidClientTokenId",
        ) => {
            return if status.is_some_and(is_server_error) {
                WireErrorKind::Transient
            } else {
                WireErrorKind::Denied
            };
        }
        Some("AmbiguousService") => return WireErrorKind::Permanent,
        Some(
            "InvalidAction"
            | "NotImplemented"
            | "NotSupported"
            | "UnsupportedOperation"
            | "UnsupportedOperationException"
            | "UnknownOperation"
            | "UnknownOperationException"
            | "UnknownOperationError"
            | "UnknownService"
            | "UnknownEndpoint",
        ) => return WireErrorKind::UnsupportedType,
        Some("ExpiredToken" | "ExpiredTokenException" | "TokenExpired" | "ExpiredSignature") => {
            return WireErrorKind::Transient;
        }
        Some(c) if TRANSIENT_ERROR_CODES.contains(&c) => return WireErrorKind::Transient,
        _ => {}
    }

    match status {
        Some(401 | 403) => WireErrorKind::Denied,
        Some(408 | 504) => WireErrorKind::Timeout,
        Some(501) => WireErrorKind::UnsupportedType,
        Some(s) if is_server_error(s) => WireErrorKind::Transient,
        Some(s) if is_client_error(s) => WireErrorKind::Permanent,
        _ => WireErrorKind::Permanent,
    }
}

pub fn normalized_code(code: &str) -> &str {
    let name = match code.rsplit('#').next() {
        Some(n) => n,
        None => code,
    };
    match name.split([':', ',', ';']).next() {
        Some(normalized) => normalized.trim(),
        None => code.trim(),
    }
}

pub fn is_name_resolution_error(source: &(dyn Error + 'static)) -> bool {
    std::iter::successors(Some(source), |&cause| cause.source())
        .any(|cause| is_name_resolution_message(&cause.to_string()))
}

pub fn is_name_resolution_message(message: &str) -> bool {
    let normalized = message.to_ascii_lowercase();
    normalized.contains("nxdomain")
        || normalized.contains("name or service not known")
        || normalized.contains("nodename nor servname")
        || normalized.contains("no address associated with hostname")
        || normalized.contains("no such host")
        || normalized.contains("eai_noname")
}

pub fn parse_retry_after_at(value: &str, now: SystemTime) -> Option<Duration> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(seconds) = trimmed.parse::<u64>() {
        return Some(retry_after_duration(seconds.saturating_mul(1_000)));
    }
    let target = parse_http_date(trimmed)?;
    let duration = match target.duration_since(now) {
        Ok(value) => value,
        Err(_) => Duration::ZERO,
    };
    Some(clamp_retry_after(duration))
}

pub fn parse_http_date(input: &str) -> Option<SystemTime> {
    let s = input.trim();
    parse_imf_fixdate(s)
        .or_else(|| parse_rfc850_date(s))
        .or_else(|| parse_asctime_date(s))
}

fn is_client_error(status: u16) -> bool {
    (400..500).contains(&status)
}

fn is_server_error(status: u16) -> bool {
    (500..600).contains(&status)
}

fn clamp_retry_after(duration: Duration) -> Duration {
    let limit = Duration::from_millis(MAX_RETRY_AFTER_MS);
    if duration > limit { limit } else { duration }
}

fn retry_after_duration(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds.min(MAX_RETRY_AFTER_MS))
}

fn aws_service_error_message(kind: WireErrorKind, code: &str, message: Option<&str>) -> String {
    let class = match normalized_code(code) {
        "ExpiredToken" | "ExpiredTokenException" | "TokenExpired" => "ExpiredToken",
        "ExpiredSignature" => "ExpiredSignature",
        _ => match kind {
            WireErrorKind::Throttled => "Throttle",
            WireErrorKind::Transient => "Retryable",
            WireErrorKind::Denied => "AccessDenied",
            WireErrorKind::UnsupportedType => "NotSupported",
            _ => "Fatal",
        },
    };
    match message.filter(|m| !m.is_empty()) {
        Some(message) => format!("AWS service failure: {class} ({code}): {message}"),
        None => format!("AWS service failure: {class} ({code})"),
    }
}

fn fallback_status_message(status: u16) -> String {
    match canonical_status_reason(status) {
        Some(reason) => format!("HTTP {status} {reason}"),
        None => format!("HTTP {status}"),
    }
}

fn canonical_status_reason(status: u16) -> Option<&'static str> {
    match status {
        400 => Some("Bad Request"),
        401 => Some("Unauthorized"),
        403 => Some("Forbidden"),
        404 => Some("Not Found"),
        405 => Some("Method Not Allowed"),
        408 => Some("Request Timeout"),
        409 => Some("Conflict"),
        412 => Some("Precondition Failed"),
        413 => Some("Payload Too Large"),
        415 => Some("Unsupported Media Type"),
        422 => Some("Unprocessable Entity"),
        429 => Some("Too Many Requests"),
        500 => Some("Internal Server Error"),
        501 => Some("Not Implemented"),
        502 => Some("Bad Gateway"),
        503 => Some("Service Unavailable"),
        504 => Some("Gateway Timeout"),
        _ => None,
    }
}

struct HeaderInfo {
    error_types: [Option<String>; 2],
    amz_retry_after_ms: Option<u64>,
    retry_after_raw: Option<String>,
    request_id: Option<String>,
}

impl HeaderInfo {
    fn primary_error_type(&self) -> Option<String> {
        self.error_types[0]
            .as_ref()
            .or(self.error_types[1].as_ref())
            .cloned()
    }

    fn retry_after(&self, now: SystemTime) -> Option<Duration> {
        if let Some(ms) = self.amz_retry_after_ms {
            return Some(retry_after_duration(ms));
        }
        self.retry_after_raw
            .as_deref()
            .and_then(|v| parse_retry_after_at(v, now))
    }
}

fn extract_header_info<H>(headers: H) -> HeaderInfo
where
    H: IntoIterator,
    H::Item: HeaderPair,
{
    let mut info = HeaderInfo {
        error_types: [None, None],
        amz_retry_after_ms: None,
        retry_after_raw: None,
        request_id: None,
    };

    for pair in headers {
        let name = pair.header_name().trim();
        let value = pair.header_value().trim();
        if value.is_empty() {
            continue;
        }
        if name.eq_ignore_ascii_case("x-amzn-errortype") {
            if info.error_types[0].is_none() {
                info.error_types[0] = Some(value.to_owned());
            }
        } else if name.eq_ignore_ascii_case("x-amz-errortype") {
            if info.error_types[1].is_none() {
                info.error_types[1] = Some(value.to_owned());
            }
        } else if name.eq_ignore_ascii_case("x-amz-retry-after") {
            if info.amz_retry_after_ms.is_none() {
                info.amz_retry_after_ms = value.parse::<u64>().ok();
            }
        } else if name.eq_ignore_ascii_case("retry-after") {
            if info.retry_after_raw.is_none() {
                info.retry_after_raw = Some(value.to_owned());
            }
        } else if (name.eq_ignore_ascii_case("x-amzn-requestid")
            || name.eq_ignore_ascii_case("x-amz-request-id"))
            && info.request_id.is_none()
        {
            info.request_id = Some(value.to_owned());
        }
    }

    info
}

#[derive(Default)]
struct ParsedBody {
    code: Option<String>,
    message: Option<String>,
    request_id: Option<String>,
}

fn parse_error_body(status: u16, body: &[u8], protocol: AwsProtocol) -> ParsedBody {
    if body.is_empty() {
        return ParsedBody::default();
    }

    match protocol {
        AwsProtocol::AwsJson1_0 | AwsProtocol::AwsJson1_1 | AwsProtocol::RestJson1 => {
            parse_json_error_body(status, body)
        }
        AwsProtocol::AwsQuery | AwsProtocol::Ec2Query | AwsProtocol::RestXml => {
            parse_xml_error_body(status, body)
        }
        AwsProtocol::RpcV2Cbor => parse_cbor_error_body(status, body),
    }
}

fn unmodeled_route_error(status: u16, body: &[u8]) -> Option<(&'static str, &'static str)> {
    match (status, body) {
        (404, b"<UnknownOperationException/>") => {
            Some(("UnknownOperationException", "Unknown Operation"))
        }
        (400 | 404, b"Unknown Operation") => Some(("UnknownOperation", "Unknown Operation")),
        (404, b"No method found matching route.") => {
            Some(("UnknownOperation", "No method found matching route."))
        }
        _ => None,
    }
}

const MAX_NESTING_DEPTH: usize = 64;

fn parse_json_error_body(status: u16, body: &[u8]) -> ParsedBody {
    if let Some(parsed) = parse_json_object_fields(status, body) {
        return parsed;
    }
    if let Some((code, message)) = unmodeled_route_error(status, body.trim_ascii()) {
        return ParsedBody {
            code: Some(code.to_owned()),
            message: Some(message.to_owned()),
            request_id: None,
        };
    }
    ParsedBody::default()
}

fn parse_json_object_fields(status: u16, input: &[u8]) -> Option<ParsedBody> {
    let mut cursor = JsonCursor {
        data: input,
        pos: 0,
    };
    cursor.skip_ws();
    if cursor.peek() != Some(b'{') {
        return None;
    }
    cursor.pos = cursor.pos.checked_add(1)?;

    let mut type_field: Option<String> = None;
    let mut code_lower: Option<String> = None;
    let mut code_upper: Option<String> = None;
    let mut msg_lower: Option<String> = None;
    let mut msg_upper: Option<String> = None;
    let mut request_id: Option<String> = None;
    let mut key_count: usize = 0;

    cursor.skip_ws();
    if cursor.peek() == Some(b'}') {
        return Some(ParsedBody::default());
    }

    loop {
        cursor.skip_ws();
        let key = cursor.parse_string()?;
        cursor.skip_ws();
        if cursor.next_byte()? != b':' {
            return None;
        }
        cursor.skip_ws();
        key_count = key_count.saturating_add(1);

        let want_string = matches!(
            key.as_str(),
            "__type" | "code" | "Code" | "message" | "Message" | "requestId" | "RequestId"
        );

        if want_string && cursor.peek() == Some(b'"') {
            let val = cursor.parse_string()?;
            match key.as_str() {
                "__type" if type_field.is_none() => type_field = Some(val),
                "code" if code_lower.is_none() => code_lower = Some(val),
                "Code" if code_upper.is_none() => code_upper = Some(val),
                "message" if msg_lower.is_none() => msg_lower = Some(val),
                "Message" if msg_upper.is_none() => msg_upper = Some(val),
                "requestId" | "RequestId" if request_id.is_none() => request_id = Some(val),
                _ => {}
            }
        } else {
            cursor.skip_value(0)?;
        }

        cursor.skip_ws();
        match cursor.next_byte()? {
            b',' => continue,
            b'}' => break,
            _ => return None,
        }
    }

    cursor.skip_ws();
    if cursor.pos != cursor.data.len() {
        return None;
    }

    let message = msg_lower.clone().or(msg_upper);
    let mut code = type_field.or(code_lower).or(code_upper);
    if code.is_none() && key_count == 1 {
        if let Some(m) = msg_lower.as_deref() {
            if let Some((route_code, _)) = unmodeled_route_error(status, m.as_bytes()) {
                code = Some(route_code.to_owned());
            }
        }
    }

    Some(ParsedBody {
        code,
        message,
        request_id,
    })
}

struct JsonCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos = self.pos.checked_add(1)?;
        Some(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        if self.next_byte()? != b'"' {
            return None;
        }
        let mut out = String::new();
        let mut chunk_start = self.pos;

        while let Some(b) = self.peek() {
            match b {
                b'"' => {
                    let slice = self.data.get(chunk_start..self.pos)?;
                    out.push_str(std::str::from_utf8(slice).ok()?);
                    self.pos += 1;
                    return Some(out);
                }
                b'\\' => {
                    let slice = self.data.get(chunk_start..self.pos)?;
                    out.push_str(std::str::from_utf8(slice).ok()?);
                    self.pos += 1;
                    let esc = self.next_byte()?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code_unit = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code_unit) {
                                if self.next_byte()? != b'\\' || self.next_byte()? != b'u' {
                                    return None;
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return None;
                                }
                                let combined = 0x10000
                                    + (((u32::from(code_unit) - 0xD800) << 10)
                                        | (u32::from(low) - 0xDC00));
                                out.push(char::from_u32(combined)?);
                            } else {
                                out.push(char::from_u32(u32::from(code_unit))?);
                            }
                        }
                        _ => return None,
                    }
                    chunk_start = self.pos;
                }
                0x00..=0x1F => return None,
                _ => {
                    self.pos += 1;
                }
            }
        }
        None
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let mut val: u16 = 0;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => return None,
            };
            val = (val << 4) | digit;
        }
        Some(val)
    }

    fn skip_value(&mut self, depth: usize) -> Option<()> {
        if depth > MAX_NESTING_DEPTH {
            return None;
        }
        self.skip_ws();
        match self.peek()? {
            b'"' => {
                let _ = self.parse_string()?;
                Some(())
            }
            b'{' => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Some(());
                }
                loop {
                    self.skip_ws();
                    let _ = self.parse_string()?;
                    self.skip_ws();
                    if self.next_byte()? != b':' {
                        return None;
                    }
                    self.skip_value(depth + 1)?;
                    self.skip_ws();
                    match self.next_byte()? {
                        b',' => continue,
                        b'}' => return Some(()),
                        _ => return None,
                    }
                }
            }
            b'[' => {
                self.pos += 1;
                self.skip_ws();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Some(());
                }
                loop {
                    self.skip_value(depth + 1)?;
                    self.skip_ws();
                    match self.next_byte()? {
                        b',' => continue,
                        b']' => return Some(()),
                        _ => return None,
                    }
                }
            }
            b't' => self.expect_bytes(b"true"),
            b'f' => self.expect_bytes(b"false"),
            b'n' => self.expect_bytes(b"null"),
            b'-' | b'0'..=b'9' => self.skip_number(),
            _ => None,
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> Option<()> {
        let end = self.pos.checked_add(expected.len())?;
        if self.data.get(self.pos..end)? == expected {
            self.pos = end;
            Some(())
        } else {
            None
        }
    }

    fn skip_number(&mut self) -> Option<()> {
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let first = self.next_byte()?;
        if first == b'0' {
        } else if first.is_ascii_digit() {
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
        } else {
            return None;
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !self.next_byte()?.is_ascii_digit() {
                return None;
            }
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !self.next_byte()?.is_ascii_digit() {
                return None;
            }
            while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        Some(())
    }
}

fn parse_xml_error_body(status: u16, body: &[u8]) -> ParsedBody {
    if let Some((code, message)) = unmodeled_route_error(status, body.trim_ascii()) {
        return ParsedBody {
            code: Some(code.to_owned()),
            message: Some(message.to_owned()),
            request_id: None,
        };
    }

    let Ok(text) = std::str::from_utf8(body) else {
        return ParsedBody::default();
    };

    let code = extract_xml_element(text, "Code");
    let message = extract_xml_element(text, "Message");
    let request_id =
        extract_xml_element(text, "RequestId").or_else(|| extract_xml_element(text, "RequestID"));

    ParsedBody {
        code,
        message,
        request_id,
    }
}

fn extract_xml_element(xml: &str, target_local_name: &str) -> Option<String> {
    let bytes = xml.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let Some(lt_rel) = bytes.get(i..)?.iter().position(|&b| b == b'<') else {
            break;
        };
        let tag_start = i + lt_rel;

        if xml.get(tag_start..)?.starts_with("<!--") {
            let after_open = tag_start + 4;
            let close_rel = xml.get(after_open..)?.find("-->")?;
            i = after_open + close_rel + 3;
            continue;
        }
        if xml.get(tag_start..)?.starts_with("<![CDATA[") {
            let after_open = tag_start + 9;
            let close_rel = xml.get(after_open..)?.find("]]>")?;
            i = after_open + close_rel + 3;
            continue;
        }
        if xml.get(tag_start..)?.starts_with("<?") {
            let after_open = tag_start + 2;
            let close_rel = xml.get(after_open..)?.find("?>")?;
            i = after_open + close_rel + 2;
            continue;
        }

        let Some(gt_rel) = bytes.get(tag_start..)?.iter().position(|&b| b == b'>') else {
            break;
        };
        let tag_end = tag_start + gt_rel;
        let inner = xml.get(tag_start + 1..tag_end)?.trim();
        i = tag_end + 1;

        if inner.is_empty()
            || inner.starts_with('/')
            || inner.starts_with('!')
            || inner.ends_with('/')
        {
            continue;
        }

        let raw_name = inner.split_whitespace().next()?;
        let local_name = raw_name.rsplit(':').next().unwrap_or(raw_name);
        if local_name != target_local_name {
            continue;
        }

        let content_start = i;
        let mut scan = content_start;
        while scan < bytes.len() {
            let next_lt_rel = bytes.get(scan..)?.iter().position(|&b| b == b'<')?;
            let pos = scan + next_lt_rel;
            if xml.get(pos..)?.starts_with("<![CDATA[") {
                let after = pos + 9;
                let end_rel = xml.get(after..)?.find("]]>")?;
                scan = after + end_rel + 3;
                continue;
            }
            let next_gt_rel = bytes.get(pos..)?.iter().position(|&b| b == b'>')?;
            let close_inner = xml.get(pos + 1..pos + next_gt_rel)?.trim();
            if let Some(closing_name) = close_inner.strip_prefix('/') {
                let closing_name = closing_name.trim();
                let closing_local = closing_name.rsplit(':').next().unwrap_or(closing_name);
                if closing_local == target_local_name {
                    let raw_content = xml.get(content_start..pos)?;
                    let decoded = decode_xml_text(raw_content);
                    return Some(decoded);
                }
            }
            scan = pos + next_gt_rel + 1;
        }
    }

    None
}

fn decode_xml_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;

    while !rest.is_empty() {
        if let Some(after_cdata) = rest.strip_prefix("<![CDATA[") {
            if let Some(end) = after_cdata.find("]]>") {
                if let Some(cdata_body) = after_cdata.get(..end) {
                    out.push_str(cdata_body);
                }
                rest = after_cdata.get(end + 3..).unwrap_or("");
                continue;
            }
        }
        if let Some(after_amp) = rest.strip_prefix('&') {
            if let Some(semi) = after_amp.find(';') {
                if let Some(entity) = after_amp.get(..semi) {
                    if let Some(decoded_char) = decode_xml_entity(entity) {
                        out.push(decoded_char);
                        rest = after_amp.get(semi + 1..).unwrap_or("");
                        continue;
                    }
                }
            }
        }
        let mut chars = rest.chars();
        if let Some(ch) = chars.next() {
            out.push(ch);
            rest = chars.as_str();
        } else {
            break;
        }
    }

    out
}

fn decode_xml_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let num = entity.strip_prefix('#')?;
            let code_point = if let Some(hex) = num.strip_prefix(['x', 'X']) {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                num.parse::<u32>().ok()?
            };
            char::from_u32(code_point)
        }
    }
}

fn parse_cbor_error_body(status: u16, body: &[u8]) -> ParsedBody {
    if let Some(parsed) = parse_cbor_map_fields(body) {
        return parsed;
    }
    if body.trim_ascii_start().starts_with(b"{") {
        return parse_json_error_body(status, body);
    }
    if let Some((code, message)) = unmodeled_route_error(status, body.trim_ascii()) {
        return ParsedBody {
            code: Some(code.to_owned()),
            message: Some(message.to_owned()),
            request_id: None,
        };
    }
    ParsedBody::default()
}

fn parse_cbor_map_fields(input: &[u8]) -> Option<ParsedBody> {
    let mut cursor = CborCursor {
        data: input,
        pos: 0,
    };
    let initial = cursor.next_byte()?;
    let major = initial >> 5;
    let ai = initial & 0x1f;
    if major != 5 {
        return None;
    }

    let mut type_field: Option<String> = None;
    let mut code_lower: Option<String> = None;
    let mut code_upper: Option<String> = None;
    let mut msg_lower: Option<String> = None;
    let mut msg_upper: Option<String> = None;
    let mut request_id: Option<String> = None;

    let indefinite = ai == 31;
    let mut remaining = if indefinite {
        0
    } else {
        usize::try_from(cursor.read_uint_arg(ai)?).ok()?
    };

    loop {
        if indefinite {
            if cursor.peek() == Some(0xff) {
                break;
            }
        } else if remaining == 0 {
            break;
        } else {
            remaining -= 1;
        }

        let key = if cursor.peek().is_some_and(|b| (b >> 5) == 3) {
            Some(cursor.read_text_string()?)
        } else {
            cursor.skip_item(0)?;
            None
        };

        let want_text = matches!(
            key.as_deref(),
            Some("__type" | "code" | "Code" | "message" | "Message" | "requestId" | "RequestId")
        );

        if want_text && cursor.peek().is_some_and(|b| (b >> 5) == 3) {
            let val = cursor.read_text_string()?;
            match key.as_deref() {
                Some("__type") if type_field.is_none() => type_field = Some(val),
                Some("code") if code_lower.is_none() => code_lower = Some(val),
                Some("Code") if code_upper.is_none() => code_upper = Some(val),
                Some("message") if msg_lower.is_none() => msg_lower = Some(val),
                Some("Message") if msg_upper.is_none() => msg_upper = Some(val),
                Some("requestId" | "RequestId") if request_id.is_none() => request_id = Some(val),
                _ => {}
            }
        } else {
            cursor.skip_item(0)?;
        }
    }

    Some(ParsedBody {
        code: type_field.or(code_lower).or(code_upper),
        message: msg_lower.or(msg_upper),
        request_id,
    })
}

struct CborCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> CborCursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos = self.pos.checked_add(1)?;
        Some(b)
    }

    fn take_bytes(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(len)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }

    fn read_uint_arg(&mut self, ai: u8) -> Option<u64> {
        match ai {
            0..=23 => Some(u64::from(ai)),
            24 => Some(u64::from(self.next_byte()?)),
            25 => {
                let bytes = self.take_bytes(2)?;
                Some(u64::from(u16::from_be_bytes([bytes[0], bytes[1]])))
            }
            26 => {
                let bytes = self.take_bytes(4)?;
                Some(u64::from(u32::from_be_bytes([
                    bytes[0], bytes[1], bytes[2], bytes[3],
                ])))
            }
            27 => {
                let bytes = self.take_bytes(8)?;
                Some(u64::from_be_bytes([
                    bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
                ]))
            }
            _ => None,
        }
    }

    fn read_text_string(&mut self) -> Option<String> {
        let initial = self.next_byte()?;
        if (initial >> 5) != 3 {
            return None;
        }
        let ai = initial & 0x1f;
        if ai == 31 {
            let mut out = String::new();
            loop {
                if self.peek() == Some(0xff) {
                    self.pos += 1;
                    return Some(out);
                }
                let chunk_init = self.next_byte()?;
                if (chunk_init >> 5) != 3 || (chunk_init & 0x1f) == 31 {
                    return None;
                }
                let len = usize::try_from(self.read_uint_arg(chunk_init & 0x1f)?).ok()?;
                let bytes = self.take_bytes(len)?;
                out.push_str(std::str::from_utf8(bytes).ok()?);
            }
        }
        let len = usize::try_from(self.read_uint_arg(ai)?).ok()?;
        let bytes = self.take_bytes(len)?;
        Some(std::str::from_utf8(bytes).ok()?.to_owned())
    }

    fn skip_item(&mut self, depth: usize) -> Option<()> {
        if depth > MAX_NESTING_DEPTH {
            return None;
        }
        let initial = self.next_byte()?;
        let major = initial >> 5;
        let ai = initial & 0x1f;

        match major {
            0 | 1 => {
                let _ = self.read_uint_arg(ai)?;
                Some(())
            }
            2 | 3 => {
                if ai == 31 {
                    loop {
                        if self.peek() == Some(0xff) {
                            self.pos += 1;
                            return Some(());
                        }
                        let chunk_init = self.next_byte()?;
                        if (chunk_init >> 5) != major || (chunk_init & 0x1f) == 31 {
                            return None;
                        }
                        let len = usize::try_from(self.read_uint_arg(chunk_init & 0x1f)?).ok()?;
                        let _ = self.take_bytes(len)?;
                    }
                }
                let len = usize::try_from(self.read_uint_arg(ai)?).ok()?;
                let _ = self.take_bytes(len)?;
                Some(())
            }
            4 => {
                if ai == 31 {
                    loop {
                        if self.peek() == Some(0xff) {
                            self.pos += 1;
                            return Some(());
                        }
                        self.skip_item(depth + 1)?;
                    }
                }
                let count = usize::try_from(self.read_uint_arg(ai)?).ok()?;
                for _ in 0..count {
                    self.skip_item(depth + 1)?;
                }
                Some(())
            }
            5 => {
                if ai == 31 {
                    loop {
                        if self.peek() == Some(0xff) {
                            self.pos += 1;
                            return Some(());
                        }
                        self.skip_item(depth + 1)?;
                        self.skip_item(depth + 1)?;
                    }
                }
                let pairs = usize::try_from(self.read_uint_arg(ai)?).ok()?;
                for _ in 0..pairs {
                    self.skip_item(depth + 1)?;
                    self.skip_item(depth + 1)?;
                }
                Some(())
            }
            6 => {
                let _ = self.read_uint_arg(ai)?;
                self.skip_item(depth + 1)
            }
            7 => match ai {
                0..=23 => Some(()),
                24 => {
                    let _ = self.next_byte()?;
                    Some(())
                }
                25 => {
                    let _ = self.take_bytes(2)?;
                    Some(())
                }
                26 => {
                    let _ = self.take_bytes(4)?;
                    Some(())
                }
                27 => {
                    let _ = self.take_bytes(8)?;
                    Some(())
                }
                _ => None,
            },
            _ => None,
        }
    }
}

fn parse_imf_fixdate(s: &str) -> Option<SystemTime> {
    let (_dow, rest) = s.split_once(',')?;
    let mut parts = rest.split_ascii_whitespace();
    let day: u8 = parts.next()?.parse().ok()?;
    let month = parse_month_abbr(parts.next()?)?;
    let year: i32 = parts.next()?.parse().ok()?;
    let (hour, min, sec) = parse_hms(parts.next()?)?;
    let tz = parts.next()?;
    if tz != "GMT" && tz != "UTC" {
        return None;
    }
    if parts.next().is_some() {
        return None;
    }
    datetime_to_system_time(year, month, day, hour, min, sec)
}

fn parse_rfc850_date(s: &str) -> Option<SystemTime> {
    let (_dow, rest) = s.split_once(',')?;
    let mut parts = rest.split_ascii_whitespace();
    let date_part = parts.next()?;
    let mut dmy = date_part.split('-');
    let day: u8 = dmy.next()?.parse().ok()?;
    let month = parse_month_abbr(dmy.next()?)?;
    let year_2: i32 = dmy.next()?.parse().ok()?;
    if dmy.next().is_some() || !(0..=99).contains(&year_2) {
        return None;
    }
    let year = if year_2 >= 70 {
        1900 + year_2
    } else {
        2000 + year_2
    };
    let (hour, min, sec) = parse_hms(parts.next()?)?;
    let tz = parts.next()?;
    if tz != "GMT" && tz != "UTC" {
        return None;
    }
    if parts.next().is_some() {
        return None;
    }
    datetime_to_system_time(year, month, day, hour, min, sec)
}

fn parse_asctime_date(s: &str) -> Option<SystemTime> {
    let mut parts = s.split_ascii_whitespace();
    let _dow = parts.next()?;
    let month = parse_month_abbr(parts.next()?)?;
    let day: u8 = parts.next()?.parse().ok()?;
    let (hour, min, sec) = parse_hms(parts.next()?)?;
    let year: i32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    datetime_to_system_time(year, month, day, hour, min, sec)
}

fn parse_month_abbr(s: &str) -> Option<u8> {
    match s {
        "Jan" => Some(1),
        "Feb" => Some(2),
        "Mar" => Some(3),
        "Apr" => Some(4),
        "May" => Some(5),
        "Jun" => Some(6),
        "Jul" => Some(7),
        "Aug" => Some(8),
        "Sep" => Some(9),
        "Oct" => Some(10),
        "Nov" => Some(11),
        "Dec" => Some(12),
        _ => None,
    }
}

fn parse_hms(s: &str) -> Option<(u8, u8, u8)> {
    let mut parts = s.split(':');
    let h: u8 = parts.next()?.parse().ok()?;
    let m: u8 = parts.next()?.parse().ok()?;
    let sec: u8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if h >= 24 || m >= 60 || sec > 60 {
        return None;
    }
    Some((h, m, sec))
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i32, month: u8) -> Option<u8> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 => Some(if is_leap_year(year) { 29 } else { 28 }),
        _ => None,
    }
}

fn datetime_to_system_time(
    year: i32,
    month: u8,
    day: u8,
    hour: u8,
    min: u8,
    sec: u8,
) -> Option<SystemTime> {
    if year < 1970 {
        return None;
    }
    let max_day = days_in_month(year, month)?;
    if day == 0 || day > max_day {
        return None;
    }
    let y = i64::from(year) - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    if days < 0 {
        return None;
    }
    let secs = u64::try_from(days)
        .ok()?
        .checked_mul(86_400)?
        .checked_add(u64::from(hour) * 3_600)?
        .checked_add(u64::from(min) * 60)?
        .checked_add(u64::from(sec))?;
    UNIX_EPOCH.checked_add(Duration::from_secs(secs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_error_size_is_compact() {
        assert!(std::mem::size_of::<WireError>() <= 128);
    }

    #[test]
    fn xml_error_code_and_message_rest_xml_and_query() {
        let rest_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<Error>
  <Code>AccessDenied</Code>
  <Message>Access Denied &amp; Forbidden</Message>
  <RequestId>REQ123</RequestId>
</Error>"#;

        let err = classify_http_error(403, &[] as &[(&str, &str)], rest_xml, AwsProtocol::RestXml);
        assert_eq!(err.kind, WireErrorKind::Denied);
        assert_eq!(err.status, Some(403));
        assert_eq!(err.service_code(), Some("AccessDenied"));
        assert_eq!(err.service_message(), "Access Denied & Forbidden");
        assert_eq!(err.request_id.as_deref(), Some("REQ123"));
        assert!(!err.header_body_codes_disagree());
        assert_eq!(
            err.to_string(),
            "AWS service failure: AccessDenied (AccessDenied): Access Denied & Forbidden"
        );

        let ec2_xml = br#"<Response>
  <Errors>
    <Error>
      <Code>RequestLimitExceeded</Code>
      <Message>Request limit exceeded.</Message>
    </Error>
  </Errors>
  <RequestID>EC2-REQ-9</RequestID>
</Response>"#;
        let err = classify_http_error(503, &[] as &[(&str, &str)], ec2_xml, AwsProtocol::Ec2Query);
        assert_eq!(err.kind, WireErrorKind::Throttled);
        assert_eq!(err.service_code(), Some("RequestLimitExceeded"));
        assert_eq!(err.request_id.as_deref(), Some("EC2-REQ-9"));
    }

    #[test]
    fn json_dunder_type_and_throttling_classification() {
        let body = br#"{
            "__type": "com.amazonaws.dynamodb.v20120810#ProvisionedThroughputExceededException",
            "message": "The level of configured provisioned throughput for the table was exceeded."
        }"#;
        let err = classify_http_error(400, &[] as &[(&str, &str)], body, AwsProtocol::AwsJson1_0);
        assert_eq!(err.kind, WireErrorKind::Throttled);
        assert_eq!(
            err.service_code(),
            Some("com.amazonaws.dynamodb.v20120810#ProvisionedThroughputExceededException")
        );
        assert!(!header_body_codes_disagree(&err));
        assert!(
            err.to_string()
                .starts_with("AWS service failure: Throttle (")
        );
    }

    #[test]
    fn x_amzn_errortype_header_fallback_and_disagreement_detection() {
        let body = br#"{"message": "Rate exceeded"}"#;
        let headers = [(
            "x-amzn-errortype",
            "ThrottlingException:http://internal.amazon.com/",
        )];
        let err = classify_http_error(429, &headers, body, AwsProtocol::RestJson1);
        assert_eq!(err.kind, WireErrorKind::Throttled);
        assert_eq!(
            err.service_code(),
            Some("ThrottlingException:http://internal.amazon.com/")
        );
        assert!(!err.header_body_codes_disagree());

        let body_match =
            br#"{"__type": "com.amazonaws.kms#AccessDeniedException", "Message": "no"}"#;
        let headers_match = [("X-Amzn-ErrorType", "AccessDeniedException:details")];
        let err_match =
            classify_http_error(400, &headers_match, body_match, AwsProtocol::AwsJson1_1);
        assert_eq!(err_match.kind, WireErrorKind::Denied);
        assert!(!err_match.header_body_codes_disagree());

        let body_mismatch = br#"{"code": "InternalFailure", "message": "boom"}"#;
        let headers_mismatch = [("x-amzn-errortype", "ThrottlingException")];
        let err_mismatch = classify_http_error(
            500,
            &headers_mismatch,
            body_mismatch,
            AwsProtocol::RestJson1,
        );
        assert!(err_mismatch.header_body_codes_disagree());
        assert!(header_body_codes_disagree(&err_mismatch));
        assert_eq!(err_mismatch.service_code(), Some("InternalFailure"));
        assert_eq!(err_mismatch.header_code(), Some("ThrottlingException"));
    }

    #[test]
    fn retry_after_seconds_http_date_and_amz_millis() {
        let now = parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT").unwrap();

        let err = classify_http_error_at(
            429,
            &[("Retry-After", "12")],
            br#"{"message":"slow down"}"#,
            AwsProtocol::RestJson1,
            now,
        );
        assert_eq!(err.kind, WireErrorKind::Throttled);
        assert_eq!(err.retry_after, Some(Duration::from_secs(12)));

        let err_date = classify_http_error_at(
            503,
            &[("retry-after", "Sun, 06 Nov 1994 08:50:22 GMT")],
            b"",
            AwsProtocol::RestXml,
            now,
        );
        assert_eq!(err_date.kind, WireErrorKind::Transient);
        assert_eq!(err_date.retry_after, Some(Duration::from_secs(45)));

        let err_past = classify_http_error_at(
            503,
            &[("retry-after", "Sun, 06 Nov 1994 08:49:00 GMT")],
            b"",
            AwsProtocol::RestXml,
            now,
        );
        assert_eq!(err_past.retry_after, Some(Duration::ZERO));

        let err_amz = classify_http_error_at(
            429,
            &[("x-amz-retry-after", "999999"), ("retry-after", "5")],
            b"",
            AwsProtocol::AwsJson1_1,
            now,
        );
        assert_eq!(
            err_amz.retry_after,
            Some(Duration::from_millis(MAX_RETRY_AFTER_MS))
        );

        let err_perm = classify_http_error_at(
            400,
            &[("retry-after", "10")],
            br#"{"code":"ValidationException","message":"bad input"}"#,
            AwsProtocol::RestJson1,
            now,
        );
        assert_eq!(err_perm.kind, WireErrorKind::Permanent);
        assert_eq!(err_perm.retry_after, None);
    }

    #[test]
    fn rpc_v2_cbor_error_parsing() {
        let mut cbor = Vec::new();
        cbor.push(0xa2);
        cbor.push(0x66);
        cbor.extend_from_slice(b"__type");
        cbor.push(0x73);
        cbor.extend_from_slice(b"ThrottlingException");
        cbor.push(0x67);
        cbor.extend_from_slice(b"message");
        cbor.push(0x6d);
        cbor.extend_from_slice(b"Rate exceeded");

        let err = classify_http_error(400, &[] as &[(&str, &str)], &cbor, AwsProtocol::RpcV2Cbor);
        assert_eq!(err.kind, WireErrorKind::Throttled);
        assert_eq!(err.service_code(), Some("ThrottlingException"));
        assert_eq!(err.service_message(), "Rate exceeded");
    }

    #[test]
    fn classification_semantics_timeout_expired_denied_and_unsupported() {
        assert_eq!(
            classify_status_and_code(Some(504), None),
            WireErrorKind::Timeout
        );
        assert_eq!(
            classify_status_and_code(Some(408), None),
            WireErrorKind::Timeout
        );

        assert_eq!(
            classify_status_and_code(Some(400), Some("ExpiredTokenException")),
            WireErrorKind::Transient
        );

        assert_eq!(
            classify_status_and_code(Some(500), Some("AccessDenied")),
            WireErrorKind::Transient
        );
        assert_eq!(
            classify_status_and_code(Some(403), Some("AccessDenied")),
            WireErrorKind::Denied
        );

        let err = classify_http_error(
            404,
            &[] as &[(&str, &str)],
            b"<UnknownOperationException/>",
            AwsProtocol::RestXml,
        );
        assert_eq!(err.kind, WireErrorKind::UnsupportedType);
        assert_eq!(err.service_code(), Some("UnknownOperationException"));

        assert!(is_name_resolution_message(
            "failed to lookup address: NXDOMAIN"
        ));
        assert!(!is_name_resolution_message("connection reset by peer"));
    }

    #[test]
    fn http_date_all_three_rfc9110_formats() {
        let imf = parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT").unwrap();
        let rfc850 = parse_http_date("Sunday, 06-Nov-94 08:49:37 GMT").unwrap();
        let asctime = parse_http_date("Sun Nov  6 08:49:37 1994").unwrap();
        assert_eq!(imf, rfc850);
        assert_eq!(imf, asctime);
    }
}
