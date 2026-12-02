use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "medical_imaging/op_get_datastore.rs"]
mod op_get_datastore;
#[path = "medical_imaging/op_list_datastores.rs"]
mod op_list_datastores;
#[path = "medical_imaging/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_medicalimaging::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_medicalimaging::Client>("aws_sdk_medicalimaging", context.max_body_bytes(), || {
        let config = aws_sdk_medicalimaging::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_medicalimaging::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetDatastore" | "get_datastore" | "ListDatastores" | "list_datastores" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDatastore" | "get_datastore" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_datastore::invoke(context, input)); future.await }
        "ListDatastores" | "list_datastores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_datastores::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "medical-imaging"))),
    }
}
