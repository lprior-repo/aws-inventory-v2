use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateDataGrant" | "create_data_grant" => true,
        "CreateDataSet" | "create_data_set" => true,
        "CreateRevision" | "create_revision" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDataGrant" | "create_data_grant" => op_create_data_grant::invoke(context, input).await,
        "CreateDataSet" | "create_data_set" => op_create_data_set::invoke(context, input).await,
        "CreateRevision" | "create_revision" => op_create_revision::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dataexchange"))),
    }
}
