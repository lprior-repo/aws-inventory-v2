use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudformation/op_describe_stacks.rs"]
mod op_describe_stacks;
#[path = "cloudformation/op_list_generated_templates.rs"]
mod op_list_generated_templates;
#[path = "cloudformation/op_list_resource_scans.rs"]
mod op_list_resource_scans;
#[path = "cloudformation/op_list_stack_resources.rs"]
mod op_list_stack_resources;
#[path = "cloudformation/op_list_stack_sets.rs"]
mod op_list_stack_sets;
#[path = "cloudformation/op_list_stacks.rs"]
mod op_list_stacks;
#[path = "cloudformation/op_list_type_versions.rs"]
mod op_list_type_versions;
#[path = "cloudformation/op_list_types.rs"]
mod op_list_types;

fn client(context: &Context) -> Result<aws_sdk_cloudformation::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudformation::Client>("aws_sdk_cloudformation", context.max_body_bytes(), || {
        let config = aws_sdk_cloudformation::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudformation::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeStacks" | "describe_stacks" | "ListGeneratedTemplates" | "list_generated_templates" | "ListResourceScans" | "list_resource_scans" | "ListStackResources" | "list_stack_resources" | "ListStackSets" | "list_stack_sets" | "ListStacks" | "list_stacks" | "ListTypeVersions" | "list_type_versions" | "ListTypes" | "list_types")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeStacks" | "describe_stacks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_stacks::invoke(context, input)); future.await }
        "ListGeneratedTemplates" | "list_generated_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_generated_templates::invoke(context, input)); future.await }
        "ListResourceScans" | "list_resource_scans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_scans::invoke(context, input)); future.await }
        "ListStackResources" | "list_stack_resources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stack_resources::invoke(context, input)); future.await }
        "ListStackSets" | "list_stack_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stack_sets::invoke(context, input)); future.await }
        "ListStacks" | "list_stacks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stacks::invoke(context, input)); future.await }
        "ListTypeVersions" | "list_type_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_type_versions::invoke(context, input)); future.await }
        "ListTypes" | "list_types" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_types::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudformation"))),
    }
}
