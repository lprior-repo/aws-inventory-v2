use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "elastic_beanstalk/op_describe_application_versions.rs"]
mod op_describe_application_versions;
#[path = "elastic_beanstalk/op_describe_applications.rs"]
mod op_describe_applications;
#[path = "elastic_beanstalk/op_describe_environments.rs"]
mod op_describe_environments;

fn client(context: &Context) -> Result<aws_sdk_elasticbeanstalk::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elasticbeanstalk::Client>("aws_sdk_elasticbeanstalk", context.max_body_bytes(), || {
        let config = aws_sdk_elasticbeanstalk::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elasticbeanstalk::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeApplicationVersions" | "describe_application_versions" | "DescribeApplications" | "describe_applications" | "DescribeEnvironments" | "describe_environments")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeApplicationVersions" | "describe_application_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_application_versions::invoke(context, input)); future.await }
        "DescribeApplications" | "describe_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_applications::invoke(context, input)); future.await }
        "DescribeEnvironments" | "describe_environments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_environments::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elastic-beanstalk"))),
    }
}
