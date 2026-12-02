use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateApp" | "create_app" | "CreateAppVersionResource" | "create_app_version_resource" | "CreateResiliencyPolicy" | "create_resiliency_policy" | "PublishAppVersion" | "publish_app_version" | "StartAppAssessment" | "start_app_assessment" | "UpdateApp" | "update_app")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApp" | "create_app" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_app::invoke(context, input)); future.await }
        "CreateAppVersionResource" | "create_app_version_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_app_version_resource::invoke(context, input)); future.await }
        "CreateResiliencyPolicy" | "create_resiliency_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_resiliency_policy::invoke(context, input)); future.await }
        "PublishAppVersion" | "publish_app_version" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_publish_app_version::invoke(context, input)); future.await }
        "StartAppAssessment" | "start_app_assessment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_app_assessment::invoke(context, input)); future.await }
        "UpdateApp" | "update_app" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_update_app::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "resiliencehub"))),
    }
}
