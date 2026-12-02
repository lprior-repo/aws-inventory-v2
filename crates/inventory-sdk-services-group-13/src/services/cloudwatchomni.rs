use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetIntelligenceConfiguration" | "get_intelligence_configuration" | "ListAccessGrants" | "list_access_grants" | "ListDomains" | "list_domains" | "ListIntegrations" | "list_integrations" | "ListLookups" | "list_lookups" | "ListSpaces" | "list_spaces" | "ListViews" | "list_views")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetIntelligenceConfiguration" | "get_intelligence_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_intelligence_configuration::invoke(context, input)); future.await }
        "ListAccessGrants" | "list_access_grants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_grants::invoke(context, input)); future.await }
        "ListDomains" | "list_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domains::invoke(context, input)); future.await }
        "ListIntegrations" | "list_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_integrations::invoke(context, input)); future.await }
        "ListLookups" | "list_lookups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_lookups::invoke(context, input)); future.await }
        "ListSpaces" | "list_spaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_spaces::invoke(context, input)); future.await }
        "ListViews" | "list_views" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_views::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudwatchomni"))),
    }
}
