use std::borrow::Cow;
use std::future::Future;
use std::pin::Pin;
use std::time::Instant;

use aws_wire::error::AwsProtocol;
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use serde_json::{Map, Value};

use crate::context::{CoreShard, DEFAULT_MAX_BODY_BYTES};
use crate::{FastContext, FastPage, SdkServiceError};

const MAX_NESTING_DEPTH: usize = 128;

const MAX_XML_NODES: usize = 262_144;

pub type InvokeFuture<'a> =
    Pin<Box<dyn Future<Output = Result<FastPage, SdkServiceError>> + Send + 'a>>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireProtocol {
    Ec2Query,
    AwsQuery,
    RestXml,
    AwsJson1_0,
    AwsJson1_1,
    RestJson1,
}

impl From<WireProtocol> for AwsProtocol {
    fn from(protocol: WireProtocol) -> Self {
        match protocol {
            WireProtocol::Ec2Query => Self::Ec2Query,
            WireProtocol::AwsQuery => Self::AwsQuery,
            WireProtocol::RestXml => Self::RestXml,
            WireProtocol::AwsJson1_0 => Self::AwsJson1_0,
            WireProtocol::AwsJson1_1 => Self::AwsJson1_1,
            WireProtocol::RestJson1 => Self::RestJson1,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HotPathOp {
    pub service: &'static str,
    pub operation: &'static str,
    pub signing_name: &'static str,
    /// Endpoint host prefix (`api.sagemaker`, `api.ecr`, ...). Differs from
    /// `signing_name` for several services, so it must drive endpoint resolution.
    pub endpoint_prefix: &'static str,
    pub protocol: WireProtocol,
    pub api_version: &'static str,
    pub target_prefix: Option<&'static str>,
    pub http_method: &'static str,
    pub request_uri: &'static str,
}

const HOT_PATH_OPS: &[HotPathOp] = &[
    HotPathOp {
        service: "ec2",
        operation: "DescribeInstances",
        signing_name: "ec2",
        endpoint_prefix: "ec2",
        protocol: WireProtocol::Ec2Query,
        api_version: "2016-11-15",
        target_prefix: None,
        http_method: "POST",
        request_uri: "/",
    },
    HotPathOp {
        service: "ec2",
        operation: "DescribeVolumes",
        signing_name: "ec2",
        endpoint_prefix: "ec2",
        protocol: WireProtocol::Ec2Query,
        api_version: "2016-11-15",
        target_prefix: None,
        http_method: "POST",
        request_uri: "/",
    },
    HotPathOp {
        service: "ec2",
        operation: "DescribeSecurityGroups",
        signing_name: "ec2",
        endpoint_prefix: "ec2",
        protocol: WireProtocol::Ec2Query,
        api_version: "2016-11-15",
        target_prefix: None,
        http_method: "POST",
        request_uri: "/",
    },
    HotPathOp {
        service: "iam",
        operation: "ListRoles",
        signing_name: "iam",
        endpoint_prefix: "iam",
        protocol: WireProtocol::AwsQuery,
        api_version: "2010-05-08",
        target_prefix: None,
        http_method: "POST",
        request_uri: "/",
    },
    HotPathOp {
        service: "s3",
        operation: "ListBuckets",
        signing_name: "s3",
        endpoint_prefix: "s3",
        protocol: WireProtocol::RestXml,
        api_version: "2006-03-01",
        target_prefix: None,
        http_method: "GET",
        request_uri: "/",
    },
    HotPathOp {
        service: "sts",
        operation: "GetCallerIdentity",
        signing_name: "sts",
        endpoint_prefix: "sts",
        protocol: WireProtocol::AwsQuery,
        api_version: "2011-06-15",
        target_prefix: None,
        http_method: "POST",
        request_uri: "/",
    },
    HotPathOp {
        service: "sagemaker",
        operation: "ListEndpoints",
        signing_name: "sagemaker",
        endpoint_prefix: "api.sagemaker",
        protocol: WireProtocol::AwsJson1_1,
        api_version: "2017-07-24",
        target_prefix: Some("SageMaker"),
        http_method: "POST",
        request_uri: "/",
    },
];

#[cfg(feature = "generated-dispatch")]
mod generated {
    use super::*;
    include!(concat!(env!("OUT_DIR"), "/generated_dispatch.rs"));
}

pub fn hot_path_operations() -> &'static [HotPathOp] {
    HOT_PATH_OPS
}

fn lookup_hot_path(service: &str, operation: &str) -> Option<HotPathOp> {
    HOT_PATH_OPS
        .iter()
        .copied()
        .find(|op| op.service == service && op.operation == operation)
}

pub fn supports(service: &str, operation: &str) -> bool {
    if lookup_hot_path(service, operation).is_some()
        || crate::generated_dispatch::lookup(service, operation)
            .is_some_and(|op| wire_protocol_for(op.protocol).is_some())
    {
        return true;
    }
    #[cfg(feature = "generated-dispatch")]
    {
        return generated::supports(service, operation);
    }
    #[cfg(not(feature = "generated-dispatch"))]
    {
        false
    }
}

pub fn invoke<'a>(
    context: &'a FastContext,
    service: &'a str,
    operation: &'a str,
    input: Value,
) -> InvokeFuture<'a> {
    if let Some(op) = lookup_hot_path(service, operation) {
        return Box::pin(invoke_hot_path(context, op, input));
    }
    if let Some(gen_op) = crate::generated_dispatch::lookup(service, operation) {
        let Some(protocol) = wire_protocol_for(gen_op.protocol) else {
            let service_owned = service.to_owned();
            let operation_owned = operation.to_owned();
            return Box::pin(async move {
                Err(SdkServiceError::invalid_input(format!(
                    "unsupported fast-path protocol rpc-v2-cbor for {service_owned}:{operation_owned}"
                )))
            });
        };
        let hot = HotPathOp {
            service: gen_op.service,
            operation: gen_op.operation,
            signing_name: gen_op.signing_name,
            endpoint_prefix: if gen_op.endpoint_prefix.is_empty() {
                gen_op.service
            } else {
                gen_op.endpoint_prefix
            },
            protocol,
            api_version: gen_op.api_version,
            target_prefix: if gen_op.target_prefix.is_empty() {
                None
            } else {
                Some(gen_op.target_prefix)
            },
            http_method: gen_op.method,
            request_uri: gen_op.uri,
        };
        return Box::pin(invoke_hot_path(context, hot, input));
    }
    #[cfg(feature = "generated-dispatch")]
    {
        return generated::invoke(context, service, operation, input);
    }
    #[cfg(not(feature = "generated-dispatch"))]
    {
        let service_owned = service.to_owned();
        let operation_owned = operation.to_owned();
        Box::pin(async move {
            Err(SdkServiceError::invalid_input(format!(
                "unsupported fast-path AWS operation {service_owned}:{operation_owned}"
            )))
        })
    }
}

