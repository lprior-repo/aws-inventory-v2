use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "redshift_serverless/op_create_namespace.rs"]
mod op_create_namespace;
#[path = "redshift_serverless/op_create_snapshot.rs"]
mod op_create_snapshot;
#[path = "redshift_serverless/op_create_usage_limit.rs"]
mod op_create_usage_limit;
#[path = "redshift_serverless/op_create_workgroup.rs"]
mod op_create_workgroup;

fn client(context: &Context) -> Result<aws_sdk_redshiftserverless::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_redshiftserverless::Client>("aws_sdk_redshiftserverless", context.max_body_bytes(), || {
        let config = aws_sdk_redshiftserverless::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_redshiftserverless::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateNamespace" | "create_namespace" => true,
        "CreateSnapshot" | "create_snapshot" => true,
        "CreateUsageLimit" | "create_usage_limit" => true,
        "CreateWorkgroup" | "create_workgroup" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateNamespace" | "create_namespace" => op_create_namespace::invoke(context, input).await,
        "CreateSnapshot" | "create_snapshot" => op_create_snapshot::invoke(context, input).await,
        "CreateUsageLimit" | "create_usage_limit" => op_create_usage_limit::invoke(context, input).await,
        "CreateWorkgroup" | "create_workgroup" => op_create_workgroup::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "redshift-serverless"))),
    }
}
