use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ivs_realtime/op_create_encoder_configuration.rs"]
mod op_create_encoder_configuration;
#[path = "ivs_realtime/op_create_ingest_configuration.rs"]
mod op_create_ingest_configuration;
#[path = "ivs_realtime/op_create_stage.rs"]
mod op_create_stage;
#[path = "ivs_realtime/op_create_storage_configuration.rs"]
mod op_create_storage_configuration;
#[path = "ivs_realtime/op_import_public_key.rs"]
mod op_import_public_key;

fn client(context: &Context) -> Result<aws_sdk_ivsrealtime::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ivsrealtime::Client>("aws_sdk_ivsrealtime", context.max_body_bytes(), || {
        let config = aws_sdk_ivsrealtime::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ivsrealtime::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateEncoderConfiguration" | "create_encoder_configuration" => true,
        "CreateIngestConfiguration" | "create_ingest_configuration" => true,
        "CreateStage" | "create_stage" => true,
        "CreateStorageConfiguration" | "create_storage_configuration" => true,
        "ImportPublicKey" | "import_public_key" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateEncoderConfiguration" | "create_encoder_configuration" => op_create_encoder_configuration::invoke(context, input).await,
        "CreateIngestConfiguration" | "create_ingest_configuration" => op_create_ingest_configuration::invoke(context, input).await,
        "CreateStage" | "create_stage" => op_create_stage::invoke(context, input).await,
        "CreateStorageConfiguration" | "create_storage_configuration" => op_create_storage_configuration::invoke(context, input).await,
        "ImportPublicKey" | "import_public_key" => op_import_public_key::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivs-realtime"))),
    }
}