/// Maps a model protocol onto a wire encoder the fast path actually implements.
/// RPC v2 CBOR has no encoder here yet, so it must not be sent as REST-JSON.
fn wire_protocol_for(protocol: AwsProtocol) -> Option<WireProtocol> {
    match protocol {
        AwsProtocol::Ec2Query => Some(WireProtocol::Ec2Query),
        AwsProtocol::AwsQuery => Some(WireProtocol::AwsQuery),
        AwsProtocol::RestXml => Some(WireProtocol::RestXml),
        AwsProtocol::AwsJson1_0 => Some(WireProtocol::AwsJson1_0),
        AwsProtocol::AwsJson1_1 => Some(WireProtocol::AwsJson1_1),
        AwsProtocol::RestJson1 => Some(WireProtocol::RestJson1),
        AwsProtocol::RpcV2Cbor => None,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EncodedRequest {
    pub method: Method,
    pub path_and_query: String,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

pub fn encode_request(op: HotPathOp, input: &Value) -> Result<EncodedRequest, SdkServiceError> {
    let method = Method::from_bytes(op.http_method.as_bytes())
        .map_err(|err| SdkServiceError::internal(format!("invalid HTTP method: {err}")))?;
    let mut headers = HeaderMap::new();
    let mut path_and_query = op.request_uri.to_owned();
    let body = match op.protocol {
        WireProtocol::Ec2Query | WireProtocol::AwsQuery => {
            headers.insert(
                http::header::CONTENT_TYPE,
                HeaderValue::from_static("application/x-www-form-urlencoded; charset=utf-8"),
            );
            encode_query_form(op, input)?
        }
        WireProtocol::AwsJson1_0 | WireProtocol::AwsJson1_1 => {
            let content_type = if op.protocol == WireProtocol::AwsJson1_0 {
                "application/x-amz-json-1.0"
            } else {
                "application/x-amz-json-1.1"
            };
            headers.insert(
                http::header::CONTENT_TYPE,
                HeaderValue::from_static(content_type),
            );
            if let Some(prefix) = op.target_prefix {
                let target = format!("{prefix}.{}", op.operation);
                let target_val = HeaderValue::from_str(&target).map_err(|err| {
                    SdkServiceError::internal(format!("invalid x-amz-target header: {err}"))
                })?;
                headers.insert(HeaderName::from_static("x-amz-target"), target_val);
            }
            let payload = match input {
                Value::Null => Value::Object(Map::new()),
                other => other.clone(),
            };
            serde_json::to_vec(&payload).map_err(|err| {
                SdkServiceError::invalid_input(format!("failed to encode JSON request: {err}"))
            })?
        }
        WireProtocol::RestXml => {
            if method == Method::GET {
                let query = encode_rest_query_params(input)?;
                if !query.is_empty() {
                    let sep = if path_and_query.contains('?') {
                        '&'
                    } else {
                        '?'
                    };
                    path_and_query.push(sep);
                    path_and_query.push_str(&query);
                }
                Vec::new()
            } else {
                if !is_empty_input(input) {
                    return Err(SdkServiceError::invalid_input(format!(
                        "REST-XML request bodies are not supported on the fast path ({} {})",
                        op.http_method, op.operation
                    )));
                }
                headers.insert(
                    http::header::CONTENT_TYPE,
                    HeaderValue::from_static("application/xml"),
                );
                Vec::new()
            }
        }
        WireProtocol::RestJson1 => {
            headers.insert(
                http::header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            );
            if method == Method::GET {
                let query = encode_rest_query_params(input)?;
                if !query.is_empty() {
                    let sep = if path_and_query.contains('?') {
                        '&'
                    } else {
                        '?'
                    };
                    path_and_query.push(sep);
                    path_and_query.push_str(&query);
                }
                Vec::new()
            } else {
                let payload = match input {
                    Value::Null => Value::Object(Map::new()),
                    other => other.clone(),
                };
                serde_json::to_vec(&payload).map_err(|err| {
                    SdkServiceError::invalid_input(format!(
                        "failed to encode REST-JSON request: {err}"
                    ))
                })?
            }
        }
    };

    Ok(EncodedRequest {
        method,
        path_and_query,
        headers,
        body,
    })
}

async fn invoke_hot_path(
    context: &FastContext,
    op: HotPathOp,
    input: Value,
) -> Result<FastPage, SdkServiceError> {
    if context.is_cancelled() {
        return Err(SdkServiceError::cancelled());
    }

    if !context.excluded_members().is_empty() {
        return Err(SdkServiceError::internal(
            "fast-path excluded members are unsupported",
        ));
    }

    let (resolved, encoded) = plan_hot_request(context, op, &input)?;
    let credentials = context
        .credential_provider()
        .get_arc()
        .map_err(|err| SdkServiceError::internal(format!("credential lookup failed: {err}")))?;

    let shard = context.shard_for_host(&resolved.host);
    let header_pairs = collect_header_pairs(&encoded.headers);
    let signed = sign_hot_request(
        shard,
        &credentials,
        &encoded,
        &resolved,
        &header_pairs,
        &resolved.signing_region,
        op.signing_name,
    )?;

    let origin = origin_key_for(&resolved);
    let wire_request = build_wire_request(
        &origin,
        encoded,
        &header_pairs,
        &signed,
        op.signing_name == "s3",
    );
    let checkout = CheckoutGuard::checkout(shard, &origin)?;
    let wire_response = execute_via_uring(&origin, checkout, wire_request).await?;
    decode_hot_response(op.protocol, wire_response, context.max_body_bytes())
}

/// Resolves the endpoint and encodes the request with the endpoint's path
/// prefix already applied, so signing and the wire see the same path.
fn plan_hot_request(
    context: &FastContext,
    op: HotPathOp,
    input: &Value,
) -> Result<(aws_wire::endpoints::ResolvedEndpoint, EncodedRequest), SdkServiceError> {
    let mut encoded = encode_request(op, input)?;
    let resolved = resolve_endpoint(context, op.endpoint_prefix)?;
    encoded.path_and_query = join_path_prefix(&resolved.path_prefix, &encoded.path_and_query);
    Ok((resolved, encoded))
}

fn join_path_prefix(prefix: &str, path_and_query: &str) -> String {
    let prefix = prefix.trim_end_matches('/');
    if prefix.is_empty() {
        return path_and_query.to_owned();
    }
    let mut joined = String::with_capacity(
        prefix
            .len()
            .saturating_add(path_and_query.len())
            .saturating_add(1),
    );
    joined.push_str(prefix);
    if !path_and_query.starts_with('/') {
        joined.push('/');
    }
    joined.push_str(path_and_query);
    joined
}

fn resolve_endpoint(
    context: &FastContext,
    endpoint_prefix: &str,
) -> Result<aws_wire::endpoints::ResolvedEndpoint, SdkServiceError> {
    match context.endpoint_url() {
        Some(url) => aws_wire::endpoints::EndpointResolver::new()
            .with_endpoint_override(url)
            .and_then(|r| r.resolve(endpoint_prefix, context.region()))
            .map_err(|err| SdkServiceError::invalid_config(err.to_string())),
        None => context
            .endpoint_resolver()
            .resolve(endpoint_prefix, context.region())
            .map_err(|err| SdkServiceError::invalid_config(err.to_string())),
    }
}

fn collect_header_pairs(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .filter_map(|(k, v)| {
            v.to_str()
                .ok()
                .map(|s| (k.as_str().to_owned(), s.to_owned()))
        })
        .collect()
}

fn sign_hot_request(
    shard: &CoreShard,
    credentials: &aws_wire::creds::Credentials,
    encoded: &EncodedRequest,
    resolved: &aws_wire::endpoints::ResolvedEndpoint,
    header_pairs: &[(String, String)],
    region: &str,
    signing_name: &str,
) -> Result<aws_wire::sigv4::SignedHeaders, SdkServiceError> {
    let (path, query) = match encoded.path_and_query.split_once('?') {
        Some((p, q)) => (p, q),
        None => (encoded.path_and_query.as_str(), ""),
    };
    let host_header = resolved.host_header();
    let header_refs: Vec<(&str, &str)> = header_pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let amz_date = current_amz_date();
    let signable = aws_wire::sigv4::SignableRequest {
        method: encoded.method.as_str(),
        host: &host_header,
        path,
        query,
        headers: &header_refs,
        payload: &encoded.body,
        region,
        service: signing_name,
        amz_date: &amz_date,
        sign_payload_hash_header: signing_name == "s3",
    };
    let mut signer = shard.lock_signer()?;
    signer
        .sign_request(credentials, &signable)
        .map_err(|err| SdkServiceError::internal(format!("SigV4 signing failed: {err}")))
}

fn origin_key_for(resolved: &aws_wire::endpoints::ResolvedEndpoint) -> aws_wire::pool::OriginKey {
    if resolved.is_tls() {
        aws_wire::pool::OriginKey::https(resolved.host.clone(), resolved.port)
    } else {
        aws_wire::pool::OriginKey::http(resolved.host.clone(), resolved.port)
    }
}

fn build_wire_request(
    origin: &aws_wire::pool::OriginKey,
    encoded: EncodedRequest,
    header_pairs: &[(String, String)],
    signed: &aws_wire::sigv4::SignedHeaders,
    include_payload_hash: bool,
) -> aws_wire::pool::WireRequest {
    let mut wire_request = aws_wire::pool::WireRequest::new(
        origin.clone(),
        encoded.method.as_str(),
        encoded.path_and_query,
    )
    .with_body(encoded.body);
    for (k, v) in header_pairs {
        wire_request = wire_request.with_header(k.clone(), v.clone());
    }
    for (k, v) in signed.as_header_pairs(include_payload_hash) {
        wire_request = wire_request.with_header(k, v);
    }
    wire_request
}

fn decode_hot_response(
    protocol: WireProtocol,
    wire_response: aws_wire::pool::WireResponse,
    max_body_bytes: usize,
) -> Result<FastPage, SdkServiceError> {
    if wire_response.body.len() > max_body_bytes.min(DEFAULT_MAX_BODY_BYTES) {
        return Err(SdkServiceError::internal(
            "fast-path response exceeds body limit",
        ));
    }
    let status = StatusCode::from_u16(wire_response.status).map_err(|err| {
        SdkServiceError::internal(format!(
            "invalid HTTP status {} from wire layer: {err}",
            wire_response.status
        ))
    })?;
    let mut resp_headers = HeaderMap::new();
    for (name, value) in &wire_response.headers {
        if let (Ok(hn), Ok(hv)) = (
            http::header::HeaderName::from_bytes(name.as_bytes()),
            http::header::HeaderValue::from_str(value),
        ) {
            resp_headers.append(hn, hv);
        }
    }
    let http_version = match wire_response.protocol {
        aws_wire::pool::WireProtocol::Http2 => Some(http::Version::HTTP_2),
        aws_wire::pool::WireProtocol::Http11 => Some(http::Version::HTTP_11),
    };
    decode_wire_response(
        protocol,
        status,
        resp_headers,
        http_version,
        &wire_response.body,
    )
}

fn current_amz_date() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
}

fn civil_from_days(days_since_epoch: u64) -> (u64, u64, u64) {
    let z = days_since_epoch.saturating_add(719_468);
    let era = z / 146_097;
    let doe = z.saturating_sub(era.saturating_mul(146_097));
    let yoe = doe
        .saturating_sub(doe / 1_460)
        .saturating_add(doe / 36_524)
        .saturating_sub(doe / 146_096)
        / 365;
    let y = yoe.saturating_add(era.saturating_mul(400));
    let doy = doe.saturating_sub(
        yoe.saturating_mul(365)
            .saturating_add(yoe / 4)
            .saturating_sub(yoe / 100),
    );
    let mp = doy.saturating_mul(5).saturating_add(2) / 153;
    let d = doy
        .saturating_sub(mp.saturating_mul(153).saturating_add(2) / 5)
        .saturating_add(1);
    let m = if mp < 10 {
        mp.saturating_add(3)
    } else {
        mp.saturating_sub(9)
    };
    let year = if m <= 2 { y.saturating_add(1) } else { y };
    (year, m, d)
}

/// Holds a connection-pool checkout and hands it back when dropped, so the
/// dial permit or HTTP/1 connection is returned on every exit path, including
/// errors and a cancelled (dropped) future.
struct CheckoutGuard<'a> {
    shard: &'a CoreShard,
    checkout: Option<aws_wire::pool::CheckoutResult>,
}

impl<'a> CheckoutGuard<'a> {
    fn checkout(
        shard: &'a CoreShard,
        origin: &aws_wire::pool::OriginKey,
    ) -> Result<Self, SdkServiceError> {
        let checkout = shard.lock_origin_pool()?.checkout(origin);
        Ok(Self {
            shard,
            checkout: Some(checkout),
        })
    }
}

impl Drop for CheckoutGuard<'_> {
    fn drop(&mut self) {
        let Some(checkout) = self.checkout.take() else {
            return;
        };
        let Ok(mut pool) = self.shard.lock_origin_pool() else {
            tracing::warn!("fast-path checkout abandoned after origin pool became unavailable");
            return;
        };
        match checkout {
            aws_wire::pool::CheckoutResult::NeedDial(permit) => pool.release_dial_permit(permit),
            aws_wire::pool::CheckoutResult::ReuseH1(conn) => pool.checkin_h1(*conn),
            aws_wire::pool::CheckoutResult::ReuseH2 { .. }
            | aws_wire::pool::CheckoutResult::AtCapacity => {}
        }
    }
}

