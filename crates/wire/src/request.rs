use bytes::Bytes;
use http::header::{ACCEPT, CONTENT_LENGTH, CONTENT_TYPE};
use http::uri::{Authority, PathAndQuery};
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Uri};
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::Value;
use inventory_sdk_runtime::{drops_endpoint_prefix, local_control_uri};
use md5::{Digest, Md5};

use crate::WireError;
use crate::encode::rest::{self, RestParts};
use crate::encode::{self, EncodeError};
use crate::ir::{HostSegment, MemberIr, OperationIr, ServiceIr, ShapeKind};
use crate::sign::S3_CONTROL;

const TARGET: &str = "x-amz-target";
const QUERY_MODE: &str = "x-amzn-query-mode";
const SMITHY_PROTOCOL: &str = "smithy-protocol";
const ACCOUNT: &str = "x-amz-account-id";
const API_GATEWAY: &str = "API Gateway";
const GLACIER: &str = "Glacier";
const GLACIER_VERSION: &str = "x-amz-glacier-version";
const GLACIER_API_VERSION: &str = "2012-06-01";
const EMPTY_MD5_BASE64: &str = "1B2M2Y8AsgTpgAmY7PhCfg==";
const CHECKSUM_REQUIRED_OPERATIONS: &[&str] = &[
    "AssociateAccessGrantsIdentityCenter",
    "CreateAccessGrant",
    "CreateAccessGrantsInstance",
    "CreateAccessGrantsLocation",
    "CreateBucket",
    "CreateMultiRegionAccessPoint",
    "DeleteAccessGrant",
    "DeleteAccessGrantsInstance",
    "DeleteAccessGrantsInstanceResourcePolicy",
    "DeleteAccessGrantsLocation",
    "DeleteMultiRegionAccessPoint",
    "DescribeMultiRegionAccessPointOperation",
    "DissociateAccessGrantsIdentityCenter",
    "GetAccessGrant",
    "GetAccessGrantsInstance",
    "GetAccessGrantsInstanceForPrefix",
    "GetAccessGrantsInstanceResourcePolicy",
    "GetAccessGrantsLocation",
    "GetDataAccess",
    "GetMultiRegionAccessPoint",
    "GetMultiRegionAccessPointPolicy",
    "GetMultiRegionAccessPointPolicyStatus",
    "GetMultiRegionAccessPointRoutes",
    "ListAccessGrants",
    "ListAccessGrantsInstances",
    "ListAccessGrantsLocations",
    "ListCallerAccessGrants",
    "ListMultiRegionAccessPoints",
    "PutAccessGrantsInstanceResourcePolicy",
    "PutBucketLifecycleConfiguration",
    "PutBucketPolicy",
    "PutBucketReplication",
    "PutBucketTagging",
    "PutBucketVersioning",
    "PutMultiRegionAccessPointPolicy",
    "SubmitMultiRegionAccessPointRoutes",
    "UpdateAccessGrantsLocation",
];
const JSON_10: &str = "application/x-amz-json-1.0";
const JSON_11: &str = "application/x-amz-json-1.1";
const FORM: &str = "application/x-www-form-urlencoded";
const CBOR: &str = "application/cbor";
const RPC_V2_CBOR: &str = "rpc-v2-cbor";
const TRUE: &str = "true";
const ACCESS_POINT_SUFFIXES: [&str; 3] = ["--x-s3", "--op-s3", "--table-s3"];

type Members<'a> = [(&'a MemberIr, &'a Value)];

pub fn build(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
    endpoint: &str,
) -> Result<Request<Bytes>, EncodeError> {
    let (method, mut parts) = match service.protocol {
        RuntimeProtocol::RestJson1 | RuntimeProtocol::RestXml => (
            operation.method.clone(),
            rest::encode(service, operation, members)?,
        ),
        RuntimeProtocol::AwsJson10 => (Method::POST, json(service, operation, members, JSON_10)?),
        RuntimeProtocol::AwsJson11 => (Method::POST, json(service, operation, members, JSON_11)?),
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => {
            (Method::POST, query(service, operation, members)?)
        }
        RuntimeProtocol::RpcV2Cbor => (Method::POST, cbor(service, operation, members)?),
    };
    if service.sdk_id.as_deref() == Some(API_GATEWAY) {
        put(&mut parts, ACCEPT.as_str(), "application/json");
    }
    if service.sdk_id.as_deref() == Some(GLACIER) {
        put(&mut parts, GLACIER_VERSION, GLACIER_API_VERSION);
    }
    if service.sdk_id.as_deref() == Some(S3_CONTROL)
        && CHECKSUM_REQUIRED_OPERATIONS.contains(&operation.name.as_ref())
    {
        content_md5(&mut parts, operation)?;
    }
    let uri = uri(service, operation, members, &mut parts, endpoint)?;
    let mut request = Request::new(Bytes::from(parts.body));
    *request.method_mut() = method;
    *request.uri_mut() = uri;
    *request.headers_mut() = parts.headers;
    Ok(request)
}

