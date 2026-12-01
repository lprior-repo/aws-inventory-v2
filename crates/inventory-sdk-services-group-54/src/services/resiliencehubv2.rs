use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "resiliencehubv2/op_list_dependencies.rs"]
mod op_list_dependencies;
#[path = "resiliencehubv2/op_list_input_sources.rs"]
mod op_list_input_sources;
#[path = "resiliencehubv2/op_list_policies.rs"]
mod op_list_policies;
#[path = "resiliencehubv2/op_list_services.rs"]
mod op_list_services;
#[path = "resiliencehubv2/op_list_systems.rs"]
mod op_list_systems;
#[path = "resiliencehubv2/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "resiliencehubv2/op_list_tests.rs"]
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
    match operation {
        "ListDependencies" | "list_dependencies" => true,
        "ListInputSources" | "list_input_sources" => true,
        "ListPolicies" | "list_policies" => true,
        "ListServices" | "list_services" => true,
        "ListSystems" | "list_systems" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTests" | "list_tests" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDependencies" | "list_dependencies" => op_list_dependencies::invoke(context, input).await,
        "ListInputSources" | "list_input_sources" => op_list_input_sources::invoke(context, input).await,
        "ListPolicies" | "list_policies" => op_list_policies::invoke(context, input).await,
        "ListServices" | "list_services" => op_list_services::invoke(context, input).await,
        "ListSystems" | "list_systems" => op_list_systems::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTests" | "list_tests" => op_list_tests::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resiliencehubv2"))),
    }
}
