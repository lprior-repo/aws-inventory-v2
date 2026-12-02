use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ivs_realtime/op_list_compositions.rs"]
mod op_list_compositions;
#[path = "ivs_realtime/op_list_encoder_configurations.rs"]
mod op_list_encoder_configurations;
#[path = "ivs_realtime/op_list_ingest_configurations.rs"]
mod op_list_ingest_configurations;
#[path = "ivs_realtime/op_list_public_keys.rs"]
mod op_list_public_keys;
#[path = "ivs_realtime/op_list_stages.rs"]
mod op_list_stages;
#[path = "ivs_realtime/op_list_storage_configurations.rs"]
mod op_list_storage_configurations;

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
    matches!(operation, "ListCompositions" | "list_compositions" | "ListEncoderConfigurations" | "list_encoder_configurations" | "ListIngestConfigurations" | "list_ingest_configurations" | "ListPublicKeys" | "list_public_keys" | "ListStages" | "list_stages" | "ListStorageConfigurations" | "list_storage_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCompositions" | "list_compositions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_compositions::invoke(context, input)); future.await }
        "ListEncoderConfigurations" | "list_encoder_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_encoder_configurations::invoke(context, input)); future.await }
        "ListIngestConfigurations" | "list_ingest_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ingest_configurations::invoke(context, input)); future.await }
        "ListPublicKeys" | "list_public_keys" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_public_keys::invoke(context, input)); future.await }
        "ListStages" | "list_stages" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stages::invoke(context, input)); future.await }
        "ListStorageConfigurations" | "list_storage_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_storage_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ivs-realtime"))),
    }
}
