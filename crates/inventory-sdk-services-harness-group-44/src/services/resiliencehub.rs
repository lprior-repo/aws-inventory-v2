use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "resiliencehub/op_create_app.rs"]
mod op_create_app;
#[path = "resiliencehub/op_create_app_version_resource.rs"]
mod op_create_app_version_resource;
#[path = "resiliencehub/op_create_resiliency_policy.rs"]
mod op_create_resiliency_policy;
#[path = "resiliencehub/op_publish_app_version.rs"]
mod op_publish_app_version;
#[path = "resiliencehub/op_start_app_assessment.rs"]
mod op_start_app_assessment;
#[path = "resiliencehub/op_update_app.rs"]
mod op_update_app;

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
        "CreateApp" | "create_app" => true,
        "CreateAppVersionResource" | "create_app_version_resource" => true,
        "CreateResiliencyPolicy" | "create_resiliency_policy" => true,
        "PublishAppVersion" | "publish_app_version" => true,
        "StartAppAssessment" | "start_app_assessment" => true,
        "UpdateApp" | "update_app" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApp" | "create_app" => op_create_app::invoke(context, input).await,
        "CreateAppVersionResource" | "create_app_version_resource" => op_create_app_version_resource::invoke(context, input).await,
        "CreateResiliencyPolicy" | "create_resiliency_policy" => op_create_resiliency_policy::invoke(context, input).await,
        "PublishAppVersion" | "publish_app_version" => op_publish_app_version::invoke(context, input).await,
        "StartAppAssessment" | "start_app_assessment" => op_start_app_assessment::invoke(context, input).await,
        "UpdateApp" | "update_app" => op_update_app::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resiliencehub"))),
    }
}