/// The io_uring socket transport is not wired into this dispatcher yet. Fail
/// fast, without DNS or dial-gate work, and let the guard return the pool
/// checkout so pool capacity is never leaked. Callers fall back to the SDK path.
async fn execute_via_uring(
    origin: &aws_wire::pool::OriginKey,
    checkout: CheckoutGuard<'_>,
    _wire_request: aws_wire::pool::WireRequest,
) -> Result<aws_wire::pool::WireResponse, SdkServiceError> {
    drop(checkout);
    Err(SdkServiceError::internal(format!(
        "fast-path io_uring transport is not wired yet for {}",
        origin.authority()
    )))
}

pub fn decode_wire_response(
    protocol: WireProtocol,
    status: StatusCode,
    headers: HeaderMap,
    http_version: Option<http::Version>,
    body: &[u8],
) -> Result<FastPage, SdkServiceError> {
    let decode_started = Instant::now();
    if !status.is_success() {
        let decode_ns = u64::try_from(decode_started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        return Err(SdkServiceError::from_http_response(
            status,
            headers,
            body,
            AwsProtocol::from(protocol),
        )
        .with_decode_ns(Some(decode_ns)));
    }

    let record = match protocol {
        WireProtocol::AwsJson1_0 | WireProtocol::AwsJson1_1 | WireProtocol::RestJson1 => {
            if body.is_empty() {
                Value::Object(Map::new())
            } else {
                serde_json::from_slice::<Value>(body).map_err(|err| {
                    SdkServiceError::internal(format!("response decode failure: {err}"))
                })?
            }
        }
        WireProtocol::Ec2Query | WireProtocol::AwsQuery | WireProtocol::RestXml => {
            if body.is_empty() {
                Value::Object(Map::new())
            } else {
                decode_xml_to_json(body)?
            }
        }
    };

    let decode_ns = u64::try_from(decode_started.elapsed().as_nanos()).unwrap_or(u64::MAX);
    Ok(FastPage::new(record, headers, http_version).with_decode_ns(Some(decode_ns)))
}

pub fn decode_json_to_jsonb_into(body: &[u8], out: &mut Vec<u8>) -> Result<usize, SdkServiceError> {
    if body.len() > DEFAULT_MAX_BODY_BYTES {
        return Err(SdkServiceError::internal(
            "response decode failure: JSON body exceeds maximum size",
        ));
    }
    out.clear();
    let trimmed = trim_ascii_whitespace(body);
    if trimmed.is_empty() {
        try_reserve_bounded(out, 2)?;
        out.extend_from_slice(b"{}");
        return Ok(2);
    }

    validate_json_bytes(trimmed)?;
    try_reserve_bounded(out, trimmed.len())?;
    aws_wire::json::jsonb_sanitize(out, trimmed)
        .map_err(|err| SdkServiceError::internal(format!("response decode failure: {err}")))?;
    if out.len() > DEFAULT_MAX_BODY_BYTES {
        out.clear();
        return Err(SdkServiceError::internal(
            "response decode failure: sanitized JSONB exceeds maximum size",
        ));
    }
    Ok(out.len())
}

pub fn decode_xml_to_jsonb_into(body: &[u8], out: &mut Vec<u8>) -> Result<usize, SdkServiceError> {
    if body.len() > DEFAULT_MAX_BODY_BYTES {
        return Err(SdkServiceError::internal(
            "response decode failure: XML body exceeds maximum size",
        ));
    }
    out.clear();
    let text = std::str::from_utf8(body)
        .map_err(|err| SdkServiceError::internal(format!("XML response is not UTF-8: {err}")))?;
    if text.trim().is_empty() {
        try_reserve_bounded(out, 2)?;
        out.extend_from_slice(b"{}");
        return Ok(2);
    }

    let (mut nodes, root_idx) = parse_xml_arena(text)?;
    let Some(root) = root_idx else {
        try_reserve_bounded(out, 2)?;
        out.extend_from_slice(b"{}");
        return Ok(2);
    };

    try_reserve_bounded(out, body.len())?;
    emit_xml_arena_to_jsonb(&mut nodes, root, out)?;
    if out.len() > DEFAULT_MAX_BODY_BYTES {
        out.clear();
        return Err(SdkServiceError::internal(
            "response decode failure: decoded JSONB exceeds maximum size",
        ));
    }
    Ok(out.len())
}

fn try_reserve_bounded(out: &mut Vec<u8>, additional: usize) -> Result<(), SdkServiceError> {
    let needed = out.len().checked_add(additional).ok_or_else(|| {
        SdkServiceError::internal("response decode failure: output buffer length overflow")
    })?;
    if needed > DEFAULT_MAX_BODY_BYTES {
        return Err(SdkServiceError::internal(
            "response decode failure: output exceeds maximum body size",
        ));
    }
    out.try_reserve(additional).map_err(|_| {
        SdkServiceError::internal("response decode failure: output buffer allocation failed")
    })
}

fn trim_ascii_whitespace(mut bytes: &[u8]) -> &[u8] {
    while let Some((&first, rest)) = bytes.split_first() {
        if first.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    while let Some((&last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum JsonContainer {
    Object,
    Array,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum JsonExpect {
    Value,
    ArrayValueOrEnd,
    ObjectKeyOrEnd,
    ObjectKey,
    ObjectColon,
    ObjectCommaOrEnd,
    ArrayCommaOrEnd,
    Done,
}

fn after_json_value(stack: &[JsonContainer]) -> JsonExpect {
    match stack.last().copied() {
        Some(JsonContainer::Object) => JsonExpect::ObjectCommaOrEnd,
        Some(JsonContainer::Array) => JsonExpect::ArrayCommaOrEnd,
        None => JsonExpect::Done,
    }
}

fn validate_json_bytes(input: &[u8]) -> Result<(), SdkServiceError> {
    let mut stack: Vec<JsonContainer> = Vec::new();
    stack
        .try_reserve(16)
        .map_err(|_| SdkServiceError::internal("response decode failure: validator OOM"))?;
    let mut expect = JsonExpect::Value;
    let mut pos: usize = 0;

    for _step in 0..=input.len() {
        pos = skip_json_ws(input, pos);
        let Some(&byte) = input.get(pos) else {
            break;
        };
        let (next_pos, next_expect) = step_json_validator(input, pos, byte, expect, &mut stack)?;
        pos = next_pos;
        expect = next_expect;
    }

    if !stack.is_empty() || expect != JsonExpect::Done || pos < input.len() {
        return Err(SdkServiceError::internal(
            "response decode failure: incomplete or malformed JSON",
        ));
    }
    Ok(())
}

fn skip_json_ws(input: &[u8], mut pos: usize) -> usize {
    while let Some(&byte) = input.get(pos) {
        if matches!(byte, b' ' | b'\t' | b'\n' | b'\r') {
            pos = pos.saturating_add(1);
        } else {
            break;
        }
    }
    pos
}

fn step_json_validator(
    input: &[u8],
    pos: usize,
    byte: u8,
    expect: JsonExpect,
    stack: &mut Vec<JsonContainer>,
) -> Result<(usize, JsonExpect), SdkServiceError> {
    match expect {
        JsonExpect::Value => parse_json_value(input, pos, byte, stack),
        JsonExpect::ArrayValueOrEnd => {
            if byte == b']' {
                let _ = stack.pop();
                Ok((pos.saturating_add(1), after_json_value(stack)))
            } else {
                parse_json_value(input, pos, byte, stack)
            }
        }
        JsonExpect::ObjectKeyOrEnd => {
            if byte == b'}' {
                let _ = stack.pop();
                Ok((pos.saturating_add(1), after_json_value(stack)))
            } else if byte == b'"' {
                let next = scan_json_string(input, pos)?;
                Ok((next, JsonExpect::ObjectColon))
            } else {
                Err(SdkServiceError::internal(
                    "response decode failure: expected JSON object key or '}'",
                ))
            }
        }
        JsonExpect::ObjectKey => {
            if byte == b'"' {
                let next = scan_json_string(input, pos)?;
                Ok((next, JsonExpect::ObjectColon))
            } else {
                Err(SdkServiceError::internal(
                    "response decode failure: expected JSON object key",
                ))
            }
        }
        JsonExpect::ObjectColon => {
            if byte == b':' {
                Ok((pos.saturating_add(1), JsonExpect::Value))
            } else {
                Err(SdkServiceError::internal(
                    "response decode failure: expected ':' in JSON object",
                ))
            }
        }
        JsonExpect::ObjectCommaOrEnd => match byte {
            b',' => Ok((pos.saturating_add(1), JsonExpect::ObjectKey)),
            b'}' => {
                let _ = stack.pop();
                Ok((pos.saturating_add(1), after_json_value(stack)))
            }
            _ => Err(SdkServiceError::internal(
                "response decode failure: expected ',' or '}' in JSON object",
            )),
        },
        JsonExpect::ArrayCommaOrEnd => match byte {
            b',' => Ok((pos.saturating_add(1), JsonExpect::Value)),
            b']' => {
                let _ = stack.pop();
                Ok((pos.saturating_add(1), after_json_value(stack)))
            }
            _ => Err(SdkServiceError::internal(
                "response decode failure: expected ',' or ']' in JSON array",
            )),
        },
        JsonExpect::Done => Err(SdkServiceError::internal(
            "response decode failure: trailing tokens after JSON value",
        )),
    }
}

fn parse_json_value(
    input: &[u8],
    pos: usize,
    byte: u8,
    stack: &mut Vec<JsonContainer>,
) -> Result<(usize, JsonExpect), SdkServiceError> {
    match byte {
        b'{' => {
            push_json_container(stack, JsonContainer::Object)?;
            Ok((pos.saturating_add(1), JsonExpect::ObjectKeyOrEnd))
        }
        b'[' => {
            push_json_container(stack, JsonContainer::Array)?;
            Ok((pos.saturating_add(1), JsonExpect::ArrayValueOrEnd))
        }
        b'"' => Ok((scan_json_string(input, pos)?, after_json_value(stack))),
        b'-' | b'0'..=b'9' => Ok((scan_json_number(input, pos)?, after_json_value(stack))),
        b't' => match_json_literal(input, pos, b"true", stack),
        b'f' => match_json_literal(input, pos, b"false", stack),
        b'n' => match_json_literal(input, pos, b"null", stack),
        _ => Err(SdkServiceError::internal(
            "response decode failure: unexpected token in JSON",
        )),
    }
}

fn push_json_container(
    stack: &mut Vec<JsonContainer>,
    container: JsonContainer,
) -> Result<(), SdkServiceError> {
    if stack.len() >= MAX_NESTING_DEPTH {
        return Err(SdkServiceError::internal(
            "response decode failure: JSON nesting exceeds maximum depth",
        ));
    }
    stack
        .try_reserve(1)
        .map_err(|_| SdkServiceError::internal("response decode failure: validator stack OOM"))?;
    stack.push(container);
    Ok(())
}

fn match_json_literal(
    input: &[u8],
    pos: usize,
    literal: &[u8],
    stack: &[JsonContainer],
) -> Result<(usize, JsonExpect), SdkServiceError> {
    let end = pos.checked_add(literal.len()).ok_or_else(|| {
        SdkServiceError::internal("response decode failure: JSON literal overflow")
    })?;
    if input.get(pos..end) == Some(literal) {
        Ok((end, after_json_value(stack)))
    } else {
        Err(SdkServiceError::internal(
            "response decode failure: invalid JSON literal",
        ))
    }
}

fn scan_json_string(input: &[u8], start: usize) -> Result<usize, SdkServiceError> {
    let mut pos = start.saturating_add(1);
    while let Some(&byte) = input.get(pos) {
        if byte == b'"' {
            return Ok(pos.saturating_add(1));
        }
        if byte == b'\\' {
            let esc_pos = pos.saturating_add(1);
            let Some(&esc) = input.get(esc_pos) else {
                return Err(SdkServiceError::internal(
                    "response decode failure: unterminated JSON escape",
                ));
            };
            match esc {
                b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => {
                    pos = esc_pos.saturating_add(1);
                }
                b'u' => {
                    let hex_start = esc_pos.saturating_add(1);
                    let hex_end = hex_start.saturating_add(4);
                    let Some(hex_slice) = input.get(hex_start..hex_end) else {
                        return Err(SdkServiceError::internal(
                            "response decode failure: truncated \\u escape in JSON",
                        ));
                    };
                    if !hex_slice.iter().all(u8::is_ascii_hexdigit) {
                        return Err(SdkServiceError::internal(
                            "response decode failure: invalid hex in \\u escape",
                        ));
                    }
                    pos = hex_end;
                }
                _ => {
                    return Err(SdkServiceError::internal(
                        "response decode failure: invalid escape sequence in JSON string",
                    ));
                }
            }
        } else {
            pos = pos.saturating_add(1);
        }
    }
    Err(SdkServiceError::internal(
        "response decode failure: unterminated JSON string",
    ))
}

fn scan_json_number(input: &[u8], mut pos: usize) -> Result<usize, SdkServiceError> {
    if input.get(pos) == Some(&b'-') {
        pos = pos.saturating_add(1);
    }
    match input.get(pos) {
        Some(b'0') => pos = pos.saturating_add(1),
        Some(b'1'..=b'9') => {
            pos = pos.saturating_add(1);
            while matches!(input.get(pos), Some(b'0'..=b'9')) {
                pos = pos.saturating_add(1);
            }
        }
        _ => {
            return Err(SdkServiceError::internal(
                "response decode failure: invalid JSON number",
            ));
        }
    }
    if input.get(pos) == Some(&b'.') {
        pos = pos.saturating_add(1);
        if !matches!(input.get(pos), Some(b'0'..=b'9')) {
            return Err(SdkServiceError::internal(
                "response decode failure: invalid fractional JSON number",
            ));
        }
        while matches!(input.get(pos), Some(b'0'..=b'9')) {
            pos = pos.saturating_add(1);
        }
    }
    if matches!(input.get(pos), Some(b'e' | b'E')) {
        pos = pos.saturating_add(1);
        if matches!(input.get(pos), Some(b'+' | b'-')) {
            pos = pos.saturating_add(1);
        }
        if !matches!(input.get(pos), Some(b'0'..=b'9')) {
            return Err(SdkServiceError::internal(
                "response decode failure: invalid JSON number exponent",
            ));
        }
        while matches!(input.get(pos), Some(b'0'..=b'9')) {
            pos = pos.saturating_add(1);
        }
    }
    Ok(pos)
}

struct XmlNode<'a> {
    name: &'a str,
    text: Cow<'a, str>,
    self_closing: bool,
    emitted: bool,
    first_child: Option<usize>,
    last_child: Option<usize>,
    next_sibling: Option<usize>,
}

impl<'a> XmlNode<'a> {
    fn new(name: &'a str, self_closing: bool) -> Self {
        Self {
            name,
            text: Cow::Borrowed(""),
            self_closing,
            emitted: false,
            first_child: None,
            last_child: None,
            next_sibling: None,
        }
    }

    /// Appends character data. Text is kept only for leaf elements (text
    /// that follows a child element is ignored, as before), but text split by
    /// comments, processing instructions or CDATA sections is concatenated
    /// rather than overwritten.
    fn append_text(&mut self, segment: Cow<'a, str>) {
        if self.first_child.is_some() || segment.is_empty() {
            return;
        }
        if self.text.is_empty() {
            self.text = segment;
        } else {
            self.text.to_mut().push_str(&segment);
        }
    }
}

fn xml_decode_err(detail: &str) -> SdkServiceError {
    SdkServiceError::internal(format!("response decode failure: {detail}"))
}

/// Re-escapes CDATA content so the shared entity decoder used at emit time
/// restores it verbatim instead of interpreting `&` sequences inside it.
fn escape_cdata(raw: &str) -> Cow<'_, str> {
    if !raw.contains(['&', '<']) {
        return Cow::Borrowed(raw);
    }
    let mut escaped = String::with_capacity(raw.len().saturating_add(16));
    for ch in raw.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            other => escaped.push(other),
        }
    }
    Cow::Owned(escaped)
}

/// Finds the `>` that closes a start or end tag, skipping over `>` that
/// appears inside quoted attribute values. `tag` starts just after the `<`.
fn find_tag_end(tag: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, byte) in tag.bytes().enumerate() {
        match (quote, byte) {
            (Some(q), b) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'>') => return Some(idx),
            (None, _) => {}
        }
    }
    None
}

