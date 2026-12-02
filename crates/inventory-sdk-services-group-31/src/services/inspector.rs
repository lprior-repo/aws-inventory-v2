use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "inspector/op_list_assessment_targets.rs"]
mod op_list_assessment_targets;
#[path = "inspector/op_list_assessment_templates.rs"]
mod op_list_assessment_templates;

fn client(context: &Context) -> Result<aws_sdk_inspector::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_inspector::Client>("aws_sdk_inspector", context.max_body_bytes(), || {
        let config = aws_sdk_inspector::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_inspector::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAssessmentTargets" | "list_assessment_targets" | "ListAssessmentTemplates" | "list_assessment_templates")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAssessmentTargets" | "list_assessment_targets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assessment_targets::invoke(context, input)); future.await }
        "ListAssessmentTemplates" | "list_assessment_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assessment_templates::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "inspector"))),
    }
}
