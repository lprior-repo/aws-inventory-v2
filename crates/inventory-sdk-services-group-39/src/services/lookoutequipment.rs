use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "lookoutequipment/op_list_datasets.rs"]
mod op_list_datasets;
#[path = "lookoutequipment/op_list_inference_schedulers.rs"]
mod op_list_inference_schedulers;
#[path = "lookoutequipment/op_list_label_groups.rs"]
mod op_list_label_groups;
#[path = "lookoutequipment/op_list_models.rs"]
mod op_list_models;
#[path = "lookoutequipment/op_list_retraining_schedulers.rs"]
mod op_list_retraining_schedulers;

fn client(context: &Context) -> Result<aws_sdk_lookoutequipment::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lookoutequipment::Client>("aws_sdk_lookoutequipment", context.max_body_bytes(), || {
        let config = aws_sdk_lookoutequipment::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lookoutequipment::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListDatasets" | "list_datasets" => true,
        "ListInferenceSchedulers" | "list_inference_schedulers" => true,
        "ListLabelGroups" | "list_label_groups" => true,
        "ListModels" | "list_models" => true,
        "ListRetrainingSchedulers" | "list_retraining_schedulers" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDatasets" | "list_datasets" => op_list_datasets::invoke(context, input).await,
        "ListInferenceSchedulers" | "list_inference_schedulers" => op_list_inference_schedulers::invoke(context, input).await,
        "ListLabelGroups" | "list_label_groups" => op_list_label_groups::invoke(context, input).await,
        "ListModels" | "list_models" => op_list_models::invoke(context, input).await,
        "ListRetrainingSchedulers" | "list_retraining_schedulers" => op_list_retraining_schedulers::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lookoutequipment"))),
    }
}
