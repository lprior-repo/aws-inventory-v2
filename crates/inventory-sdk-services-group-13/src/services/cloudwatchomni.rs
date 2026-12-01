use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "cloudwatchomni/op_get_intelligence_configuration.rs"]
mod op_get_intelligence_configuration;
#[path = "cloudwatchomni/op_list_access_grants.rs"]
mod op_list_access_grants;
#[path = "cloudwatchomni/op_list_domains.rs"]
mod op_list_domains;
#[path = "cloudwatchomni/op_list_integrations.rs"]
mod op_list_integrations;
#[path = "cloudwatchomni/op_list_lookups.rs"]
mod op_list_lookups;
#[path = "cloudwatchomni/op_list_spaces.rs"]
mod op_list_spaces;
#[path = "cloudwatchomni/op_list_views.rs"]
mod op_list_views;

fn client(context: &Context) -> Result<aws_sdk_cloudwatchomni::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudwatchomni::Client>("aws_sdk_cloudwatchomni", context.max_body_bytes(), || {
        let config = aws_sdk_cloudwatchomni::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudwatchomni::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetIntelligenceConfiguration" | "get_intelligence_configuration" => true,
        "ListAccessGrants" | "list_access_grants" => true,
        "ListDomains" | "list_domains" => true,
        "ListIntegrations" | "list_integrations" => true,
        "ListLookups" | "list_lookups" => true,
        "ListSpaces" | "list_spaces" => true,
        "ListViews" | "list_views" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetIntelligenceConfiguration" | "get_intelligence_configuration" => op_get_intelligence_configuration::invoke(context, input).await,
        "ListAccessGrants" | "list_access_grants" => op_list_access_grants::invoke(context, input).await,
        "ListDomains" | "list_domains" => op_list_domains::invoke(context, input).await,
        "ListIntegrations" | "list_integrations" => op_list_integrations::invoke(context, input).await,
        "ListLookups" | "list_lookups" => op_list_lookups::invoke(context, input).await,
        "ListSpaces" | "list_spaces" => op_list_spaces::invoke(context, input).await,
        "ListViews" | "list_views" => op_list_views::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatchomni"))),
    }
}
