use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ssm_incidents/op_create_response_plan.rs"]
mod op_create_response_plan;
#[path = "ssm_incidents/op_start_incident.rs"]
mod op_start_incident;

fn client(context: &Context) -> Result<aws_sdk_ssmincidents::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssmincidents::Client>("aws_sdk_ssmincidents", context.max_body_bytes(), || {
        let config = aws_sdk_ssmincidents::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssmincidents::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateResponsePlan" | "create_response_plan" => true,
        "StartIncident" | "start_incident" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateResponsePlan" | "create_response_plan" => op_create_response_plan::invoke(context, input).await,
        "StartIncident" | "start_incident" => op_start_incident::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm-incidents"))),
    }
}
