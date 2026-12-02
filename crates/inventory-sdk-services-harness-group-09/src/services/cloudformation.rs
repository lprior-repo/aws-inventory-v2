use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateGeneratedTemplate" | "create_generated_template" | "CreateStack" | "create_stack" | "CreateStackSet" | "create_stack_set" | "DescribeType" | "describe_type" | "RegisterType" | "register_type" | "StartResourceScan" | "start_resource_scan")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateGeneratedTemplate" | "create_generated_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_generated_template::invoke(context, input)); future.await }
        "CreateStack" | "create_stack" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_stack::invoke(context, input)); future.await }
        "CreateStackSet" | "create_stack_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_stack_set::invoke(context, input)); future.await }
        "DescribeType" | "describe_type" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_type::invoke(context, input)); future.await }
        "RegisterType" | "register_type" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_register_type::invoke(context, input)); future.await }
        "StartResourceScan" | "start_resource_scan" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_resource_scan::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudformation"))),
    }
}
