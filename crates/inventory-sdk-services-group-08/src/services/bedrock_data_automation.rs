use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "bedrock_data_automation/op_list_blueprints.rs"]
mod op_list_blueprints;
#[path = "bedrock_data_automation/op_list_data_automation_libraries.rs"]
mod op_list_data_automation_libraries;
#[path = "bedrock_data_automation/op_list_data_automation_projects.rs"]
mod op_list_data_automation_projects;

fn client(context: &Context) -> Result<aws_sdk_bedrockdataautomation::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bedrockdataautomation::Client>("aws_sdk_bedrockdataautomation", context.max_body_bytes(), || {
        let config = aws_sdk_bedrockdataautomation::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bedrockdataautomation::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListBlueprints" | "list_blueprints" | "ListDataAutomationLibraries" | "list_data_automation_libraries" | "ListDataAutomationProjects" | "list_data_automation_projects")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBlueprints" | "list_blueprints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_blueprints::invoke(context, input)); future.await }
        "ListDataAutomationLibraries" | "list_data_automation_libraries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_automation_libraries::invoke(context, input)); future.await }
        "ListDataAutomationProjects" | "list_data_automation_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_automation_projects::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-data-automation"))),
    }
}
