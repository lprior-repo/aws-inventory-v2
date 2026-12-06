//! Generated, allocation-free AWS list-operation client path:
//! request bytes -> SigV4 -> HTTP/1.1 -> single-pass decode -> PGCOPY tuples.

pub mod copy;
pub mod http;
pub mod json;
pub mod shard;
pub mod sigv4;
pub mod xml;

/// Whether this CPU has the SIMD backend: AVX2 (+BMI1/BMI2/POPCNT) on
/// x86_64, NEON on aarch64 (always present there). Cached after first call.
pub fn simd_supported() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        #[cfg(target_arch = "x86_64")]
        {
            std::is_x86_feature_detected!("avx2")
                && std::is_x86_feature_detected!("bmi1")
                && std::is_x86_feature_detected!("bmi2")
                && std::is_x86_feature_detected!("popcnt")
        }
        #[cfg(target_arch = "aarch64")]
        {
            true
        }
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        {
            false
        }
    })
}

/// SIMD backend in use: supported by the CPU and not disabled with `FASTPATH_SIMD=0`.
pub fn simd_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        simd_supported() && std::env::var_os("FASTPATH_SIMD").is_none_or(|v| v != "0")
    })
}

/// Name of the scanner backend `decode_page` will use.
pub fn backend() -> &'static str {
    if !simd_enabled() {
        "portable (SWAR)"
    } else if cfg!(target_arch = "x86_64") {
        "AVX2"
    } else {
        "NEON"
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub rows: u32,
    pub has_token: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct OpMeta {
    pub operation: &'static str,
    pub service_endpoint_prefix: &'static str,
    pub signing_name: &'static str,
    /// Smithy protocol name, e.g. `awsQuery`.
    pub protocol: &'static str,
    pub method: &'static str,
    pub path: &'static str,
    pub target: Option<&'static str>,
    pub content_type: &'static str,
    pub paginated: bool,
    /// Documented maximum page size, which the request sends by default. A build.rs override
    /// wins when it is below the model's range maximum; values above the model's range are
    /// clamped to it.
    pub max_page_size: Option<i64>,
    /// Default table name, `<service>_<operation>` in snake case.
    pub table: &'static str,
    /// How the operation splits into shards, see [`shard::Shard`]. `None` when it cannot be split.
    pub shard: Option<shard::Shard>,
}

/// One encoded request, without signing: `write_parts` adds the headers and the
/// signature. Every buffer is reused across calls, so a steady-state request allocates
/// nothing.
#[derive(Debug, Default)]
pub struct RequestParts {
    pub method: &'static str,
    /// Path, then `?` and the canonical query string when there are query pairs.
    pub path: Vec<u8>,
    pub target: Option<&'static str>,
    pub content_type: &'static str,
    /// Query pairs for `path`; `Query::finish_into` appends them.
    pub query: Query,
    /// `httpHeader` members: lower-case names, values as sent.
    pub headers: Headers,
    pub body: Vec<u8>,
}

/// A query or header value.
#[derive(Clone, Copy, Debug)]
pub enum Value<'a> {
    /// Raw bytes: percent-encoded in a query string, sent as-is in a header.
    Bytes(&'a [u8]),
    Int(i64),
    Bool(bool),
}

/// Query pairs in one reusable buffer. Each pair is stored as its encoded `name=value`.
#[derive(Debug, Default)]
pub struct Query {
    bytes: Vec<u8>,
    /// (start, `=` position, end) of each pair in `bytes`.
    spans: Vec<(usize, usize, usize)>,
}

impl Query {
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.spans.clear();
    }

    /// Add one pair. The name is a static ASCII identifier; the value is encoded.
    pub fn push(&mut self, name: &str, value: Value<'_>) {
        let start = self.bytes.len();
        push_encoded(&mut self.bytes, name.as_bytes(), false);
        let eq = self.bytes.len();
        self.bytes.push(b'=');
        match value {
            Value::Bytes(v) => push_encoded(&mut self.bytes, v, false),
            Value::Int(v) => json::write_i64(&mut self.bytes, v),
            Value::Bool(v) => self
                .bytes
                .extend_from_slice(if v { b"true" } else { b"false" }),
        }
        self.spans.push((start, eq, self.bytes.len()));
    }

    /// Append `?` and the pairs to `path`, sorted by encoded name and then encoded value, as
    /// SigV4 requires. Nothing is appended when there are no pairs.
    pub fn finish_into(&mut self, path: &mut Vec<u8>) {
        if self.spans.is_empty() {
            return;
        }
        let bytes = &self.bytes;
        self.spans.sort_unstable_by(|x, y| {
            bytes[x.0..x.1]
                .cmp(&bytes[y.0..y.1])
                .then_with(|| bytes[x.1 + 1..x.2].cmp(&bytes[y.1 + 1..y.2]))
        });
        path.push(b'?');
        for (i, &(start, _, end)) in self.spans.iter().enumerate() {
            if i > 0 {
                path.push(b'&');
            }
            path.extend_from_slice(&bytes[start..end]);
        }
    }
}

