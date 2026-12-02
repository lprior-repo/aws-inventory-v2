use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "pinpoint_email/op_get_configuration_set.rs"]
mod op_get_configuration_set;
#[path = "pinpoint_email/op_list_configuration_sets.rs"]
mod op_list_configuration_sets;
#[path = "pinpoint_email/op_list_dedicated_ip_pools.rs"]
mod op_list_dedicated_ip_pools;
#[path = "pinpoint_email/op_list_email_identities.rs"]
mod op_list_email_identities;

fn client(context: &Context) -> Result<aws_sdk_pinpointemail::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pinpointemail::Client>("aws_sdk_pinpointemail", context.max_body_bytes(), || {
        let config = aws_sdk_pinpointemail::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pinpointemail::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetConfigurationSet" | "get_configuration_set" | "ListConfigurationSets" | "list_configuration_sets" | "ListDedicatedIpPools" | "list_dedicated_ip_pools" | "ListEmailIdentities" | "list_email_identities")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetConfigurationSet" | "get_configuration_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_configuration_set::invoke(context, input)); future.await }
        "ListConfigurationSets" | "list_configuration_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configuration_sets::invoke(context, input)); future.await }
        "ListDedicatedIpPools" | "list_dedicated_ip_pools" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dedicated_ip_pools::invoke(context, input)); future.await }
        "ListEmailIdentities" | "list_email_identities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_email_identities::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pinpoint-email"))),
    }
}