fn parse_xml_arena(text: &str) -> Result<(Vec<XmlNode<'_>>, Option<usize>), SdkServiceError> {
    let mut nodes: Vec<XmlNode<'_>> = Vec::new();
    let mut open_stack: Vec<usize> = Vec::new();
    let mut root_idx: Option<usize> = None;
    let mut rest = text;

    while let Some(lt) = rest.find('<') {
        let (before_lt, markup) = rest.split_at(lt);
        if !before_lt.is_empty()
            && let Some(&open_idx) = open_stack.last()
            && let Some(node) = nodes.get_mut(open_idx)
        {
            node.append_text(Cow::Borrowed(before_lt));
        }

        if let Some(after) = markup.strip_prefix("<!--") {
            let Some((_, remaining)) = after.split_once("-->") else {
                return Err(xml_decode_err("unterminated XML comment"));
            };
            rest = remaining;
            continue;
        }
        if let Some(after) = markup.strip_prefix("<![CDATA[") {
            let Some((cdata, remaining)) = after.split_once("]]>") else {
                return Err(xml_decode_err("unterminated XML CDATA section"));
            };
            if let Some(&open_idx) = open_stack.last()
                && let Some(node) = nodes.get_mut(open_idx)
            {
                node.append_text(escape_cdata(cdata));
            }
            rest = remaining;
            continue;
        }
        if markup.starts_with("<!") {
            return Err(xml_decode_err(
                "XML document type declarations are not supported",
            ));
        }
        if let Some(after) = markup.strip_prefix("<?") {
            let Some((_, remaining)) = after.split_once("?>") else {
                return Err(xml_decode_err("unterminated XML processing instruction"));
            };
            rest = remaining;
            continue;
        }

        let tag = markup.get(1..).unwrap_or("");
        let Some(tag_end) = find_tag_end(tag) else {
            return Err(xml_decode_err("unterminated XML tag"));
        };
        let tag_content = tag.get(..tag_end).unwrap_or("");
        rest = tag.get(tag_end.saturating_add(1)..).unwrap_or("");
        let trimmed = tag_content.trim();
        if trimmed.is_empty() {
            continue;
        }
        process_xml_tag(trimmed, &mut nodes, &mut open_stack, &mut root_idx)?;
    }

    if !open_stack.is_empty() {
        return Err(xml_decode_err("unclosed XML element"));
    }
    Ok((nodes, root_idx))
}

