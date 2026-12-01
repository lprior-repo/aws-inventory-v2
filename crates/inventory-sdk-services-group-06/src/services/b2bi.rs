use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetPartnership" | "get_partnership" => true,
        "GetProfile" | "get_profile" => true,
        "ListCapabilities" | "list_capabilities" => true,
        "ListPartnerships" | "list_partnerships" => true,
        "ListProfiles" | "list_profiles" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetPartnership" | "get_partnership" => op_get_partnership::invoke(context, input).await,
        "GetProfile" | "get_profile" => op_get_profile::invoke(context, input).await,
        "ListCapabilities" | "list_capabilities" => op_list_capabilities::invoke(context, input).await,
        "ListPartnerships" | "list_partnerships" => op_list_partnerships::invoke(context, input).await,
        "ListProfiles" | "list_profiles" => op_list_profiles::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "b2bi"))),
    }
}
