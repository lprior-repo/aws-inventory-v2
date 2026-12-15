use bytes::Bytes;
use http::header::{ACCEPT, CONTENT_LENGTH, CONTENT_TYPE};
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Uri};
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::Value;
use inventory_sdk_runtime::{drops_endpoint_prefix, local_control_uri};

use crate::WireError;
use crate::encode::rest::{self, RestParts};
use crate::encode::{self, EncodeError};
use crate::ir::{HostSegment, MemberIr, OperationIr, ServiceIr, ShapeKind};
use crate::sign::S3_CONTROL;

const TARGET: &str = "x-amz-target";
const QUERY_MODE: &str = "x-amzn-query-mode";
const SMITHY_PROTOCOL: &str = "smithy-protocol";
const ACCOUNT: &str = "x-amz-account-id";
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
    let (method, parts) = match service.protocol {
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
    let uri = uri(service, operation, members, &parts, endpoint)?;
    let mut request = Request::new(Bytes::from(parts.body));
    *request.method_mut() = method;
    *request.uri_mut() = uri.parse::<Uri>().map_err(|error| WireError::Request {
        operation: operation.name.clone(),
        detail: error.to_string().into(),
    })?;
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

fn json(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
    content_type: &'static str,
) -> Result<RestParts, EncodeError> {
    let mut parts = rpc_parts("/".to_owned());
    let target = format!("{}.{}", service.target_prefix, operation.name);
    let target = HeaderValue::from_str(&target).map_err(|error| WireError::Request {
        operation: operation.name.clone(),
        detail: error.to_string().into(),
    })?;
    put(&mut parts, CONTENT_TYPE.as_str(), content_type);
    parts
        .headers
        .insert(HeaderName::from_static(TARGET), target);
    encode::json::encode_root(service, operation, members, &mut parts.body)?;
    if service.legacy {
        rest::append_query(service, operation, members, &mut parts.target)?;
    } else if service.aws_query_compatible {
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
    let mut parts = rpc_parts("/".to_owned());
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
            Some(Value::Text(text)) if !text.is_empty() => prefix.push_str(text),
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

fn merge(endpoint_path: &str, target: &str) -> String {
    if endpoint_path.is_empty() {
        return target.to_owned();
    }
    let endpoint_path = endpoint_path.strip_suffix('/').unwrap_or(endpoint_path);
    let target = target.strip_prefix('/').unwrap_or(target);
    format!("{endpoint_path}/{target}")
}

fn uri(
    service: &ServiceIr,
    operation: &OperationIr,
    members: &Members<'_>,
    parts: &RestParts,
    endpoint: &str,
) -> Result<String, EncodeError> {
    let unusable = || WireError::Endpoint {
        endpoint: endpoint.into(),
    };
    let base = endpoint.parse::<Uri>().map_err(|_| unusable())?;
    let scheme = base.scheme_str().ok_or_else(unusable)?;
    let authority = base.authority().ok_or_else(unusable)?;
    let sdk_id = service.sdk_id.as_deref().unwrap_or_default();
    let mut prefix = host_prefix(service, operation, members)?;
    if drops_endpoint_prefix(sdk_id, &prefix, endpoint) {
        prefix.clear();
    }
    let path = match &parts.bucket {
        Some(bucket) => bucket_path(base.path(), bucket)?,
        None => base.path().to_owned(),
    };
    let uri = format!(
        "{scheme}://{prefix}{authority}{}",
        merge(&path, &parts.target)
    );
    let account = parts
        .headers
        .get(ACCOUNT)
        .and_then(|value| value.to_str().ok());
    Ok(match account {
        Some(account) if sdk_id == S3_CONTROL => {
            local_control_uri(endpoint, &uri, account).unwrap_or(uri)
        }
        _ => uri,
    })
}
