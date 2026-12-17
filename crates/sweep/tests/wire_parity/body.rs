use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::Value;
use inventory_wire::{OperationIr, ServiceIr};

use super::Capture;

mod cbor;
mod form;
mod json;
mod rest;
mod shared;
mod xml;

pub type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub fn verify_request(
    service: &ServiceIr,
    operation: &OperationIr,
    input: &Value,
    capture: &Capture,
) -> TestResult {
    match service.protocol {
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => {
            if capture.method != http::Method::POST || capture.uri.path() != "/" {
                return Err(format!(
                    "query request must use POST /, got {} {}",
                    capture.method,
                    capture.uri.path()
                )
                .into());
            }
        }
        RuntimeProtocol::RpcV2Cbor => {
            let expected = format!(
                "/service/{}/operation/{}",
                service.target_prefix, operation.name
            );
            if capture.method != http::Method::POST || capture.uri.path() != expected {
                return Err(format!(
                    "RPC request must use POST {expected}, got {} {}",
                    capture.method,
                    capture.uri.path()
                )
                .into());
            }
        }
        _ => {}
    }
    let Value::Map(fields) = input else {
        return Err("body parity input is not a record map".into());
    };
    let shape = service.shape(operation.input)?;
    let members = shared::present_members(shape, fields)?;
    match service.protocol {
        RuntimeProtocol::AwsJson10 | RuntimeProtocol::AwsJson11 => {
            if service.legacy && operation.http_bound {
                rest::verify_query_bindings(service, shape, &members, capture)?;
            }
            json::verify_json_root(service, &members, capture)
        }
        RuntimeProtocol::RestJson1 => {
            rest::verify_rest_json(service, shape, operation, &members, fields, capture)
        }
        RuntimeProtocol::RestXml => {
            xml::verify_rest_xml(service, shape, operation, &members, fields, capture)
        }
        RuntimeProtocol::AwsQuery | RuntimeProtocol::Ec2Query => {
            form::verify_form(service, operation, &members, capture)
        }
        RuntimeProtocol::RpcV2Cbor => {
            if service.legacy {
                rest::verify_query_bindings(service, shape, &members, capture)?;
            }
            cbor::verify_cbor(service, operation, shape, &members, capture)
        }
    }
}