fn put(parts: &mut RestParts, name: &'static str, value: &'static str) {
    parts.headers.insert(
        HeaderName::from_static(name),
        HeaderValue::from_static(value),
    );
}

fn rpc_parts(target: String) -> RestParts {
    RestParts {
        target,
        headers: HeaderMap::new(),
        body: Vec::new(),
        bucket: None,
    }
}

fn length(parts: &mut RestParts) {
    parts
        .headers
        .insert(CONTENT_LENGTH, HeaderValue::from(parts.body.len()));
}
fn content_md5(parts: &mut RestParts, operation: &OperationIr) -> Result<(), EncodeError> {
    if parts.body.is_empty() {
        parts
            .headers
            .insert("content-md5", HeaderValue::from_static(EMPTY_MD5_BASE64));
        return Ok(());
    }
    let digest = Md5::digest(&parts.body);
    let encoded = aws_smithy_types::base64::encode(&digest);
    let value =
        HeaderValue::from_bytes(encoded.as_bytes()).map_err(|error| WireError::Request {
            operation: operation.name.clone(),
            detail: error.to_string().into(),
        })?;
    parts.headers.insert("content-md5", value);
    Ok(())
}

fn json(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
    content_type: &'static str,
) -> Result<RestParts, EncodeError> {
    let mut parts = rpc_parts(String::new());
    let target = format!("{}.{}", service.target_prefix, operation.name);
    let target = HeaderValue::from_maybe_shared(Bytes::from(target)).map_err(|error| {
        WireError::Request {
            operation: operation.name.clone(),
            detail: error.to_string().into(),
        }
    })?;
    put(&mut parts, CONTENT_TYPE.as_str(), content_type);
    parts
        .headers
        .insert(HeaderName::from_static(TARGET), target);
    encode::json::encode_root(service, operation, members, &mut parts.body)?;
    if !service.legacy && service.aws_query_compatible {
        put(&mut parts, QUERY_MODE, TRUE);
    }
    length(&mut parts);
    Ok(parts)
}

fn query(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
) -> Result<RestParts, EncodeError> {
    let mut parts = rpc_parts(String::new());
    put(&mut parts, CONTENT_TYPE.as_str(), FORM);
    encode::query::encode_root(service, operation, members, &mut parts.body)?;
    length(&mut parts);
    Ok(parts)
}

fn cbor(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
) -> Result<RestParts, EncodeError> {
    let mut parts = rpc_parts(format!(
        "/service/{}/operation/{}",
        service.target_prefix, operation.name
    ));
    put(&mut parts, SMITHY_PROTOCOL, RPC_V2_CBOR);
    put(&mut parts, ACCEPT.as_str(), CBOR);
    let unit = matches!(service.shape(operation.input)?.kind, ShapeKind::Unit);
    if !(service.legacy && unit) {
        put(&mut parts, CONTENT_TYPE.as_str(), CBOR);
        encode::cbor::encode_root(service, operation, members, &mut parts.body)?;
    }
    if service.legacy {
        rest::append_query(service, operation, members, &mut parts.target)?;
    } else if service.aws_query_compatible {
        put(&mut parts, QUERY_MODE, TRUE);
    }
    length(&mut parts);
    Ok(parts)
}

