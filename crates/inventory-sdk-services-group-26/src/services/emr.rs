use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "emr/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "emr/op_list_instance_fleets.rs"]
mod op_list_instance_fleets;
#[path = "emr/op_list_instance_groups.rs"]
mod op_list_instance_groups;
#[path = "emr/op_list_notebook_executions.rs"]
mod op_list_notebook_executions;
#[path = "emr/op_list_security_configurations.rs"]
mod op_list_security_configurations;
#[path = "emr/op_list_steps.rs"]
mod op_list_steps;
#[path = "emr/op_list_studio_session_mappings.rs"]
mod op_list_studio_session_mappings;
#[path = "emr/op_list_studios.rs"]
mod op_list_studios;

fn client(context: &Context) -> Result<aws_sdk_emr::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_emr::Client>("aws_sdk_emr", context.max_body_bytes(), || {
        let config = aws_sdk_emr::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_emr::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListClusters" | "list_clusters" | "ListInstanceFleets" | "list_instance_fleets" | "ListInstanceGroups" | "list_instance_groups" | "ListNotebookExecutions" | "list_notebook_executions" | "ListSecurityConfigurations" | "list_security_configurations" | "ListSteps" | "list_steps" | "ListStudioSessionMappings" | "list_studio_session_mappings" | "ListStudios" | "list_studios")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListClusters" | "list_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_clusters::invoke(context, input)); future.await }
        "ListInstanceFleets" | "list_instance_fleets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instance_fleets::invoke(context, input)); future.await }
        "ListInstanceGroups" | "list_instance_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instance_groups::invoke(context, input)); future.await }
        "ListNotebookExecutions" | "list_notebook_executions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_notebook_executions::invoke(context, input)); future.await }
        "ListSecurityConfigurations" | "list_security_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_security_configurations::invoke(context, input)); future.await }
        "ListSteps" | "list_steps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_steps::invoke(context, input)); future.await }
        "ListStudioSessionMappings" | "list_studio_session_mappings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_studio_session_mappings::invoke(context, input)); future.await }
        "ListStudios" | "list_studios" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_studios::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr"))),
    }
}
