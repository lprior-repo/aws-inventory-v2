use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateAcmeDomainValidation" | "create_acme_domain_validation" | "CreateAcmeEndpoint" | "create_acme_endpoint" | "CreateAcmeExternalAccountBinding" | "create_acme_external_account_binding" | "RequestCertificate" | "request_certificate")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAcmeDomainValidation" | "create_acme_domain_validation" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_acme_domain_validation::invoke(context, input)); future.await }
        "CreateAcmeEndpoint" | "create_acme_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_acme_endpoint::invoke(context, input)); future.await }
        "CreateAcmeExternalAccountBinding" | "create_acme_external_account_binding" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_acme_external_account_binding::invoke(context, input)); future.await }
        "RequestCertificate" | "request_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_request_certificate::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "acm"))),
    }
}