fn host_prefix(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
) -> Result<String, EncodeError> {
    if operation.host_prefix.is_empty() {
        return Ok(String::new());
    }
    let shape = service.shape(operation.input)?;
    let mut prefix = String::new();
    for segment in &operation.host_prefix {
        let position = match segment {
            HostSegment::Literal(text) => {
                prefix.push_str(text);
                continue;
            }
            HostSegment::Label { member } => *member,
        };
        let label = shape
            .member(position)
            .ok_or_else(|| EncodeError::shape(shape))?;
        let value = members
            .iter()
            .find(|(candidate, _)| candidate.field == label.field)
            .map(|(_, value)| *value);
        match value {
            Some(Value::Text(text))
                if !text.is_empty()
                    && text
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.')) =>
            {
                prefix.push_str(text)
            }
            Some(Value::Text(text)) if !text.is_empty() => {
                return Err(EncodeError::invalid(format!(
                    "invalid endpoint label {}",
                    label.name
                )));
            }
            _ => {
                return Err(EncodeError::invalid(format!(
                    "{} was unset or empty but must be set as part of the endpoint prefix",
                    label.name
                )));
            }
        }
    }
    Ok(prefix)
}

fn bucket_path(base: &str, bucket: &str) -> Result<String, EncodeError> {
    let special = bucket.starts_with("arn:")
        || ACCESS_POINT_SUFFIXES
            .iter()
            .any(|suffix| bucket.ends_with(suffix));
    if special || bucket.is_empty() {
        return Err(WireError::BucketAddressing {
            bucket: bucket.into(),
        }
        .into());
    }
    let base = base.strip_suffix('/').unwrap_or(base);
    Ok(format!("{base}/{}", rest::strict(bucket)))
}

fn uri(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
    parts: &mut RestParts,
    endpoint: &str,
) -> Result<Uri, EncodeError> {
    let unusable = || WireError::Endpoint {
        endpoint: endpoint.into(),
    };
    let invalid = |error: http::uri::InvalidUri| WireError::Request {
        operation: operation.name.clone(),
        detail: error.to_string().into(),
    };
    let base = endpoint.parse::<Uri>().map_err(|_| unusable())?;
    let authority = base.authority().ok_or_else(unusable)?;
    base.scheme().ok_or_else(unusable)?;
    let sdk_id = service.sdk_id.as_deref().unwrap_or_default();
    let regional_control =
        sdk_id == S3_CONTROL && operation.name.as_ref() == "ListAccessPointsForDirectoryBuckets";
    let mut prefix = if regional_control {
        String::new()
    } else {
        host_prefix(service, operation, members)?
    };
    let account = parts
        .headers
        .get(ACCOUNT)
        .and_then(|value| value.to_str().ok());
    if sdk_id == S3_CONTROL
        && !regional_control
        && prefix.is_empty()
        && let Some(account) = account
    {
        if account.len() != 12 || !account.bytes().all(|b| b.is_ascii_digit()) {
            return Err(EncodeError::invalid("invalid S3 Control account ID"));
        }
        prefix.push_str(account);
        prefix.push('.');
    }
    let prefixed = if prefix.is_empty() || drops_endpoint_prefix(sdk_id, &prefix, endpoint) {
        None
    } else {
        prefix.push_str(authority.as_str());
        Some(Authority::from_maybe_shared(Bytes::from(prefix)).map_err(invalid)?)
    };
    let path = if parts.target.is_empty() && parts.bucket.is_none() && base.path() == "/" {
        PathAndQuery::from_static("/")
    } else {
        if parts.target.is_empty() {
            parts.target.push('/');
        }
        let path = path(
            base.path(),
            parts.bucket.as_deref(),
            std::mem::take(&mut parts.target),
        )?;
        PathAndQuery::from_maybe_shared(Bytes::from(path)).map_err(invalid)?
    };
    let mut target = base.into_parts();
    if let Some(authority) = prefixed {
        target.authority = Some(authority);
    }
    target.path_and_query = Some(path);
    let result = Uri::from_parts(target).map_err(|_| unusable())?;
    if sdk_id == S3_CONTROL
        && result.scheme_str() == Some("https")
        && let Some(account) = account
        && let Some(local) = local_control_uri(endpoint, &result.to_string(), account)
    {
        return Ok(local.parse().map_err(invalid)?);
    }
    Ok(result)
}

fn path(base: &str, bucket: Option<&str>, target: String) -> Result<String, EncodeError> {
    let mut path = match bucket {
        Some(bucket) => bucket_path(base, bucket)?,
        None if base.is_empty() || base == "/" => return Ok(target),
        None => {
            let mut path = String::with_capacity(base.len().saturating_add(target.len()));
            path.push_str(base.strip_suffix('/').unwrap_or(base));
            path
        }
    };
    path.push_str(&target);
    Ok(path)
}
