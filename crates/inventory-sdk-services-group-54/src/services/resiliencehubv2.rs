use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_list_dependencies;
mod op_list_input_sources;
mod op_list_policies;
mod op_list_services;
mod op_list_systems;
mod op_list_tags_for_resource;
mod op_list_tests;

fn client(context: &Context) -> Result<aws_sdk_resiliencehubv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_resiliencehubv2::Client>("aws_sdk_resiliencehubv2", context.max_body_bytes(), || {
        let config = aws_sdk_resiliencehubv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_resiliencehubv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListDependencies" | "list_dependencies" | "ListInputSources" | "list_input_sources" | "ListPolicies" | "list_policies" | "ListServices" | "list_services" | "ListSystems" | "list_systems" | "ListTagsForResource" | "list_tags_for_resource" | "ListTests" | "list_tests")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDependencies" | "list_dependencies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dependencies::invoke(context, input)); future.await }
        "ListInputSources" | "list_input_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_input_sources::invoke(context, input)); future.await }
        "ListPolicies" | "list_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policies::invoke(context, input)); future.await }
        "ListServices" | "list_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_services::invoke(context, input)); future.await }
        "ListSystems" | "list_systems" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_systems::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTests" | "list_tests" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tests::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resiliencehubv2"))),
    }
}
