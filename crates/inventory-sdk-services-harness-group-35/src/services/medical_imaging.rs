use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "medical_imaging/op_create_datastore.rs"]
mod op_create_datastore;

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
    matches!(operation, "CreateDatastore" | "create_datastore")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDatastore" | "create_datastore" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_datastore::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "medical-imaging"))),
    }
}
