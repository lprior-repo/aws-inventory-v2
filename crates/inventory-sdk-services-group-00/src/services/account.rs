use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "account/op_get_account_information.rs"]
mod op_get_account_information;
#[path = "account/op_get_gov_cloud_account_information.rs"]
mod op_get_gov_cloud_account_information;
#[path = "account/op_list_regions.rs"]
mod op_list_regions;

fn client(context: &Context) -> Result<aws_sdk_account::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_account::Client>("aws_sdk_account", context.max_body_bytes(), || {
        let config = aws_sdk_account::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_account::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetAccountInformation" | "get_account_information" | "GetGovCloudAccountInformation" | "get_gov_cloud_account_information" | "ListRegions" | "list_regions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAccountInformation" | "get_account_information" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_account_information::invoke(context, input)); future.await }
        "GetGovCloudAccountInformation" | "get_gov_cloud_account_information" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_gov_cloud_account_information::invoke(context, input)); future.await }
        "ListRegions" | "list_regions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_regions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "account"))),
    }
}
