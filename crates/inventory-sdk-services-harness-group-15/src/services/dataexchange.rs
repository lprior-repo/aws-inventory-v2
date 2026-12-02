use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "dataexchange/op_create_data_grant.rs"]
mod op_create_data_grant;
#[path = "dataexchange/op_create_data_set.rs"]
mod op_create_data_set;
#[path = "dataexchange/op_create_revision.rs"]
mod op_create_revision;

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
    matches!(operation, "CreateDataGrant" | "create_data_grant" | "CreateDataSet" | "create_data_set" | "CreateRevision" | "create_revision")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDataGrant" | "create_data_grant" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_data_grant::invoke(context, input)); future.await }
        "CreateDataSet" | "create_data_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_data_set::invoke(context, input)); future.await }
        "CreateRevision" | "create_revision" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_revision::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dataexchange"))),
    }
}
