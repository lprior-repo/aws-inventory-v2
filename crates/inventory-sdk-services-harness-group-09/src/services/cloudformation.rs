use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "cloudformation/op_create_generated_template.rs"]
mod op_create_generated_template;
#[path = "cloudformation/op_create_stack.rs"]
mod op_create_stack;
#[path = "cloudformation/op_create_stack_set.rs"]
mod op_create_stack_set;
#[path = "cloudformation/op_describe_type.rs"]
mod op_describe_type;
#[path = "cloudformation/op_register_type.rs"]
mod op_register_type;
#[path = "cloudformation/op_start_resource_scan.rs"]
mod op_start_resource_scan;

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
    match operation {
        "CreateGeneratedTemplate" | "create_generated_template" => true,
        "CreateStack" | "create_stack" => true,
        "CreateStackSet" | "create_stack_set" => true,
        "DescribeType" | "describe_type" => true,
        "RegisterType" | "register_type" => true,
        "StartResourceScan" | "start_resource_scan" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateGeneratedTemplate" | "create_generated_template" => op_create_generated_template::invoke(context, input).await,
        "CreateStack" | "create_stack" => op_create_stack::invoke(context, input).await,
        "CreateStackSet" | "create_stack_set" => op_create_stack_set::invoke(context, input).await,
        "DescribeType" | "describe_type" => op_describe_type::invoke(context, input).await,
        "RegisterType" | "register_type" => op_register_type::invoke(context, input).await,
        "StartResourceScan" | "start_resource_scan" => op_start_resource_scan::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudformation"))),
    }
}
