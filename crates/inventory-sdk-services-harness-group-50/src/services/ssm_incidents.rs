use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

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
    matches!(operation, "CreateResponsePlan" | "create_response_plan" | "StartIncident" | "start_incident")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateResponsePlan" | "create_response_plan" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_response_plan::invoke(context, input)); future.await }
        "StartIncident" | "start_incident" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_incident::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm-incidents"))),
    }
}
