use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "resiliencehub/op_list_app_assessments.rs"]
mod op_list_app_assessments;
#[path = "resiliencehub/op_list_apps.rs"]
mod op_list_apps;
#[path = "resiliencehub/op_list_recommendation_templates.rs"]
mod op_list_recommendation_templates;
#[path = "resiliencehub/op_list_resiliency_policies.rs"]
mod op_list_resiliency_policies;
#[path = "resiliencehub/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_resiliencehub::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_resiliencehub::Client>("aws_sdk_resiliencehub", context.max_body_bytes(), || {
        let config = aws_sdk_resiliencehub::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_resiliencehub::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListAppAssessments" | "list_app_assessments" => true,
        "ListApps" | "list_apps" => true,
        "ListRecommendationTemplates" | "list_recommendation_templates" => true,
        "ListResiliencyPolicies" | "list_resiliency_policies" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAppAssessments" | "list_app_assessments" => op_list_app_assessments::invoke(context, input).await,
        "ListApps" | "list_apps" => op_list_apps::invoke(context, input).await,
        "ListRecommendationTemplates" | "list_recommendation_templates" => op_list_recommendation_templates::invoke(context, input).await,
        "ListResiliencyPolicies" | "list_resiliency_policies" => op_list_resiliency_policies::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resiliencehub"))),
    }
}
