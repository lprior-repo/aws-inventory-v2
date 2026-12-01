use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateComputeEnvironment" | "create_compute_environment" => true,
        "CreateConsumableResource" | "create_consumable_resource" => true,
        "CreateJobQueue" | "create_job_queue" => true,
        "CreateQuotaShare" | "create_quota_share" => true,
        "CreateSchedulingPolicy" | "create_scheduling_policy" => true,
        "CreateServiceEnvironment" | "create_service_environment" => true,
        "RegisterJobDefinition" | "register_job_definition" => true,
        "SubmitJob" | "submit_job" => true,
        "SubmitServiceJob" | "submit_service_job" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateComputeEnvironment" | "create_compute_environment" => op_create_compute_environment::invoke(context, input).await,
        "CreateConsumableResource" | "create_consumable_resource" => op_create_consumable_resource::invoke(context, input).await,
        "CreateJobQueue" | "create_job_queue" => op_create_job_queue::invoke(context, input).await,
        "CreateQuotaShare" | "create_quota_share" => op_create_quota_share::invoke(context, input).await,
        "CreateSchedulingPolicy" | "create_scheduling_policy" => op_create_scheduling_policy::invoke(context, input).await,
        "CreateServiceEnvironment" | "create_service_environment" => op_create_service_environment::invoke(context, input).await,
        "RegisterJobDefinition" | "register_job_definition" => op_register_job_definition::invoke(context, input).await,
        "SubmitJob" | "submit_job" => op_submit_job::invoke(context, input).await,
        "SubmitServiceJob" | "submit_service_job" => op_submit_service_job::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "batch"))),
    }
}
