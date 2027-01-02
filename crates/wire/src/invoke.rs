use std::collections::BTreeMap;
use std::time::Instant;

use aws_credential_types::provider::ProvideCredentials;
use bytes::Bytes;
use http::{HeaderMap, Request};
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::catalog::{Catalog, CatalogError};
use inventory_core::record::{FieldId, Key, Record, Value};
use inventory_sdk_runtime::{Context, Page, SdkServiceError, WireResponse, duration_ns};

use crate::decode::rest::Response;
use crate::decode::{DecodeContext, DecodeError, cbor, defaults, json, rest, xml};
use crate::encode::{self, EncodeError};
use crate::ir::{OperationIr, ServiceIr};
use crate::services::{Call, Presence, Services};
use crate::{WireError, error, request, sign};

pub const INPUT_MAP: &str = "operation input must be a record map";
pub const UNKNOWN_FIELD: &str = "operation input contains an unknown field";

fn refuse_ungated(
    services: &Services<'_>,
    service: &str,
    operation: &str,
    call: &Call<'_>,
) -> Result<(), SdkServiceError> {
    if services.requires_gate() && !call.gated {
        return Err(unsupported(WireError::UngatedOperation {
            service: service.into(),
            operation: operation.into(),
        }));
    }
    Ok(())
}

#[must_use]
pub fn supports(catalog: Catalog<'_>, service: &str, operation: &str) -> bool {
    matches!(declared(&catalog, service, operation), Ok(true))
}

fn declared(catalog: &Catalog<'_>, service: &str, operation: &str) -> Result<bool, CatalogError> {
    let Some(present_service) = catalog.service(service)? else {
        return Ok(false);
    };
    if !ServiceIr::speaks(present_service)? {
        return Ok(false);
    }
    for candidate in present_service.operations()? {
        if candidate?.name()? == operation {
            return Ok(true);
        }
    }
    Ok(false)
}

struct Invocation<'a, 'services> {
    services: &'a Services<'services>,
    context: &'a Context,
    service: &'a str,
    operation: &'a str,
    input: Value,
    signing_name: Option<&'a str>,
}

pub async fn invoke(
    services: &Services<'_>,
    context: &Context,
    service: &str,
    operation: &str,
    input: Value,
) -> Result<Page, SdkServiceError> {
    dispatch(Invocation {
        services,
        context,
        service,
        operation,
        input,
        signing_name: None,
    })
    .await
}

pub async fn invoke_at(
    services: &Services<'_>,
    context: &Context,
    service: &str,
    operation: &str,
    input: Value,
    signing_name: &str,
) -> Result<Page, SdkServiceError> {
    dispatch(Invocation {
        services,
        context,
        service,
        operation,
        input,
        signing_name: Some(signing_name),
    })
    .await
}

async fn dispatch(invocation: Invocation<'_, '_>) -> Result<Page, SdkServiceError> {
    let Invocation {
        services,
        context,
        service,
        operation,
        input,
        signing_name,
    } = invocation;
    let call = services.call(service, operation).map_err(unsupported)?;
    refuse_ungated(services, service, operation, &call)?;
    let signing_name = match signing_name {
        Some(signing_name) => signing_name,
        None => call.signing_name.ok_or_else(|| WireError::SigningName {
            service: call.service.name.clone(),
        })?,
    };
    dispatch_call(&call, context, input, signing_name).await
}

async fn dispatch_call(
    call: &Call<'_>,
    context: &Context,
    input: Value,
    signing_name: &str,
) -> Result<Page, SdkServiceError> {
    let clock = context.signing_clock();
    let mut response = attempt(call, context, &input, signing_name).await?;
    if matches!(response.status(), 400 | 401 | 403) && context.signing_clock() != clock {
        response = attempt(call, context, &input, signing_name).await?;
    }
    finish(call, context, response)
}

async fn attempt(
    call: &Call<'_>,
    context: &Context,
    input: &Value,
    signing_name: &str,
) -> Result<WireResponse, SdkServiceError> {
    let mut request = prepare(call, context, input)?;
    let provider = context.credentials_provider();
    let signed = async {
        let credentials = provider
            .provide_credentials()
            .await
            .map_err(|error| SdkServiceError::dispatch_failure(Box::new(error)))?;
        sign::sign_at(
            sign::SigningConfig {
                signing_mode: call.signing_mode,
                payload_header_policy: call.payload_header_policy,
                path_mode: call.path_mode,
                signing_name,
                region: context.signing_region().as_ref(),
            },
            credentials,
            context.signing_clock().now(),
            &mut request,
        )
        .map_err(SdkServiceError::dispatch_failure)?;
        Ok(request)
    };
    context.send_signed(signed).await
}

