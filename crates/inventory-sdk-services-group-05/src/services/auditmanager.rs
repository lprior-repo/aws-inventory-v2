use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "auditmanager/op_list_assessment_frameworks.rs"]
mod op_list_assessment_frameworks;
#[path = "auditmanager/op_list_assessment_reports.rs"]
mod op_list_assessment_reports;
#[path = "auditmanager/op_list_assessments.rs"]
mod op_list_assessments;
#[path = "auditmanager/op_list_controls.rs"]
mod op_list_controls;

fn client(context: &Context) -> Result<aws_sdk_auditmanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_auditmanager::Client>("aws_sdk_auditmanager", context.max_body_bytes(), || {
        let config = aws_sdk_auditmanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_auditmanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAssessmentFrameworks" | "list_assessment_frameworks" | "ListAssessmentReports" | "list_assessment_reports" | "ListAssessments" | "list_assessments" | "ListControls" | "list_controls")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAssessmentFrameworks" | "list_assessment_frameworks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assessment_frameworks::invoke(context, input)); future.await }
        "ListAssessmentReports" | "list_assessment_reports" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assessment_reports::invoke(context, input)); future.await }
        "ListAssessments" | "list_assessments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_assessments::invoke(context, input)); future.await }
        "ListControls" | "list_controls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_controls::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "auditmanager"))),
    }
}
