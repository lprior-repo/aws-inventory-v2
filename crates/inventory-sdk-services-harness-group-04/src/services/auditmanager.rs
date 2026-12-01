use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "auditmanager/op_create_assessment.rs"]
mod op_create_assessment;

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
    match operation {
        "CreateAssessment" | "create_assessment" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAssessment" | "create_assessment" => op_create_assessment::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "auditmanager"))),
    }
}
