use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "acm_pca/op_describe_certificate_authority.rs"]
mod op_describe_certificate_authority;
#[path = "acm_pca/op_list_certificate_authorities.rs"]
mod op_list_certificate_authorities;
#[path = "acm_pca/op_list_permissions.rs"]
mod op_list_permissions;

fn client(context: &Context) -> Result<aws_sdk_acmpca::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_acmpca::Client>("aws_sdk_acmpca", context.max_body_bytes(), || {
        let config = aws_sdk_acmpca::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_acmpca::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeCertificateAuthority" | "describe_certificate_authority" | "ListCertificateAuthorities" | "list_certificate_authorities" | "ListPermissions" | "list_permissions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeCertificateAuthority" | "describe_certificate_authority" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_certificate_authority::invoke(context, input)); future.await }
        "ListCertificateAuthorities" | "list_certificate_authorities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_certificate_authorities::invoke(context, input)); future.await }
        "ListPermissions" | "list_permissions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_permissions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "acm-pca"))),
    }
}
