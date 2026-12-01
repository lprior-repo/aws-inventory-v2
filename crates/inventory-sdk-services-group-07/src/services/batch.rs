use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "batch/op_describe_compute_environments.rs"]
mod op_describe_compute_environments;
#[path = "batch/op_describe_job_queues.rs"]
mod op_describe_job_queues;
#[path = "batch/op_describe_service_environments.rs"]
mod op_describe_service_environments;
#[path = "batch/op_list_consumable_resources.rs"]
mod op_list_consumable_resources;
#[path = "batch/op_list_jobs.rs"]
mod op_list_jobs;
#[path = "batch/op_list_quota_shares.rs"]
mod op_list_quota_shares;
#[path = "batch/op_list_scheduling_policies.rs"]
mod op_list_scheduling_policies;
#[path = "batch/op_list_service_jobs.rs"]
mod op_list_service_jobs;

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
        "DescribeComputeEnvironments" | "describe_compute_environments" => true,
        "DescribeJobQueues" | "describe_job_queues" => true,
        "DescribeServiceEnvironments" | "describe_service_environments" => true,
        "ListConsumableResources" | "list_consumable_resources" => true,
        "ListJobs" | "list_jobs" => true,
        "ListQuotaShares" | "list_quota_shares" => true,
        "ListSchedulingPolicies" | "list_scheduling_policies" => true,
        "ListServiceJobs" | "list_service_jobs" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeComputeEnvironments" | "describe_compute_environments" => op_describe_compute_environments::invoke(context, input).await,
        "DescribeJobQueues" | "describe_job_queues" => op_describe_job_queues::invoke(context, input).await,
        "DescribeServiceEnvironments" | "describe_service_environments" => op_describe_service_environments::invoke(context, input).await,
        "ListConsumableResources" | "list_consumable_resources" => op_list_consumable_resources::invoke(context, input).await,
        "ListJobs" | "list_jobs" => op_list_jobs::invoke(context, input).await,
        "ListQuotaShares" | "list_quota_shares" => op_list_quota_shares::invoke(context, input).await,
        "ListSchedulingPolicies" | "list_scheduling_policies" => op_list_scheduling_policies::invoke(context, input).await,
        "ListServiceJobs" | "list_service_jobs" => op_list_service_jobs::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "batch"))),
    }
}
