use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "lakeformation/op_describe_resource.rs"]
mod op_describe_resource;
#[path = "lakeformation/op_list_lf_tag_expressions.rs"]
mod op_list_lf_tag_expressions;
#[path = "lakeformation/op_list_lf_tags.rs"]
mod op_list_lf_tags;
#[path = "lakeformation/op_list_resources.rs"]
mod op_list_resources;

fn client(context: &Context) -> Result<aws_sdk_lakeformation::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lakeformation::Client>("aws_sdk_lakeformation", context.max_body_bytes(), || {
        let config = aws_sdk_lakeformation::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lakeformation::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeResource" | "describe_resource" | "ListLFTagExpressions" | "list_lf_tag_expressions" | "ListLFTags" | "list_lf_tags" | "ListResources" | "list_resources")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeResource" | "describe_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_resource::invoke(context, input)); future.await }
        "ListLFTagExpressions" | "list_lf_tag_expressions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_lf_tag_expressions::invoke(context, input)); future.await }
        "ListLFTags" | "list_lf_tags" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_lf_tags::invoke(context, input)); future.await }
        "ListResources" | "list_resources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resources::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lakeformation"))),
    }
}