/// Request headers (`httpHeader` members) in one reusable buffer.
#[derive(Debug, Default)]
pub struct Headers {
    bytes: Vec<u8>,
    spans: Vec<(&'static str, usize, usize)>,
}

impl Headers {
    pub fn clear(&mut self) {
        self.bytes.clear();
        self.spans.clear();
    }

    /// Add a header. `name` is lower-case; `value` is sent as given.
    pub fn push(&mut self, name: &'static str, value: &[u8]) {
        let start = self.bytes.len();
        self.bytes.extend_from_slice(value);
        self.spans.push((name, start, self.bytes.len()));
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// Name and value of the `i`-th header.
    pub fn get(&self, i: usize) -> Option<(&'static str, &[u8])> {
        let &(name, start, end) = self.spans.get(i)?;
        Some((name, &self.bytes[start..end]))
    }
}

pub type DecodePage =
    fn(&[u8], &mut copy::CopyBuf, &mut Vec<u8>, &[u8]) -> Result<Page, json::DecodeError>;
pub type DecodePageWith =
    fn(&[u8], &mut copy::CopyBuf, &mut Vec<u8>, &[u8], bool) -> Result<Page, json::DecodeError>;

/// Runtime view of one generated operation, so a sweep can drive any
/// operation without naming its module.
pub struct OpEntry {
    pub meta: OpMeta,
    pub columns: &'static [(&'static str, &'static str)],
    pub create_table: fn(&str) -> String,
    /// `COPY <table> (<quoted columns>) FROM STDIN BINARY`, matching the row layout.
    pub copy_statement: fn(&str) -> String,
    /// `input_token` is the continuation token from the previous page.
    pub encode_request: fn(Option<&[u8]>, &mut RequestParts),
    pub decode_page: DecodePage,
    pub decode_page_with: DecodePageWith,
}

include!(concat!(env!("OUT_DIR"), "/generated.rs"));

/// Write a complete signed HTTP/1.1 request for `meta` with `body` into `out`.
pub fn write_request(
    out: &mut Vec<u8>,
    meta: &OpMeta,
    host: &str,
    amz_date: &[u8; 16],
    body: &[u8],
    session_token: Option<&str>,
    signer: &mut sigv4::Signer,
) {
    write_signed(
        out,
        Wire {
            method: meta.method,
            path: meta.path.as_bytes(),
            content_type: meta.content_type,
            target: meta.target,
            headers: &Headers::default(),
            body,
            signing_name: meta.signing_name,
        },
        host,
        amz_date,
        session_token,
        signer,
    );
}

/// Write the request held in `parts` (method, path with query, headers, body) signed for `meta`.
pub fn write_parts(
    out: &mut Vec<u8>,
    meta: &OpMeta,
    parts: &RequestParts,
    host: &str,
    amz_date: &[u8; 16],
    session_token: Option<&str>,
    signer: &mut sigv4::Signer,
) {
    write_signed(
        out,
        Wire {
            method: parts.method,
            path: &parts.path,
            content_type: parts.content_type,
            target: parts.target,
            headers: &parts.headers,
            body: &parts.body,
            signing_name: meta.signing_name,
        },
        host,
        amz_date,
        session_token,
        signer,
    );
}

/// One request as it goes on the wire, before signing.
struct Wire<'a> {
    method: &'a str,
    /// Path, optionally followed by `?` and a canonical query string.
    path: &'a [u8],
    /// Empty for requests without a body (GET), which then send no Content-Type.
    content_type: &'a str,
    target: Option<&'a str>,
    headers: &'a Headers,
    body: &'a [u8],
    signing_name: &'a str,
}

/// Most signed headers: the six the runtime adds, plus the `httpHeader` members. Codegen
/// rejects operations with more than 8 of those, so no header is ever dropped.
const MAX_SIGNED_HEADERS: usize = 16;

fn write_signed(
    out: &mut Vec<u8>,
    w: Wire<'_>,
    host: &str,
    amz_date: &[u8; 16],
    session_token: Option<&str>,
    signer: &mut sigv4::Signer,
) {
    use sigv4::Header;
    // The body is hashed once; the signer uses this digest for the canonical request.
    let payload_hash = sigv4::hex_sha256(w.body);
    let mut hs = [Header {
        name: "",
        value: b"",
    }; MAX_SIGNED_HEADERS];
    let mut n = 0;
    if !w.content_type.is_empty() {
        put(&mut hs, &mut n, "content-type", w.content_type.as_bytes());
    }
    put(&mut hs, &mut n, "host", host.as_bytes());
    if w.signing_name == "s3" {
        put(&mut hs, &mut n, "x-amz-content-sha256", &payload_hash[..]);
    }
    put(&mut hs, &mut n, "x-amz-date", amz_date);
    if let Some(t) = session_token {
        put(&mut hs, &mut n, "x-amz-security-token", t.as_bytes());
    }
    if let Some(t) = w.target {
        put(&mut hs, &mut n, "x-amz-target", t.as_bytes());
    }
    for i in 0..w.headers.len() {
        if let Some((name, value)) = w.headers.get(i) {
            put(&mut hs, &mut n, name, value);
        }
    }
    let hs = &mut hs[..n];
    // SigV4 signs headers in name order.
    hs.sort_by(|a, b| a.name.cmp(b.name));
    let (path, query) = match w.path.iter().position(|&c| c == b'?') {
        Some(i) => (&w.path[..i], &w.path[i + 1..]),
        None => (w.path, &b""[..]),
    };
    // Encoded by the generated code, so always ASCII.
    let path = std::str::from_utf8(path).unwrap_or("/");
    let query = std::str::from_utf8(query).unwrap_or("");
    out.clear();
    out.extend_from_slice(w.method.as_bytes());
    out.push(b' ');
    out.extend_from_slice(w.path);
    out.extend_from_slice(b" HTTP/1.1\r\n");
    for h in hs.iter() {
        out.extend_from_slice(h.name.as_bytes());
        out.extend_from_slice(b": ");
        out.extend_from_slice(h.value);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(b"content-length: ");
    json::write_i64(out, w.body.len() as i64);
    out.extend_from_slice(b"\r\nauthorization: ");
    signer.authorization(w.method, path, query, hs, &payload_hash, amz_date, out);
    out.extend_from_slice(b"\r\n\r\n");
    out.extend_from_slice(w.body);
}

/// Append a signed header. Beyond the array's capacity nothing is added: codegen caps the
/// `httpHeader` members, so that cannot happen for generated operations.
fn put<'a>(hs: &mut [sigv4::Header<'a>], n: &mut usize, name: &'static str, value: &'a [u8]) {
    if let Some(slot) = hs.get_mut(*n) {
        *slot = sigv4::Header { name, value };
        *n += 1;
    }
}

