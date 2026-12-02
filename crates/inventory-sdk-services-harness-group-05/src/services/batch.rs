use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "batch/op_create_compute_environment.rs"]
mod op_create_compute_environment;
#[path = "batch/op_create_consumable_resource.rs"]
mod op_create_consumable_resource;
#[path = "batch/op_create_job_queue.rs"]
mod op_create_job_queue;
#[path = "batch/op_create_quota_share.rs"]
mod op_create_quota_share;
#[path = "batch/op_create_scheduling_policy.rs"]
mod op_create_scheduling_policy;
#[path = "batch/op_create_service_environment.rs"]
mod op_create_service_environment;
#[path = "batch/op_register_job_definition.rs"]
mod op_register_job_definition;
#[path = "batch/op_submit_job.rs"]
mod op_submit_job;
#[path = "batch/op_submit_service_job.rs"]
mod op_submit_service_job;

fn client(context: &Context) -> Result<aws_sdk_batch::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_batch::Client>("aws_sdk_batch", context.max_body_bytes(), || {
        let config = aws_sdk_batch::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_batch::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateComputeEnvironment" | "create_compute_environment" | "CreateConsumableResource" | "create_consumable_resource" | "CreateJobQueue" | "create_job_queue" | "CreateQuotaShare" | "create_quota_share" | "CreateSchedulingPolicy" | "create_scheduling_policy" | "CreateServiceEnvironment" | "create_service_environment" | "RegisterJobDefinition" | "register_job_definition" | "SubmitJob" | "submit_job" | "SubmitServiceJob" | "submit_service_job")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateComputeEnvironment" | "create_compute_environment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_compute_environment::invoke(context, input)); future.await }
        "CreateConsumableResource" | "create_consumable_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_consumable_resource::invoke(context, input)); future.await }
        "CreateJobQueue" | "create_job_queue" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_job_queue::invoke(context, input)); future.await }
        "CreateQuotaShare" | "create_quota_share" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_quota_share::invoke(context, input)); future.await }
        "CreateSchedulingPolicy" | "create_scheduling_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_scheduling_policy::invoke(context, input)); future.await }
        "CreateServiceEnvironment" | "create_service_environment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_service_environment::invoke(context, input)); future.await }
        "RegisterJobDefinition" | "register_job_definition" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_register_job_definition::invoke(context, input)); future.await }
        "SubmitJob" | "submit_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_submit_job::invoke(context, input)); future.await }
        "SubmitServiceJob" | "submit_service_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_submit_service_job::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "batch"))),
    }
}
