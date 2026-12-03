use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_list_campaigns;
mod op_list_decoder_manifests;
mod op_list_fleets;
mod op_list_model_manifests;
mod op_list_signal_catalogs;
mod op_list_state_templates;
mod op_list_vehicles;

fn client(context: &Context) -> Result<aws_sdk_iotfleetwise::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iotfleetwise::Client>("aws_sdk_iotfleetwise", context.max_body_bytes(), || {
        let config = aws_sdk_iotfleetwise::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iotfleetwise::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListCampaigns" | "list_campaigns" | "ListDecoderManifests" | "list_decoder_manifests" | "ListFleets" | "list_fleets" | "ListModelManifests" | "list_model_manifests" | "ListSignalCatalogs" | "list_signal_catalogs" | "ListStateTemplates" | "list_state_templates" | "ListVehicles" | "list_vehicles")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCampaigns" | "list_campaigns" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_campaigns::invoke(context, input)); future.await }
        "ListDecoderManifests" | "list_decoder_manifests" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_decoder_manifests::invoke(context, input)); future.await }
        "ListFleets" | "list_fleets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_fleets::invoke(context, input)); future.await }
        "ListModelManifests" | "list_model_manifests" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_manifests::invoke(context, input)); future.await }
        "ListSignalCatalogs" | "list_signal_catalogs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_signal_catalogs::invoke(context, input)); future.await }
        "ListStateTemplates" | "list_state_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_state_templates::invoke(context, input)); future.await }
        "ListVehicles" | "list_vehicles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vehicles::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotfleetwise"))),
    }
}
