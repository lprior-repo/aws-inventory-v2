use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "application_signals/op_get_service_level_objective.rs"]
mod op_get_service_level_objective;
#[path = "application_signals/op_list_grouping_attribute_definitions.rs"]
mod op_list_grouping_attribute_definitions;
#[path = "application_signals/op_list_service_level_objectives.rs"]
mod op_list_service_level_objectives;

fn client(context: &Context) -> Result<aws_sdk_applicationsignals::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_applicationsignals::Client>("aws_sdk_applicationsignals", context.max_body_bytes(), || {
        let config = aws_sdk_applicationsignals::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_applicationsignals::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetServiceLevelObjective" | "get_service_level_objective" => true,
        "ListGroupingAttributeDefinitions" | "list_grouping_attribute_definitions" => true,
        "ListServiceLevelObjectives" | "list_service_level_objectives" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetServiceLevelObjective" | "get_service_level_objective" => op_get_service_level_objective::invoke(context, input).await,
        "ListGroupingAttributeDefinitions" | "list_grouping_attribute_definitions" => op_list_grouping_attribute_definitions::invoke(context, input).await,
        "ListServiceLevelObjectives" | "list_service_level_objectives" => op_list_service_level_objectives::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "application-signals"))),
    }
}
