use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "b2bi/op_get_partnership.rs"]
mod op_get_partnership;
#[path = "b2bi/op_get_profile.rs"]
mod op_get_profile;
#[path = "b2bi/op_list_capabilities.rs"]
mod op_list_capabilities;
#[path = "b2bi/op_list_partnerships.rs"]
mod op_list_partnerships;
#[path = "b2bi/op_list_profiles.rs"]
mod op_list_profiles;

fn client(context: &Context) -> Result<aws_sdk_b2bi::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_b2bi::Client>("aws_sdk_b2bi", context.max_body_bytes(), || {
        let config = aws_sdk_b2bi::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_b2bi::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetPartnership" | "get_partnership" | "GetProfile" | "get_profile" | "ListCapabilities" | "list_capabilities" | "ListPartnerships" | "list_partnerships" | "ListProfiles" | "list_profiles")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetPartnership" | "get_partnership" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_partnership::invoke(context, input)); future.await }
        "GetProfile" | "get_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_profile::invoke(context, input)); future.await }
        "ListCapabilities" | "list_capabilities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_capabilities::invoke(context, input)); future.await }
        "ListPartnerships" | "list_partnerships" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_partnerships::invoke(context, input)); future.await }
        "ListProfiles" | "list_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_profiles::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "b2bi"))),
    }
}