fn process_xml_tag<'a>(
    trimmed: &'a str,
    nodes: &mut Vec<XmlNode<'a>>,
    open_stack: &mut Vec<usize>,
    root_idx: &mut Option<usize>,
) -> Result<(), SdkServiceError> {
    if let Some(close_raw) = trimmed.strip_prefix('/') {
        let close_name = close_raw.trim();
        let Some(open_idx) = open_stack.pop() else {
            return Err(SdkServiceError::internal(format!(
                "response decode failure: unexpected closing XML tag </{close_name}>"
            )));
        };
        let open_name = nodes.get(open_idx).map_or("", |n| n.name);
        if open_name != close_name {
            return Err(SdkServiceError::internal(format!(
                "response decode failure: mismatched XML tag <{open_name}> vs </{close_name}>"
            )));
        }
        return Ok(());
    }

    let (name_src, self_closing) = match trimmed.strip_suffix('/') {
        Some(sc) => (sc, true),
        None => (trimmed, false),
    };
    let name = name_src.split_whitespace().next().unwrap_or("");
    if name.is_empty() {
        return Ok(());
    }
    let idx = push_xml_node(nodes, XmlNode::new(name, self_closing))?;
    if let Some(&parent_idx) = open_stack.last() {
        attach_xml_child(nodes, parent_idx, idx);
    } else if root_idx.is_some() {
        return Err(xml_decode_err(
            "XML document has more than one root element",
        ));
    } else {
        *root_idx = Some(idx);
    }
    if !self_closing {
        if open_stack.len() >= MAX_NESTING_DEPTH {
            return Err(SdkServiceError::internal(
                "response decode failure: XML nesting exceeds maximum depth",
            ));
        }
        open_stack
            .try_reserve(1)
            .map_err(|_| SdkServiceError::internal("response decode failure: XML stack OOM"))?;
        open_stack.push(idx);
    }
    Ok(())
}

fn push_xml_node<'a>(
    nodes: &mut Vec<XmlNode<'a>>,
    node: XmlNode<'a>,
) -> Result<usize, SdkServiceError> {
    if nodes.len() >= MAX_XML_NODES {
        return Err(SdkServiceError::internal(
            "response decode failure: XML element count exceeds limit",
        ));
    }
    nodes
        .try_reserve(1)
        .map_err(|_| SdkServiceError::internal("response decode failure: XML arena OOM"))?;
    let idx = nodes.len();
    nodes.push(node);
    Ok(idx)
}

