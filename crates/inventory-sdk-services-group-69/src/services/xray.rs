use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_group;
mod op_get_groups;
mod op_get_indexing_rules;
mod op_get_sampling_rules;
mod op_list_resource_policies;
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_xray::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_xray::Client>("aws_sdk_xray", context.max_body_bytes(), || {
        let config = aws_sdk_xray::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_xray::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetGroup" | "get_group" | "GetGroups" | "get_groups" | "GetIndexingRules" | "get_indexing_rules" | "GetSamplingRules" | "get_sampling_rules" | "ListResourcePolicies" | "list_resource_policies" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetGroup" | "get_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_group::invoke(context, input)); future.await }
        "GetGroups" | "get_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_groups::invoke(context, input)); future.await }
        "GetIndexingRules" | "get_indexing_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_indexing_rules::invoke(context, input)); future.await }
        "GetSamplingRules" | "get_sampling_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_sampling_rules::invoke(context, input)); future.await }
        "ListResourcePolicies" | "list_resource_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_policies::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "xray"))),
    }
}
