use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "timestream_influxdb/op_create_db_instance.rs"]
mod op_create_db_instance;
#[path = "timestream_influxdb/op_create_db_parameter_group.rs"]
mod op_create_db_parameter_group;

fn client(context: &Context) -> Result<aws_sdk_timestreaminfluxdb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_timestreaminfluxdb::Client>("aws_sdk_timestreaminfluxdb", context.max_body_bytes(), || {
        let config = aws_sdk_timestreaminfluxdb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_timestreaminfluxdb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateDbInstance" | "create_db_instance" => true,
        "CreateDbParameterGroup" | "create_db_parameter_group" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDbInstance" | "create_db_instance" => op_create_db_instance::invoke(context, input).await,
        "CreateDbParameterGroup" | "create_db_parameter_group" => op_create_db_parameter_group::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "timestream-influxdb"))),
    }
}
