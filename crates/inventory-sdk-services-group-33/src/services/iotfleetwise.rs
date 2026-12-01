use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iotfleetwise/op_list_campaigns.rs"]
mod op_list_campaigns;
#[path = "iotfleetwise/op_list_decoder_manifests.rs"]
mod op_list_decoder_manifests;
#[path = "iotfleetwise/op_list_fleets.rs"]
mod op_list_fleets;
#[path = "iotfleetwise/op_list_model_manifests.rs"]
mod op_list_model_manifests;
#[path = "iotfleetwise/op_list_signal_catalogs.rs"]
mod op_list_signal_catalogs;
#[path = "iotfleetwise/op_list_state_templates.rs"]
mod op_list_state_templates;
#[path = "iotfleetwise/op_list_vehicles.rs"]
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
    match operation {
        "ListCampaigns" | "list_campaigns" => true,
        "ListDecoderManifests" | "list_decoder_manifests" => true,
        "ListFleets" | "list_fleets" => true,
        "ListModelManifests" | "list_model_manifests" => true,
        "ListSignalCatalogs" | "list_signal_catalogs" => true,
        "ListStateTemplates" | "list_state_templates" => true,
        "ListVehicles" | "list_vehicles" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCampaigns" | "list_campaigns" => op_list_campaigns::invoke(context, input).await,
        "ListDecoderManifests" | "list_decoder_manifests" => op_list_decoder_manifests::invoke(context, input).await,
        "ListFleets" | "list_fleets" => op_list_fleets::invoke(context, input).await,
        "ListModelManifests" | "list_model_manifests" => op_list_model_manifests::invoke(context, input).await,
        "ListSignalCatalogs" | "list_signal_catalogs" => op_list_signal_catalogs::invoke(context, input).await,
        "ListStateTemplates" | "list_state_templates" => op_list_state_templates::invoke(context, input).await,
        "ListVehicles" | "list_vehicles" => op_list_vehicles::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iotfleetwise"))),
    }
}
