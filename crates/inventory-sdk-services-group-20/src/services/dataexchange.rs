use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "dataexchange/op_list_data_grants.rs"]
mod op_list_data_grants;
#[path = "dataexchange/op_list_data_set_revisions.rs"]
mod op_list_data_set_revisions;
#[path = "dataexchange/op_list_data_sets.rs"]
mod op_list_data_sets;
#[path = "dataexchange/op_list_event_actions.rs"]
mod op_list_event_actions;
#[path = "dataexchange/op_list_received_data_grants.rs"]
mod op_list_received_data_grants;
#[path = "dataexchange/op_list_revision_assets.rs"]
mod op_list_revision_assets;

fn client(context: &Context) -> Result<aws_sdk_dataexchange::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_dataexchange::Client>("aws_sdk_dataexchange", context.max_body_bytes(), || {
        let config = aws_sdk_dataexchange::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_dataexchange::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListDataGrants" | "list_data_grants" | "ListDataSetRevisions" | "list_data_set_revisions" | "ListDataSets" | "list_data_sets" | "ListEventActions" | "list_event_actions" | "ListReceivedDataGrants" | "list_received_data_grants" | "ListRevisionAssets" | "list_revision_assets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDataGrants" | "list_data_grants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_grants::invoke(context, input)); future.await }
        "ListDataSetRevisions" | "list_data_set_revisions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_set_revisions::invoke(context, input)); future.await }
        "ListDataSets" | "list_data_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_sets::invoke(context, input)); future.await }
        "ListEventActions" | "list_event_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_actions::invoke(context, input)); future.await }
        "ListReceivedDataGrants" | "list_received_data_grants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_received_data_grants::invoke(context, input)); future.await }
        "ListRevisionAssets" | "list_revision_assets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_revision_assets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dataexchange"))),
    }
}
