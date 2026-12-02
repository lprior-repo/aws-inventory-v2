use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetServiceLevelObjective" | "get_service_level_objective" | "ListGroupingAttributeDefinitions" | "list_grouping_attribute_definitions" | "ListServiceLevelObjectives" | "list_service_level_objectives")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetServiceLevelObjective" | "get_service_level_objective" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_service_level_objective::invoke(context, input)); future.await }
        "ListGroupingAttributeDefinitions" | "list_grouping_attribute_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_grouping_attribute_definitions::invoke(context, input)); future.await }
        "ListServiceLevelObjectives" | "list_service_level_objectives" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_service_level_objectives::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "application-signals"))),
    }
}