/// Appends a URI label value, percent-encoded. A greedy label (`{name+}`) keeps `/`.
pub fn push_label(path: &mut Vec<u8>, value: &[u8], greedy: bool) {
    push_encoded(path, value, greedy);
}

/// Why [`append_filter`] refused to add a filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterError {
    /// Only query-protocol bodies (ec2Query, awsQuery) carry `Filter.N` members.
    NotQueryProtocol,
    /// A filter needs at least one value.
    NoValues,
    /// A JSON member needs an awsJson1_0 or awsJson1_1 body, which is one object.
    NotJsonProtocol,
}

/// Appends one filter to a query-protocol request body:
/// `Filter.N.Name=<name>&Filter.N.Value.1=<v1>&...`. N is one more than the highest filter
/// number already in the body, so filters the operation fixed keep their numbers. Names and
/// values are percent-encoded per RFC 3986, and the body is what the signature covers.
pub fn append_filter(
    meta: &OpMeta,
    parts: &mut RequestParts,
    name: &str,
    values: &[String],
) -> Result<(), FilterError> {
    if !matches!(meta.protocol, "ec2Query" | "awsQuery") {
        return Err(FilterError::NotQueryProtocol);
    }
    if values.is_empty() {
        return Err(FilterError::NoValues);
    }
    let n = next_filter_number(&parts.body);
    let body = &mut parts.body;
    push_member(body, &format!("Filter.{n}.Name"), name);
    for (i, value) in values.iter().enumerate() {
        push_member(body, &format!("Filter.{n}.Value.{}", i + 1), value);
    }
    Ok(())
}

