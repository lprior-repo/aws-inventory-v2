use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "compute_optimizer_automation/op_create_automation_rule.rs"]
mod op_create_automation_rule;
#[path = "compute_optimizer_automation/op_update_enrollment_configuration.rs"]
mod op_update_enrollment_configuration;

fn client(context: &Context) -> Result<aws_sdk_computeoptimizerautomation::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_computeoptimizerautomation::Client>("aws_sdk_computeoptimizerautomation", context.max_body_bytes(), || {
        let config = aws_sdk_computeoptimizerautomation::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_computeoptimizerautomation::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAutomationRule" | "create_automation_rule" | "UpdateEnrollmentConfiguration" | "update_enrollment_configuration")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAutomationRule" | "create_automation_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_automation_rule::invoke(context, input)); future.await }
        "UpdateEnrollmentConfiguration" | "update_enrollment_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_update_enrollment_configuration::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "compute-optimizer-automation"))),
    }
}
