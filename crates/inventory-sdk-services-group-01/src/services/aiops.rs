use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "aiops/op_get_investigation_group.rs"]
mod op_get_investigation_group;
#[path = "aiops/op_list_investigation_groups.rs"]
mod op_list_investigation_groups;

fn client(context: &Context) -> Result<aws_sdk_aiops::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_aiops::Client>("aws_sdk_aiops", context.max_body_bytes(), || {
        let config = aws_sdk_aiops::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_aiops::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetInvestigationGroup" | "get_investigation_group" | "ListInvestigationGroups" | "list_investigation_groups")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetInvestigationGroup" | "get_investigation_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_investigation_group::invoke(context, input)); future.await }
        "ListInvestigationGroups" | "list_investigation_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_investigation_groups::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "aiops"))),
    }
}
