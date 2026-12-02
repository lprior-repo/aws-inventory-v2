use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "rolesanywhere/op_create_profile.rs"]
mod op_create_profile;
#[path = "rolesanywhere/op_create_trust_anchor.rs"]
mod op_create_trust_anchor;
#[path = "rolesanywhere/op_import_crl.rs"]
mod op_import_crl;

fn client(context: &Context) -> Result<aws_sdk_rolesanywhere::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_rolesanywhere::Client>("aws_sdk_rolesanywhere", context.max_body_bytes(), || {
        let config = aws_sdk_rolesanywhere::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_rolesanywhere::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateProfile" | "create_profile" | "CreateTrustAnchor" | "create_trust_anchor" | "ImportCrl" | "import_crl")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateProfile" | "create_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_profile::invoke(context, input)); future.await }
        "CreateTrustAnchor" | "create_trust_anchor" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_trust_anchor::invoke(context, input)); future.await }
        "ImportCrl" | "import_crl" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_import_crl::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rolesanywhere"))),
    }
}
