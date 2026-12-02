use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "acm/op_describe_certificate.rs"]
mod op_describe_certificate;
#[path = "acm/op_list_acme_domain_validations.rs"]
mod op_list_acme_domain_validations;
#[path = "acm/op_list_acme_endpoints.rs"]
mod op_list_acme_endpoints;
#[path = "acm/op_list_acme_external_account_bindings.rs"]
mod op_list_acme_external_account_bindings;
#[path = "acm/op_list_certificates.rs"]
mod op_list_certificates;
#[path = "acm/op_list_tags_for_certificate.rs"]
mod op_list_tags_for_certificate;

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
    matches!(operation, "DescribeCertificate" | "describe_certificate" | "ListAcmeDomainValidations" | "list_acme_domain_validations" | "ListAcmeEndpoints" | "list_acme_endpoints" | "ListAcmeExternalAccountBindings" | "list_acme_external_account_bindings" | "ListCertificates" | "list_certificates" | "ListTagsForCertificate" | "list_tags_for_certificate")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeCertificate" | "describe_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_certificate::invoke(context, input)); future.await }
        "ListAcmeDomainValidations" | "list_acme_domain_validations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_acme_domain_validations::invoke(context, input)); future.await }
        "ListAcmeEndpoints" | "list_acme_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_acme_endpoints::invoke(context, input)); future.await }
        "ListAcmeExternalAccountBindings" | "list_acme_external_account_bindings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_acme_external_account_bindings::invoke(context, input)); future.await }
        "ListCertificates" | "list_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_certificates::invoke(context, input)); future.await }
        "ListTagsForCertificate" | "list_tags_for_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_certificate::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "acm"))),
    }
}
