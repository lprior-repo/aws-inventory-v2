use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "acm/op_create_acme_domain_validation.rs"]
mod op_create_acme_domain_validation;
#[path = "acm/op_create_acme_endpoint.rs"]
mod op_create_acme_endpoint;
#[path = "acm/op_create_acme_external_account_binding.rs"]
mod op_create_acme_external_account_binding;
#[path = "acm/op_request_certificate.rs"]
mod op_request_certificate;

fn client(context: &Context) -> Result<aws_sdk_acm::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_acm::Client>("aws_sdk_acm", context.max_body_bytes(), || {
        let config = aws_sdk_acm::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_acm::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAcmeDomainValidation" | "create_acme_domain_validation" => true,
        "CreateAcmeEndpoint" | "create_acme_endpoint" => true,
        "CreateAcmeExternalAccountBinding" | "create_acme_external_account_binding" => true,
        "RequestCertificate" | "request_certificate" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAcmeDomainValidation" | "create_acme_domain_validation" => op_create_acme_domain_validation::invoke(context, input).await,
        "CreateAcmeEndpoint" | "create_acme_endpoint" => op_create_acme_endpoint::invoke(context, input).await,
        "CreateAcmeExternalAccountBinding" | "create_acme_external_account_binding" => op_create_acme_external_account_binding::invoke(context, input).await,
        "RequestCertificate" | "request_certificate" => op_request_certificate::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "acm"))),
    }
}