fn attach_xml_child(nodes: &mut [XmlNode<'_>], parent_idx: usize, child_idx: usize) {
    let prev_last = nodes.get(parent_idx).and_then(|p| p.last_child);
    if let Some(last_idx) = prev_last {
        if let Some(last_node) = nodes.get_mut(last_idx) {
            last_node.next_sibling = Some(child_idx);
        }
    } else if let Some(parent) = nodes.get_mut(parent_idx) {
        parent.first_child = Some(child_idx);
    }
    if let Some(parent) = nodes.get_mut(parent_idx) {
        parent.last_child = Some(child_idx);
    }
}

enum EmitFrame {
    NodeValue(usize),
    ObjectFields {
        next_child: Option<usize>,
        wrote_any: bool,
    },
    ArrayItems {
        name_node: usize,
        next_sibling: Option<usize>,
    },
}

fn emit_xml_arena_to_jsonb(
    nodes: &mut [XmlNode<'_>],
    root_idx: usize,
    out: &mut Vec<u8>,
) -> Result<(), SdkServiceError> {
    let root_name = nodes.get(root_idx).map_or("", |n| n.name);
    let mut unescape_scratch: Vec<u8> = Vec::new();
    let mut emit_stack: Vec<EmitFrame> = Vec::new();
    emit_stack
        .try_reserve(32)
        .map_err(|_| SdkServiceError::internal("response decode failure: emit stack OOM"))?;

    push_byte_bounded(out, b'{')?;
    write_jsonb_text_bounded(out, root_name.as_bytes(), &mut unescape_scratch, false)?;
    push_byte_bounded(out, b':')?;
    emit_stack.push(EmitFrame::NodeValue(root_idx));

    let max_steps = nodes.len().saturating_mul(4).saturating_add(4);
    for _step in 0..max_steps {
        let Some(frame) = emit_stack.pop() else {
            break;
        };
        step_xml_emit(frame, nodes, out, &mut unescape_scratch, &mut emit_stack)?;
    }

    push_byte_bounded(out, b'}')
}

fn step_xml_emit(
    frame: EmitFrame,
    nodes: &mut [XmlNode<'_>],
    out: &mut Vec<u8>,
    unescape_scratch: &mut Vec<u8>,
    emit_stack: &mut Vec<EmitFrame>,
) -> Result<(), SdkServiceError> {
    match frame {
        EmitFrame::NodeValue(idx) => {
            let Some(node) = nodes.get(idx) else {
                return Ok(());
            };
            if node.self_closing {
                try_reserve_bounded(out, 4)?;
                out.extend_from_slice(b"null");
            } else if let Some(first_child) = node.first_child {
                push_byte_bounded(out, b'{')?;
                push_emit_frame(
                    emit_stack,
                    EmitFrame::ObjectFields {
                        next_child: Some(first_child),
                        wrote_any: false,
                    },
                )?;
            } else {
                let text = node.text.trim().as_bytes();
                write_jsonb_text_bounded(out, text, unescape_scratch, true)?;
            }
        }
        EmitFrame::ObjectFields {
            next_child,
            wrote_any,
        } => {
            emit_object_field_step(
                next_child,
                wrote_any,
                nodes,
                out,
                unescape_scratch,
                emit_stack,
            )?;
        }
        EmitFrame::ArrayItems {
            name_node,
            next_sibling,
        } => {
            emit_array_item_step(name_node, next_sibling, nodes, out, emit_stack)?;
        }
    }
    Ok(())
}

fn emit_object_field_step(
    mut cursor: Option<usize>,
    wrote_any: bool,
    nodes: &mut [XmlNode<'_>],
    out: &mut Vec<u8>,
    unescape_scratch: &mut Vec<u8>,
    emit_stack: &mut Vec<EmitFrame>,
) -> Result<(), SdkServiceError> {
    while let Some(idx) = cursor {
        if nodes.get(idx).is_some_and(|n| !n.emitted) {
            break;
        }
        cursor = nodes.get(idx).and_then(|n| n.next_sibling);
    }
    let Some(child_idx) = cursor else {
        return push_byte_bounded(out, b'}');
    };
    let (child_name, next_sib) = match nodes.get_mut(child_idx) {
        Some(node) => {
            node.emitted = true;
            (node.name, node.next_sibling)
        }
        None => return push_byte_bounded(out, b'}'),
    };
    if wrote_any {
        push_byte_bounded(out, b',')?;
    }
    write_jsonb_text_bounded(out, child_name.as_bytes(), unescape_scratch, false)?;
    push_byte_bounded(out, b':')?;

    push_emit_frame(
        emit_stack,
        EmitFrame::ObjectFields {
            next_child: next_sib,
            wrote_any: true,
        },
    )?;
    if has_duplicate_sibling(nodes, next_sib, child_name) {
        push_byte_bounded(out, b'[')?;
        push_emit_frame(
            emit_stack,
            EmitFrame::ArrayItems {
                name_node: child_idx,
                next_sibling: next_sib,
            },
        )?;
    }
    push_emit_frame(emit_stack, EmitFrame::NodeValue(child_idx))
}

fn emit_array_item_step(
    name_node: usize,
    mut cursor: Option<usize>,
    nodes: &mut [XmlNode<'_>],
    out: &mut Vec<u8>,
    emit_stack: &mut Vec<EmitFrame>,
) -> Result<(), SdkServiceError> {
    let target_name = nodes.get(name_node).map_or("", |n| n.name);
    while let Some(idx) = cursor {
        if nodes
            .get(idx)
            .is_some_and(|n| !n.emitted && n.name == target_name)
        {
            break;
        }
        cursor = nodes.get(idx).and_then(|n| n.next_sibling);
    }
    let Some(sib_idx) = cursor else {
        return push_byte_bounded(out, b']');
    };
    let next_sib = match nodes.get_mut(sib_idx) {
        Some(node) => {
            node.emitted = true;
            node.next_sibling
        }
        None => return push_byte_bounded(out, b']'),
    };
    push_byte_bounded(out, b',')?;
    push_emit_frame(
        emit_stack,
        EmitFrame::ArrayItems {
            name_node,
            next_sibling: next_sib,
        },
    )?;
    push_emit_frame(emit_stack, EmitFrame::NodeValue(sib_idx))
}

fn has_duplicate_sibling(nodes: &[XmlNode<'_>], mut cursor: Option<usize>, name: &str) -> bool {
    while let Some(idx) = cursor {
        let Some(node) = nodes.get(idx) else {
            return false;
        };
        if !node.emitted && node.name == name {
            return true;
        }
        cursor = node.next_sibling;
    }
    false
}

fn push_emit_frame(stack: &mut Vec<EmitFrame>, frame: EmitFrame) -> Result<(), SdkServiceError> {
    stack
        .try_reserve(1)
        .map_err(|_| SdkServiceError::internal("response decode failure: emit stack OOM"))?;
    stack.push(frame);
    Ok(())
}

fn push_byte_bounded(out: &mut Vec<u8>, byte: u8) -> Result<(), SdkServiceError> {
    try_reserve_bounded(out, 1)?;
    out.push(byte);
    Ok(())
}

fn write_jsonb_text_bounded(
    out: &mut Vec<u8>,
    raw: &[u8],
    scratch: &mut Vec<u8>,
    unescape_entities: bool,
) -> Result<(), SdkServiceError> {
    let needs_clean = raw.contains(&b'\0') || (unescape_entities && raw.contains(&b'&'));
    if !needs_clean {
        try_reserve_bounded(out, raw.len().saturating_add(2))?;
        aws_wire::json::write_string(out, raw);
        return Ok(());
    }
    scratch.clear();
    scratch
        .try_reserve(raw.len())
        .map_err(|_| SdkServiceError::internal("response decode failure: unescape scratch OOM"))?;
    if unescape_entities {
        aws_wire::xml::unescape_into(raw, scratch)
            .map_err(|err| SdkServiceError::internal(format!("response decode failure: {err}")))?;
    } else {
        aws_wire::json::push_text(scratch, raw);
    }
    try_reserve_bounded(out, scratch.len().saturating_add(2))?;
    aws_wire::json::write_string(out, scratch);
    Ok(())
}

fn encode_query_form(op: HotPathOp, input: &Value) -> Result<Vec<u8>, SdkServiceError> {
    let mut pairs = Vec::new();
    pairs.push(("Action".to_owned(), op.operation.to_owned()));
    pairs.push(("Version".to_owned(), op.api_version.to_owned()));
    match input {
        Value::Null => {}
        Value::Object(map) => {
            for (key, value) in map {
                flatten_query_param(key, value, &mut pairs);
            }
        }
        _ => {
            return Err(SdkServiceError::invalid_input(
                "AWS query input must be a JSON object or null",
            ));
        }
    }
    let mut out = String::new();
    for (idx, (k, v)) in pairs.iter().enumerate() {
        if idx > 0 {
            out.push('&');
        }
        percent_encode_into(k, &mut out);
        out.push('=');
        percent_encode_into(v, &mut out);
    }
    Ok(out.into_bytes())
}

fn flatten_query_param(prefix: &str, value: &Value, out: &mut Vec<(String, String)>) {
    match value {
        Value::Null => {}
        Value::Bool(b) => out.push((prefix.to_owned(), b.to_string())),
        Value::Number(n) => out.push((prefix.to_owned(), n.to_string())),
        Value::String(s) => out.push((prefix.to_owned(), s.clone())),
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                let member_index = idx.saturating_add(1);
                let key = format!("{prefix}.{member_index}");
                flatten_query_param(&key, item, out);
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                let key = format!("{prefix}.{k}");
                flatten_query_param(&key, v, out);
            }
        }
    }
}

fn encode_rest_query_params(input: &Value) -> Result<String, SdkServiceError> {
    let Value::Object(map) = input else {
        if input.is_null() {
            return Ok(String::new());
        }
        return Err(SdkServiceError::invalid_input(
            "REST query input must be a JSON object or null",
        ));
    };
    let mut out = String::new();
    let mut first = true;
    for (key, value) in map {
        match value {
            Value::Null => {}
            Value::Array(items) => {
                for item in items {
                    let Some(rendered) = render_query_scalar(item) else {
                        return Err(SdkServiceError::invalid_input(format!(
                            "REST query parameter {key} must be a list of scalars"
                        )));
                    };
                    push_query_pair(&mut out, &mut first, key, rendered.as_ref());
                }
            }
            Value::Object(_) => {
                return Err(SdkServiceError::invalid_input(format!(
                    "REST query parameter {key} cannot be an object"
                )));
            }
            scalar => {
                if let Some(rendered) = render_query_scalar(scalar) {
                    push_query_pair(&mut out, &mut first, key, rendered.as_ref());
                }
            }
        }
    }
    Ok(out)
}

fn render_query_scalar(value: &Value) -> Option<Cow<'_, str>> {
    match value {
        Value::String(s) => Some(Cow::Borrowed(s.as_str())),
        Value::Bool(b) => Some(Cow::Borrowed(if *b { "true" } else { "false" })),
        Value::Number(n) => Some(Cow::Owned(n.to_string())),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

fn push_query_pair(out: &mut String, first: &mut bool, key: &str, value: &str) {
    if !*first {
        out.push('&');
    }
    *first = false;
    percent_encode_into(key, out);
    out.push('=');
    percent_encode_into(value, out);
}

fn is_empty_input(input: &Value) -> bool {
    match input {
        Value::Null => true,
        Value::Object(map) => map.values().all(Value::is_null),
        _ => false,
    }
}

fn percent_encode_into(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in input.bytes() {
        let is_unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~');
        if is_unreserved {
            out.push(char::from(byte));
        } else {
            out.push('%');
            let hi = usize::from(byte >> 4);
            let lo = usize::from(byte & 0x0f);
            if let Some(&h) = HEX.get(hi) {
                out.push(char::from(h));
            }
            if let Some(&l) = HEX.get(lo) {
                out.push(char::from(l));
            }
        }
    }
}

/// Decodes XML into a `Value` through the same bounded arena parser as
/// `decode_xml_to_jsonb_into`, so both paths share size, depth and node limits,
/// CDATA and comment handling, and full XML entity decoding.
fn decode_xml_to_json(body: &[u8]) -> Result<Value, SdkServiceError> {
    let mut out = Vec::new();
    decode_xml_to_jsonb_into(body, &mut out)?;
    serde_json::from_slice(&out)
        .map_err(|err| SdkServiceError::internal(format!("response decode failure: {err}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_all_builtin_hot_path_operations() {
        let expected = [
            ("ec2", "DescribeInstances"),
            ("ec2", "DescribeVolumes"),
            ("ec2", "DescribeSecurityGroups"),
            ("iam", "ListRoles"),
            ("s3", "ListBuckets"),
            ("sts", "GetCallerIdentity"),
            ("sagemaker", "ListEndpoints"),
        ];
        for (service, op) in expected {
            assert!(
                supports(service, op),
                "expected {service}:{op} to be supported"
            );
        }
        assert!(!supports("ec2", "NonExistentOp"));
        assert!(!supports("unknown-service", "ListThings"));
    }

    #[test]
    fn encodes_ec2_query_and_sagemaker_json_requests() {
        let ec2_op = lookup_hot_path("ec2", "DescribeInstances");
        assert!(ec2_op.is_some());
        if let Some(op) = ec2_op {
            let encoded = encode_request(
                op,
                &serde_json::json!({"MaxResults": 100, "InstanceIds": ["i-123", "i-456"]}),
            );
            assert!(encoded.is_ok());
            if let Ok(req) = encoded {
                let body = String::from_utf8_lossy(&req.body);
                assert!(body.contains("Action=DescribeInstances"));
                assert!(body.contains("Version=2016-11-15"));
                assert!(body.contains("MaxResults=100"));
                assert!(body.contains("InstanceIds.1=i-123"));
                assert!(body.contains("InstanceIds.2=i-456"));
            }
        }

        let sm_op = lookup_hot_path("sagemaker", "ListEndpoints");
        assert!(sm_op.is_some());
        if let Some(op) = sm_op {
            let encoded = encode_request(op, &serde_json::json!({"MaxResults": 50}));
            assert!(encoded.is_ok());
            if let Ok(req) = encoded {
                assert_eq!(
                    req.headers
                        .get("x-amz-target")
                        .and_then(|v| v.to_str().ok()),
                    Some("SageMaker.ListEndpoints")
                );
                assert_eq!(
                    req.headers
                        .get(http::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok()),
                    Some("application/x-amz-json-1.1")
                );
            }
        }
    }

    #[test]
    fn decodes_sts_xml_response_into_fast_page() {
        let xml = br#"<GetCallerIdentityResponse xmlns="https://sts.amazonaws.com/doc/2011-06-15/">
            <GetCallerIdentityResult>
                <Arn>arn:aws:iam::123456789012:root</Arn>
                <UserId>123456789012</UserId>
                <Account>123456789012</Account>
            </GetCallerIdentityResult>
        </GetCallerIdentityResponse>"#;
        let page = decode_wire_response(
            WireProtocol::AwsQuery,
            StatusCode::OK,
            HeaderMap::new(),
            Some(http::Version::HTTP_2),
            xml,
        );
        assert!(page.is_ok());
        if let Ok(page) = page {
            assert!(page.decode_ns().is_some());
            assert_eq!(
                page.record["GetCallerIdentityResponse"]["GetCallerIdentityResult"]["Account"],
                serde_json::json!("123456789012")
            );
        }
    }

    #[test]
    fn decode_xml_to_jsonb_into_handles_repeated_siblings_entities_and_reuse() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
        <ListAllMyBucketsResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/">
            <Buckets>
                <Bucket><Name>alpha &amp; &quot;beta&quot;</Name><Empty/></Bucket>
                <Bucket><Name>gamma</Name></Bucket>
            </Buckets>
        </ListAllMyBucketsResult>"#;
        let mut out = Vec::new();
        let written = decode_xml_to_jsonb_into(xml, &mut out).expect("decode xml to jsonb");
        assert_eq!(written, out.len());

        let parsed: Value = serde_json::from_slice(&out).expect("valid JSONB output");
        assert_eq!(
            parsed["ListAllMyBucketsResult"]["Buckets"]["Bucket"][0]["Name"],
            serde_json::json!("alpha & \"beta\"")
        );
        assert_eq!(
            parsed["ListAllMyBucketsResult"]["Buckets"]["Bucket"][0]["Empty"],
            Value::Null
        );
        assert_eq!(
            parsed["ListAllMyBucketsResult"]["Buckets"]["Bucket"][1]["Name"],
            serde_json::json!("gamma")
        );

        let empty_written = decode_xml_to_jsonb_into(b"   ", &mut out).expect("empty xml");
        assert_eq!(empty_written, 2);
        assert_eq!(out, b"{}");
    }

    #[test]
    fn decode_xml_to_jsonb_into_rejects_malformed_and_oversized_inputs() {
        let mut out = Vec::new();
        assert!(decode_xml_to_jsonb_into(b"<Open><Mismatch></Open>", &mut out).is_err());
        assert!(decode_xml_to_jsonb_into(b"<Unclosed>", &mut out).is_err());
        assert!(decode_xml_to_jsonb_into(b"<Unterminated", &mut out).is_err());

        let oversized = vec![b' '; DEFAULT_MAX_BODY_BYTES + 1];
        assert!(decode_xml_to_jsonb_into(&oversized, &mut out).is_err());
    }

    #[test]
    fn decode_json_to_jsonb_into_sanitizes_and_reuses_buffer() {
        let raw =
            br#"  {"Endpoints":[{"Name":"ep-\u0000-1","Count":42,"Active":true,"Meta":null}]}  "#;
        let mut out = Vec::new();
        let written = decode_json_to_jsonb_into(raw, &mut out).expect("decode json to jsonb");
        assert_eq!(written, out.len());

        let text = std::str::from_utf8(&out).expect("utf-8 jsonb");
        assert!(
            !text.contains("\\u0000"),
            "NUL escape must be sanitized for PostgreSQL JSONB"
        );
        assert!(text.contains('\u{FFFD}'));
        let parsed: Value = serde_json::from_slice(&out).expect("valid JSONB");
        assert_eq!(parsed["Endpoints"][0]["Count"], serde_json::json!(42));
        assert_eq!(parsed["Endpoints"][0]["Active"], serde_json::json!(true));
        assert_eq!(parsed["Endpoints"][0]["Meta"], Value::Null);

        let empty_written = decode_json_to_jsonb_into(b"", &mut out).expect("empty json");
        assert_eq!(empty_written, 2);
        assert_eq!(out, b"{}");
    }

    #[test]
    fn decode_json_to_jsonb_into_rejects_malformed_deep_and_oversized_inputs() {
        let mut out = Vec::new();
        assert!(decode_json_to_jsonb_into(b"{bad", &mut out).is_err());
        assert!(decode_json_to_jsonb_into(b"{\"a\":1} trailing", &mut out).is_err());
        assert!(decode_json_to_jsonb_into(b"[1, 2,]", &mut out).is_err());

        let mut deep = Vec::new();
        for _ in 0..=MAX_NESTING_DEPTH {
            deep.push(b'[');
        }
        for _ in 0..=MAX_NESTING_DEPTH {
            deep.push(b']');
        }
        assert!(decode_json_to_jsonb_into(&deep, &mut out).is_err());

        let oversized = vec![b' '; DEFAULT_MAX_BODY_BYTES + 1];
        assert!(decode_json_to_jsonb_into(&oversized, &mut out).is_err());
    }
}

#[cfg(test)]
mod generated_table_tests {
    use super::supports;
    use crate::generated_dispatch::{GENERATED_OP_COUNT, GENERATED_SERVICE_COUNT, lookup};

    #[test]
    fn full_344_service_2417_op_dispatch_table_is_wired() {
        assert_eq!(GENERATED_SERVICE_COUNT, 344);
        assert_eq!(GENERATED_OP_COUNT, 2417);
        assert!(supports("accessanalyzer", "ListAnalyzers"));
        assert!(supports("ec2", "DescribeInstances"));
        assert!(supports("sagemaker", "ListEndpoints"));
        assert!(supports("xray", "GetGroups"));
        assert!(!supports("nonexistent-service", "FakeOp"));
        let ec2 = lookup("ec2", "DescribeInstances");
        assert!(ec2.is_some());
    }
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    reason = "test assertions; matches the existing test style"
)]
mod audit_regression_tests {
    use serde_json::json;

    use super::*;

    fn audit_context(region: &str, endpoint_url: Option<&str>) -> FastContext {
        use std::sync::{Arc, Mutex};

        use aws_wire::creds::{CredentialProvider, Credentials};
        use aws_wire::endpoints::EndpointResolver;
        use aws_wire::pool::OriginPool;
        use aws_wire::sigv4::SigV4Signer;
        use uring_net::dns::DnsResolver;
        use uring_net::pacer::DialGate;
        use uring_net::reactor::ReactorConfig;
        use uring_net::tls::TlsConfig;

        let dial_gate = Arc::new(DialGate::new());
        let tls_config = Arc::new(TlsConfig::default_from_env().expect("tls config"));
        let origin_pool = Arc::new(Mutex::new(OriginPool::new(
            Arc::clone(&dial_gate),
            Arc::clone(&tls_config),
        )));
        FastContext::new(crate::context::FastContextOptions {
            region: region.to_owned(),
            endpoint_url: endpoint_url.map(str::to_owned),
            timeout: std::time::Duration::from_secs(5),
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
            reactor_config: ReactorConfig::default(),
            dial_gate,
            dns_resolver: Arc::new(DnsResolver::from_system()),
            tls_config,
            origin_pool,
            signer: Arc::new(Mutex::new(SigV4Signer::new())),
            endpoint_resolver: Arc::new(EndpointResolver::new()),
            credential_provider: Arc::new(CredentialProvider::from_static(Credentials::new(
                "AKIAIOSFODNN7EXAMPLE",
                "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
                None,
            ))),
        })
        .expect("fast context")
    }

    fn hot(service: &str, operation: &str) -> HotPathOp {
        lookup_hot_path(service, operation).expect("hot path op")
    }

    // Defect 1: a NeedDial permit must go back to the pool, or the origin
    // reports AtCapacity forever after a single failed call.
    #[test]
    fn audit_checkout_guard_returns_dial_permit() -> Result<(), SdkServiceError> {
        let ctx = audit_context("us-east-1", None);
        let origin =
            aws_wire::pool::OriginKey::https("ec2.us-east-1.amazonaws.com".to_owned(), 443);
        let shard = ctx.shard_for_host(&origin.host);
        {
            let guard = CheckoutGuard::checkout(shard, &origin)?;
            assert!(matches!(
                guard.checkout,
                Some(aws_wire::pool::CheckoutResult::NeedDial(_))
            ));
            assert_eq!(shard.lock_origin_pool()?.stats(&origin).in_flight_dials, 1);
        }
        assert_eq!(shard.lock_origin_pool()?.stats(&origin).in_flight_dials, 0);
        let again = shard.lock_origin_pool()?.checkout(&origin);
        assert!(matches!(again, aws_wire::pool::CheckoutResult::NeedDial(_)));
        Ok(())
    }

    #[test]
    fn audit_failed_invoke_does_not_leak_pool_capacity() -> Result<(), SdkServiceError> {
        let ctx = audit_context("us-east-1", Some("http://127.0.0.1:1"));
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let origin = aws_wire::pool::OriginKey::http("127.0.0.1".to_owned(), 1);
        for _ in 0..3 {
            let result = runtime.block_on(invoke(&ctx, "sts", "GetCallerIdentity", json!({})));
            let err = result.expect_err("transport is not wired");
            assert!(
                err.to_string().contains("not wired"),
                "unexpected error: {err}"
            );
            let shard = ctx.shard_for_host(&origin.host);
            assert_eq!(shard.lock_origin_pool()?.stats(&origin).in_flight_dials, 0);
        }
        Ok(())
    }

    // Defects 2 and 8: global services sign in their own region, and the
    // endpoint host comes from the endpoint prefix, not the signing name.
    #[test]
    fn audit_iam_in_other_region_signs_with_resolved_region() {
        let ctx = audit_context("us-west-2", None);
        let (resolved, _) =
            plan_hot_request(&ctx, hot("iam", "ListRoles"), &json!({})).expect("plan iam");
        assert_eq!(resolved.signing_region, "us-east-1");
        assert_eq!(resolved.host, "iam.amazonaws.com");
    }

    #[test]
    fn audit_sagemaker_resolves_api_prefix_host() {
        let ctx = audit_context("us-east-1", None);
        let (resolved, _) = plan_hot_request(&ctx, hot("sagemaker", "ListEndpoints"), &json!({}))
            .expect("plan sagemaker");
        assert_eq!(resolved.host, "api.sagemaker.us-east-1.amazonaws.com");
        assert_eq!(hot("sagemaker", "ListEndpoints").signing_name, "sagemaker");
    }

    // Defect 4: an endpoint override with a path must keep that path.
    #[test]
    fn audit_endpoint_override_path_prefix_is_applied() {
        let ctx = audit_context("us-east-1", Some("https://proxy.example.com/aws/"));
        let (_, encoded) =
            plan_hot_request(&ctx, hot("ec2", "DescribeInstances"), &json!({})).expect("plan ec2");
        assert!(
            encoded.path_and_query.starts_with("/aws/"),
            "path was {}",
            encoded.path_and_query
        );
        assert_eq!(join_path_prefix("/aws", "/?a=1"), "/aws/?a=1");
        assert_eq!(join_path_prefix("", "/x"), "/x");
        assert_eq!(join_path_prefix("/", "/x"), "/x");
    }

    // Defect 3: RPC v2 CBOR must not be sent as REST-JSON.
    #[test]
    fn audit_rpc_v2_cbor_is_not_claimed_or_sent() {
        let cbor = crate::generated_dispatch::PACKED_OPS
            .iter()
            .map(crate::generated_dispatch::PackedOp::to_generated_op)
            .find(|op| op.protocol == AwsProtocol::RpcV2Cbor)
            .expect("at least one rpc-v2-cbor op");
        assert!(lookup_hot_path(cbor.service, cbor.operation).is_none());
        assert!(!supports(cbor.service, cbor.operation));
        let ctx = audit_context("us-east-1", None);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        let err = runtime
            .block_on(invoke(&ctx, cbor.service, cbor.operation, json!({})))
            .expect_err("cbor must be refused");
        assert!(
            err.to_string().contains("rpc-v2-cbor"),
            "unexpected error: {err}"
        );
    }

    // Defect 5: a REST-XML write with input must fail loudly, not send an
    // empty body.
    #[test]
    fn audit_rest_xml_body_is_not_silently_dropped() {
        let op = HotPathOp {
            service: "s3",
            operation: "PutBucketTagging",
            signing_name: "s3",
            endpoint_prefix: "s3",
            protocol: WireProtocol::RestXml,
            api_version: "2006-03-01",
            target_prefix: None,
            http_method: "PUT",
            request_uri: "/",
        };
        assert!(encode_request(op, &json!({"Tagging": {"TagSet": []}})).is_err());
        assert!(encode_request(op, &json!({})).is_ok());
        assert!(encode_request(op, &Value::Null).is_ok());
    }

    // Defect 6: lax JSON scanning must still produce valid JSONB for raw
    // control bytes and invalid UTF-8 inside strings.
    #[test]
    fn audit_jsonb_output_is_valid_for_control_bytes_and_bad_utf8() {
        let mut out = Vec::new();
        decode_json_to_jsonb_into(b"{\"a\":\"x\x01y\x00z\",\"b\":\"\xff\xfe\"}", &mut out)
            .expect("decode");
        let parsed: Value = serde_json::from_slice(&out).expect("sanitized jsonb parses");
        assert!(parsed.get("a").and_then(Value::as_str).is_some());
        assert!(!out.contains(&0));
    }

    // Defect 7: CDATA, comments with '>' and quoted attribute values with '>'.
    #[test]
    fn audit_xml_tokenizer_handles_cdata_comments_and_quoted_attributes() {
        let xml = br#"<?xml version="1.0"?>
<R xmlns="urn:x"><!-- a > b --><A note="x > y">one</A><B><![CDATA[a<b & c]]></B><C>pre<!--c-->post</C></R>"#;
        let value = decode_xml_to_json(xml).expect("decode");
        assert_eq!(value["R"]["A"].as_str(), Some("one"));
        assert_eq!(value["R"]["B"].as_str(), Some("a<b & c"));
        assert_eq!(value["R"]["C"].as_str(), Some("prepost"));
    }

    #[test]
    fn audit_xml_rejects_doctype() {
        assert!(decode_xml_to_json(b"<!DOCTYPE x [<!ENTITY e \"boom\">]><x>&e;</x>").is_err());
    }

    // Defect 12: a second root element must not replace the first.
    #[test]
    fn audit_xml_rejects_multiple_roots() {
        assert!(decode_xml_to_json(b"<a>1</a><b>2</b>").is_err());
        let mut out = Vec::new();
        assert!(decode_xml_to_jsonb_into(b"<a>1</a><b>2</b>", &mut out).is_err());
    }

    // Defect 9: the Value decoder shares the bounded decoder's entity handling.
    #[test]
    fn audit_decode_xml_to_json_decodes_numeric_entities() {
        let value = decode_xml_to_json(b"<R><N>&#65;&#x42;&amp;</N></R>").expect("decode");
        assert_eq!(value["R"]["N"].as_str(), Some("AB&"));
    }

    // Defect 10: list query parameters are repeated, not dropped.
    #[test]
    fn audit_rest_query_arrays_are_repeated() {
        let op = HotPathOp {
            service: "example",
            operation: "ListThings",
            signing_name: "example",
            endpoint_prefix: "example",
            protocol: WireProtocol::RestJson1,
            api_version: "2020-01-01",
            target_prefix: None,
            http_method: "GET",
            request_uri: "/things",
        };
        let encoded =
            encode_request(op, &json!({"ids": ["a", "b"], "n": 2})).expect("encode list query");
        assert!(
            encoded.path_and_query.contains("ids=a"),
            "{}",
            encoded.path_and_query
        );
        assert!(
            encoded.path_and_query.contains("ids=b"),
            "{}",
            encoded.path_and_query
        );
        assert!(
            encoded.path_and_query.contains("n=2"),
            "{}",
            encoded.path_and_query
        );
        assert!(encode_request(op, &json!({"nested": {"x": 1}})).is_err());
    }

    // Defect 11: an out-of-range status must be an error, not a fake 500.
    #[test]
    fn audit_invalid_status_is_an_error() {
        let response = aws_wire::pool::WireResponse {
            status: 1000,
            headers: Vec::new(),
            body: Vec::new(),
            protocol: aws_wire::pool::WireProtocol::Http11,
            error_type: None,
            request_id: None,
            retry_after: None,
        };
        assert!(
            decode_hot_response(WireProtocol::AwsJson1_1, response, DEFAULT_MAX_BODY_BYTES)
                .is_err()
        );
    }
}
