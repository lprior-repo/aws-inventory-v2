use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateEncoderConfiguration" | "create_encoder_configuration" | "CreateIngestConfiguration" | "create_ingest_configuration" | "CreateStage" | "create_stage" | "CreateStorageConfiguration" | "create_storage_configuration" | "ImportPublicKey" | "import_public_key")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateEncoderConfiguration" | "create_encoder_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_encoder_configuration::invoke(context, input)); future.await }
        "CreateIngestConfiguration" | "create_ingest_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_ingest_configuration::invoke(context, input)); future.await }
        "CreateStage" | "create_stage" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_stage::invoke(context, input)); future.await }
        "CreateStorageConfiguration" | "create_storage_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_storage_configuration::invoke(context, input)); future.await }
        "ImportPublicKey" | "import_public_key" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_import_public_key::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivs-realtime"))),
    }
}
