use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "codeguruprofiler/op_describe_profiling_group.rs"]
mod op_describe_profiling_group;
#[path = "codeguruprofiler/op_list_profiling_groups.rs"]
mod op_list_profiling_groups;

fn client(context: &Context) -> Result<aws_sdk_codeguruprofiler::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codeguruprofiler::Client>("aws_sdk_codeguruprofiler", context.max_body_bytes(), || {
        let config = aws_sdk_codeguruprofiler::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codeguruprofiler::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeProfilingGroup" | "describe_profiling_group" | "ListProfilingGroups" | "list_profiling_groups")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeProfilingGroup" | "describe_profiling_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_profiling_group::invoke(context, input)); future.await }
        "ListProfilingGroups" | "list_profiling_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_profiling_groups::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codeguruprofiler"))),
    }
}
