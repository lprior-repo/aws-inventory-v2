use aws_smithy_types::error::ErrorMetadata;
use aws_smithy_types::error::metadata::Builder;
use aws_smithy_types::retry::ErrorKind as RetryKind;
use inventory_core::catalog::ErrorKind;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_sdk_runtime::{SdkServiceError, WireResponse};

use crate::ir::{ErrorIr, OperationIr, ServiceIr};
use crate::mirror::{OperationError, SerdeError};

mod cbor;
mod json;
mod xml;

const ERROR_TYPE: &str = "x-amzn-errortype";
const QUERY_ERROR: &str = "x-amzn-query-error";
const REQUEST_ID: &str = "x-amzn-requestid";
const S3_REQUEST_ID: &str = "x-amz-request-id";
const REQUEST_ID_EXTRA: &str = "aws_request_id";
const QUERY_TYPE_EXTRA: &str = "type";

#[derive(Clone, Copy, Debug)]
pub struct Reply<'a> {
    pub status: u16,
    pub body: &'a [u8],
    pub error_type: Option<&'a str>,
    pub query_error: Option<&'a str>,
    pub request_id: Option<&'a str>,
}

#[derive(Debug)]
pub enum Verdict {
    Service {
        meta: ErrorMetadata,
        retry: Option<RetryKind>,
    },
    Undecodable,
    Unparsed(SerdeError),
    Uncoded(OperationError),
}

pub fn service_error(
    service: &ServiceIr,
    operation: &OperationIr,
    response: WireResponse,
) -> SdkServiceError {
    let reply = Reply {
        status: response.status(),
        body: response.body(),
        error_type: response.header(ERROR_TYPE),
        query_error: response.header(QUERY_ERROR),
        request_id: response
            .header(REQUEST_ID)
            .or_else(|| response.header(S3_REQUEST_ID)),
    };
    match verdict(service, operation, &reply) {
        Verdict::Service { meta, retry } => response.service_error(meta, retry),
        Verdict::Undecodable => response.undecodable(),
        Verdict::Unparsed(failure) => response.malformed(Box::new(failure)),
        Verdict::Uncoded(failure) => response.malformed(Box::new(failure)),
    }
}

#[must_use]
pub fn forced(service: &ServiceIr, body: &[u8]) -> bool {
    service.no_error_wrapping && xml::rooted_at_error(body)
}

#[must_use]
pub fn verdict(service: &ServiceIr, operation: &OperationIr, reply: &Reply<'_>) -> Verdict {
    let generated = legacy_dialect(service);
    let meta = if generated {
        match legacy(service, reply) {
            Some(builder) => builder.build(),
            None => return Verdict::Undecodable,
        }
    } else {
        match schema(service, reply) {
            Ok(builder) => identified(builder, reply).build(),
            Err(failure) => return Verdict::Unparsed(failure),
        }
    };
    match retry_for(service, operation, &meta) {
        Some(retry) => Verdict::Service { meta, retry },
        None if generated => Verdict::Undecodable,
        None => Verdict::Uncoded(OperationError::unhandled(meta)),
    }
}

fn identified(builder: Builder, reply: &Reply<'_>) -> Builder {
    match reply.request_id {
        Some(id) => builder.custom(REQUEST_ID_EXTRA, id),
        None => builder,
    }
}

fn legacy_dialect(service: &ServiceIr) -> bool {
    service.legacy
        || matches!(
            service.protocol,
            RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query
        )
}

fn legacy(service: &ServiceIr, reply: &Reply<'_>) -> Option<Builder> {
    match service.protocol {
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 | RuntimeProtocol::RestJson1 => {
            json::legacy(reply.body, reply.error_type)
        }
        RuntimeProtocol::RpcV2Cbor => cbor::legacy(reply.body),
        RuntimeProtocol::RestXml if service.no_error_wrapping => {
            xml::legacy_bare(reply.status, reply.body)
        }
        RuntimeProtocol::RestXml | RuntimeProtocol::AwsQuery => {
            xml::legacy(xml::Layout::Wrapped { request_id: false }, reply.body)
        }
        RuntimeProtocol::Ec2Query => xml::legacy(xml::Layout::Nested, reply.body),
    }
}

fn schema(service: &ServiceIr, reply: &Reply<'_>) -> Result<Builder, SerdeError> {
    match service.protocol {
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 | RuntimeProtocol::RestJson1 => {
            json::schema(reply.body, reply.error_type).map(|builder| query_code(builder, reply))
        }
        RuntimeProtocol::RpcV2Cbor => {
            cbor::schema(reply.body).map(|builder| query_code(builder, reply))
        }
        RuntimeProtocol::RestXml | RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => {
            xml::schema(service.no_error_wrapping, reply.body)
        }
    }
}

fn query_code(builder: Builder, reply: &Reply<'_>) -> Builder {
    match reply.query_error.and_then(|value| value.split_once(';')) {
        Some((code, kind)) => builder.code(code).custom(QUERY_TYPE_EXTRA, kind),
        None => builder,
    }
}

pub(crate) fn sanitize(code: &str) -> &str {
    let inner_code = code.split_once(':').map_or(code, |(head, _)| head);
    inner_code
        .split_once('#')
        .map_or(inner_code, |(_, tail)| tail)
}

fn retry_for(
    service: &ServiceIr,
    operation: &OperationIr,
    meta: &ErrorMetadata,
) -> Option<Option<RetryKind>> {
    meta.code().map(|code| retry_kind(service, operation, code))
}

fn retry_kind(service: &ServiceIr, operation: &OperationIr, code: &str) -> Option<RetryKind> {
    let query_codes = service.aws_query_compatible
        || matches!(
            service.protocol,
            RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query
        );
    operation
        .errors
        .iter()
        .filter_map(|id| service.shape(*id).ok())
        .find_map(|shape| {
            let error = shape.error.as_ref()?;
            let name = match error.code.as_deref() {
                Some(query_code) if query_codes => query_code,
                _ => shape.name.as_ref(),
            };
            (name == code).then_some(error)
        })
        .and_then(retryable)
}

fn retryable(error: &ErrorIr) -> Option<RetryKind> {
    if !error.retryable {
        return None;
    }
    Some(match (error.throttling, error.kind) {
        (true, _) => RetryKind::ThrottlingError,
        (false, ErrorKind::Server) => RetryKind::ServerError,
        (false, ErrorKind::Client) => RetryKind::ClientError,
    })
}

#[cfg(test)]
mod tests;