/// Appends `"key":fragment` to the JSON object of an awsJson request body. `fragment` is JSON
/// text the caller built (see [`json_string`] and [`begins_with_fragment`]); the key is quoted
/// here. Use this for the members a shard adds, after the operation's own members.
pub fn append_json_member(
    meta: &OpMeta,
    parts: &mut RequestParts,
    key: &str,
    fragment: &[u8],
) -> Result<(), FilterError> {
    if !matches!(meta.protocol, "awsJson1_0" | "awsJson1_1") {
        return Err(FilterError::NotJsonProtocol);
    }
    let body = &mut parts.body;
    if body.first() != Some(&b'{') || body.last() != Some(&b'}') {
        return Err(FilterError::NotJsonProtocol);
    }
    let empty = body.as_slice() == b"{}";
    body.pop();
    if !empty {
        body.push(b',');
    }
    json_string(body, key);
    body.push(b':');
    body.extend_from_slice(fragment);
    body.push(b'}');
    Ok(())
}

/// Appends `s` as a JSON string literal: quotes, backslashes and control characters escaped.
pub fn json_string(out: &mut Vec<u8>, s: &str) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push(b'"');
    for c in s.chars() {
        match c {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\r' => out.extend_from_slice(b"\\r"),
            '\t' => out.extend_from_slice(b"\\t"),
            c if (c as u32) < 0x20 => {
                let v = c as u32;
                out.extend_from_slice(b"\\u00");
                out.push(HEX[(v >> 4) as usize]);
                out.push(HEX[(v & 15) as usize]);
            }
            c => {
                let mut buf = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
    out.push(b'"');
}

/// The `ParameterFilters` fragment for one `Name` `BeginsWith` filter over `values`.
pub fn begins_with_fragment(values: &[String]) -> Vec<u8> {
    name_filter_fragment("BeginsWith", values)
}

/// The `ParameterFilters` fragment for one `Name` filter with `option` (`BeginsWith` or
/// `Equals`) over `values`.
pub fn name_filter_fragment(option: &str, values: &[String]) -> Vec<u8> {
    let mut out = b"[{\"Key\":\"Name\",\"Option\":".to_vec();
    json_string(&mut out, option);
    out.extend_from_slice(b",\"Values\":[");
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        json_string(&mut out, value);
    }
    out.extend_from_slice(b"]}]");
    out
}

/// One more than the highest `Filter.N.` number in a form body (1 when there is none).
fn next_filter_number(body: &[u8]) -> u64 {
    let highest = body
        .split(|b| *b == b'&')
        .filter_map(|pair| pair.strip_prefix(b"Filter."))
        .filter_map(|rest| {
            let digits = rest.split(|b| *b == b'.').next()?;
            std::str::from_utf8(digits).ok()?.parse::<u64>().ok()
        })
        .max()
        .unwrap_or(0);
    highest.saturating_add(1)
}

/// Appends `key=value` to a form body, with `&` before it when the body is not empty.
fn push_member(out: &mut Vec<u8>, key: &str, value: &str) {
    if !out.is_empty() {
        out.push(b'&');
    }
    out.extend_from_slice(key.as_bytes());
    out.push(b'=');
    push_encoded(out, value.as_bytes(), false);
}

/// RFC 3986 percent-encoding of `v` (unreserved bytes kept; `/` kept when `keep_slash`).
pub fn push_encoded(out: &mut Vec<u8>, v: &[u8], keep_slash: bool) {
    const UPPER: &[u8; 16] = b"0123456789ABCDEF";
    for &b in v {
        if b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~')
            || (keep_slash && b == b'/')
        {
            out.push(b);
        } else {
            out.push(b'%');
            out.push(UPPER[(b >> 4) as usize]);
            out.push(UPPER[(b & 15) as usize]);
        }
    }
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    fn meta(operation: &str) -> &'static OpMeta {
        &ops::ALL
            .iter()
            .find(|e| e.meta.operation == operation)
            .expect("registered operation")
            .meta
    }

    #[test]
    fn filters_follow_the_fixed_ones_and_values_are_encoded() {
        let mut parts = RequestParts::default();
        parts.body = b"Action=DescribeInstances&Version=2016-11-15&Filter.1.Name=tag%3Aa&Filter.1.Value.1=x&Filter.9.Name=state&Filter.9.Value.1=running".to_vec();
        append_filter(
            meta("DescribeInstances"),
            &mut parts,
            "instance-id",
            &["i-0a*".to_owned(), "i-0b c".to_owned()],
        )
        .expect("ec2Query accepts filters");
        assert_eq!(
            String::from_utf8(parts.body).expect("utf-8"),
            "Action=DescribeInstances&Version=2016-11-15&Filter.1.Name=tag%3Aa&Filter.1.Value.1=x&Filter.9.Name=state&Filter.9.Value.1=running&Filter.10.Name=instance-id&Filter.10.Value.1=i-0a%2A&Filter.10.Value.2=i-0b%20c"
        );
    }

    #[test]
    fn an_empty_body_starts_at_filter_one() {
        let mut parts = RequestParts::default();
        append_filter(
            meta("DescribeVolumes"),
            &mut parts,
            "volume-id",
            &["vol-00*".to_owned()],
        )
        .expect("ec2Query accepts filters");
        assert_eq!(
            String::from_utf8(parts.body).expect("utf-8"),
            "Filter.1.Name=volume-id&Filter.1.Value.1=vol-00%2A"
        );
    }

    #[test]
    fn only_query_protocols_and_non_empty_value_lists_are_accepted() {
        let mut parts = RequestParts::default();
        let json = meta("ListTables");
        assert_eq!(
            append_filter(json, &mut parts, "x", &["y".to_owned()]),
            Err(FilterError::NotQueryProtocol)
        );
        assert_eq!(
            append_filter(meta("DescribeInstances"), &mut parts, "instance-id", &[]),
            Err(FilterError::NoValues)
        );
        assert!(parts.body.is_empty());
    }
}

