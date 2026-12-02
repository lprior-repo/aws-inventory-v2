use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "compute_optimizer/op_export_ec2_instance_recommendations.rs"]
mod op_export_ec2_instance_recommendations;
#[path = "compute_optimizer/op_update_enrollment_status.rs"]
mod op_update_enrollment_status;

fn client(context: &Context) -> Result<aws_sdk_computeoptimizer::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_computeoptimizer::Client>("aws_sdk_computeoptimizer", context.max_body_bytes(), || {
        let config = aws_sdk_computeoptimizer::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_computeoptimizer::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ExportEC2InstanceRecommendations" | "export_ec2_instance_recommendations" | "UpdateEnrollmentStatus" | "update_enrollment_status")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ExportEC2InstanceRecommendations" | "export_ec2_instance_recommendations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_export_ec2_instance_recommendations::invoke(context, input)); future.await }
        "UpdateEnrollmentStatus" | "update_enrollment_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_update_enrollment_status::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "compute-optimizer"))),
    }
}
