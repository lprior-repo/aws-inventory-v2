use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "compute_optimizer_automation/op_list_automation_events.rs"]
mod op_list_automation_events;
#[path = "compute_optimizer_automation/op_list_automation_rules.rs"]
mod op_list_automation_rules;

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
    matches!(operation, "ListAutomationEvents" | "list_automation_events" | "ListAutomationRules" | "list_automation_rules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAutomationEvents" | "list_automation_events" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_automation_events::invoke(context, input)); future.await }
        "ListAutomationRules" | "list_automation_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_automation_rules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "compute-optimizer-automation"))),
    }
}
