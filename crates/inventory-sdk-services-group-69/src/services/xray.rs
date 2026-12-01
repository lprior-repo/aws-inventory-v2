use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "xray/op_get_group.rs"]
mod op_get_group;
#[path = "xray/op_get_groups.rs"]
mod op_get_groups;
#[path = "xray/op_get_indexing_rules.rs"]
mod op_get_indexing_rules;
#[path = "xray/op_get_sampling_rules.rs"]
mod op_get_sampling_rules;
#[path = "xray/op_list_resource_policies.rs"]
mod op_list_resource_policies;
#[path = "xray/op_list_tags_for_resource.rs"]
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
    match operation {
        "GetGroup" | "get_group" => true,
        "GetGroups" | "get_groups" => true,
        "GetIndexingRules" | "get_indexing_rules" => true,
        "GetSamplingRules" | "get_sampling_rules" => true,
        "ListResourcePolicies" | "list_resource_policies" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetGroup" | "get_group" => op_get_group::invoke(context, input).await,
        "GetGroups" | "get_groups" => op_get_groups::invoke(context, input).await,
        "GetIndexingRules" | "get_indexing_rules" => op_get_indexing_rules::invoke(context, input).await,
        "GetSamplingRules" | "get_sampling_rules" => op_get_sampling_rules::invoke(context, input).await,
        "ListResourcePolicies" | "list_resource_policies" => op_list_resource_policies::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "xray"))),
    }
}
