use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListDataGrants" | "list_data_grants" => true,
        "ListDataSetRevisions" | "list_data_set_revisions" => true,
        "ListDataSets" | "list_data_sets" => true,
        "ListEventActions" | "list_event_actions" => true,
        "ListReceivedDataGrants" | "list_received_data_grants" => true,
        "ListRevisionAssets" | "list_revision_assets" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDataGrants" | "list_data_grants" => op_list_data_grants::invoke(context, input).await,
        "ListDataSetRevisions" | "list_data_set_revisions" => op_list_data_set_revisions::invoke(context, input).await,
        "ListDataSets" | "list_data_sets" => op_list_data_sets::invoke(context, input).await,
        "ListEventActions" | "list_event_actions" => op_list_event_actions::invoke(context, input).await,
        "ListReceivedDataGrants" | "list_received_data_grants" => op_list_received_data_grants::invoke(context, input).await,
        "ListRevisionAssets" | "list_revision_assets" => op_list_revision_assets::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dataexchange"))),
    }
}