#[cfg(test)]
mod json_member_tests {
    use super::*;

    fn meta(protocol: &'static str) -> OpMeta {
        OpMeta {
            operation: "DescribeLogGroups",
            service_endpoint_prefix: "logs",
            signing_name: "logs",
            protocol,
            method: "POST",
            path: "/",
            target: Some("Logs_20140328.DescribeLogGroups"),
            content_type: "application/x-amz-json-1.1",
            paginated: true,
            max_page_size: Some(50),
            table: "cloudwatch_logs_describe_log_groups",
            shard: None,
        }
    }

    fn parts(body: &[u8]) -> RequestParts {
        RequestParts {
            body: body.to_vec(),
            ..RequestParts::default()
        }
    }

    #[test]
    fn a_member_goes_into_an_empty_object_or_after_the_last_member() {
        let m = meta("awsJson1_1");
        let mut p = parts(b"{}");
        append_json_member(&m, &mut p, "logGroupNamePrefix", b"\"/aws/\"").unwrap();
        assert_eq!(p.body, br#"{"logGroupNamePrefix":"/aws/"}"#);
        let mut q = parts(br#"{"limit":50}"#);
        append_json_member(&m, &mut q, "logGroupNamePrefix", b"\"a\"").unwrap();
        assert_eq!(q.body, br#"{"limit":50,"logGroupNamePrefix":"a"}"#);
    }

    #[test]
    fn name_filters_take_their_option_and_values() {
        let values = ["/aws/lambda/".to_owned()];
        assert_eq!(
            name_filter_fragment("Equals", &values),
            br#"[{"Key":"Name","Option":"Equals","Values":["/aws/lambda/"]}]"#
        );
    }

    #[test]
    fn strings_are_escaped_and_the_filter_fragment_is_exact() {
        let mut out = Vec::new();
        json_string(&mut out, "a\"b\\c\nd\u{1}é");
        assert_eq!(out, "\"a\\\"b\\\\c\\nd\\u0001é\"".as_bytes());
        let frag = begins_with_fragment(&["/app/".to_owned(), "x\"y".to_owned()]);
        assert_eq!(
            frag,
            br#"[{"Key":"Name","Option":"BeginsWith","Values":["/app/","x\"y"]}]"#
        );
    }

    #[test]
    fn only_json_bodies_take_members() {
        let mut p = parts(b"Action=DescribeVolumes");
        assert_eq!(
            append_json_member(&meta("awsJson1_1"), &mut p, "k", b"1"),
            Err(FilterError::NotJsonProtocol)
        );
        let mut q = parts(b"{}");
        assert_eq!(
            append_json_member(&meta("awsQuery"), &mut q, "k", b"1"),
            Err(FilterError::NotJsonProtocol)
        );
    }
}
