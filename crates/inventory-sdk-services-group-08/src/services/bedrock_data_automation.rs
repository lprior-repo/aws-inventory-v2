use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListBlueprints" | "list_blueprints" => true,
        "ListDataAutomationLibraries" | "list_data_automation_libraries" => true,
        "ListDataAutomationProjects" | "list_data_automation_projects" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBlueprints" | "list_blueprints" => op_list_blueprints::invoke(context, input).await,
        "ListDataAutomationLibraries" | "list_data_automation_libraries" => op_list_data_automation_libraries::invoke(context, input).await,
        "ListDataAutomationProjects" | "list_data_automation_projects" => op_list_data_automation_projects::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock-data-automation"))),
    }
}