fn unsupported(failure: WireError) -> SdkServiceError {
    match failure {
        WireError::UnknownService { service } | WireError::Protocol { service } => {
            SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))
        }
        WireError::UnknownOperation { service, operation } => SdkServiceError::invalid_input(
            format!("unsupported operation {operation} for {service}"),
        ),
        WireError::Catalog(_)
        | WireError::ShapeReference { .. }
        | WireError::Uri { .. }
        | WireError::Header { .. }
        | WireError::Default { .. }
        | WireError::Capacity
        | WireError::Request { .. }
        | WireError::Endpoint { .. }
        | WireError::BucketAddressing { .. }
        | WireError::SigningName { .. }
        | WireError::MissingEndpoint
        | WireError::UngatedOperation { .. } => SdkServiceError::from(failure),
    }
}

fn prepare(
    call: &Call<'_>,
    context: &Context,
    input: &Value,
) -> Result<Request<Bytes>, SdkServiceError> {
    let Value::Map(fields) = input else {
        return Err(SdkServiceError::invalid_input(INPUT_MAP));
    };
    let shape = call.service.shape(call.operation.input)?;
    let members =
        encode::members(shape, fields, UNKNOWN_FIELD).map_err(EncodeError::into_service_error)?;
    let endpoint = context.endpoint_url().ok_or(WireError::MissingEndpoint)?;
    request::build(call.service, call.operation, &members, endpoint)
        .map_err(EncodeError::into_service_error)
}

fn finish(
    call: &Call<'_>,
    context: &Context,
    response: WireResponse,
) -> Result<Page, SdkServiceError> {
    let complete = response.body_complete();
    let status = response.status();
    if (!(200..300).contains(&status) && status != call.operation.success_code)
        || error::forced(call.service, response.body())
    {
        let failure = error::service_error(call.service, call.operation, response);
        return Err(failure.with_decode_ns(elapsed(complete)));
    }
    let headers = response.headers();
    let decoder = DecodeContext::new(call.service, context.exclusions()).with_plan(call.exclusions);
    let legacy = call.service.legacy;
    let decoded = match decode(&decoder, call.operation, status, &headers, response.body()) {
        Err(failure @ DecodeError::Malformed(_)) => {
            let inner_failure = failure.into_service_error(response, legacy);
            return Err(inner_failure.with_decode_ns(elapsed(complete)));
        }
        other => other,
    };
    let version = response.http_version();
    let (inner_response, absent) = match call.presence {
        Some(presence) => {
            let (inner_response_2, present) = response
                .presence(presence.protocol, &presence.names)
                .map_err(|failure| failure.with_decode_ns(elapsed(complete)))?;
            (inner_response_2, missing(presence, &present))
        }
        None => (response, Vec::new()),
    };
    let record = decoded
        .map_err(|failure| failure.into_service_error(inner_response, legacy))
        .and_then(|fields| convert(&decoder, call.operation, fields, &absent))
        .map_err(|failure| failure.with_decode_ns(elapsed(complete)))?;
    Ok(Page::new(record, headers, version).with_decode_ns(elapsed(complete)))
}

fn missing(presence: &Presence, present: &[bool]) -> Vec<FieldId> {
    presence
        .members
        .iter()
        .filter(|(_, index)| !present.get(*index).copied().unwrap_or(false))
        .map(|(field, _)| *field)
        .collect()
}

fn convert(
    decoder: &DecodeContext<'_>,
    operation: &OperationIr,
    mut fields: BTreeMap<Key, Value>,
    absent: &[FieldId],
) -> Result<Record, SdkServiceError> {
    for field in absent {
        fields.remove(&Key::Field(*field));
    }
    let shape = decoder
        .shape(operation.output)
        .map_err(|failure| SdkServiceError::internal(failure.to_string()))?;
    defaults::fill_except(decoder, shape, &mut fields, 0, absent)
        .map_err(DecodeError::into_input_error)?;
    Record::encode(&Value::Map(fields)).map_err(SdkServiceError::from_record_error)
}

fn decode(
    decoder: &DecodeContext<'_>,
    operation: &OperationIr,
    status: u16,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<BTreeMap<Key, Value>, DecodeError> {
    match decoder.service.protocol {
        RuntimeProtocol::RestJson1 | RuntimeProtocol::RestXml => {
            let response = Response {
                status,
                headers,
                body,
            };
            rest::decode_root(decoder, operation, &response)
        }
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 => {
            json::decode_root(decoder, operation, body)
        }
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => {
            xml::decode_root(decoder, operation, body)
        }
        RuntimeProtocol::RpcV2Cbor => cbor::decode_root(decoder, operation, body),
    }
}

fn elapsed(complete: Option<Instant>) -> Option<u64> {
    complete.map(|at| duration_ns(at.elapsed()))
}
