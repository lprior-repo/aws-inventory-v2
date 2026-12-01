use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "drs/op_describe_jobs.rs"]
mod op_describe_jobs;
#[path = "drs/op_describe_launch_configuration_templates.rs"]
mod op_describe_launch_configuration_templates;
#[path = "drs/op_describe_recovery_instances.rs"]
mod op_describe_recovery_instances;
#[path = "drs/op_describe_recovery_snapshots.rs"]
mod op_describe_recovery_snapshots;
#[path = "drs/op_describe_replication_configuration_templates.rs"]
mod op_describe_replication_configuration_templates;
#[path = "drs/op_describe_source_networks.rs"]
mod op_describe_source_networks;
#[path = "drs/op_describe_source_servers.rs"]
mod op_describe_source_servers;
#[path = "drs/op_list_recovery_plan_execution_steps.rs"]
mod op_list_recovery_plan_execution_steps;
#[path = "drs/op_list_recovery_plan_executions.rs"]
mod op_list_recovery_plan_executions;
#[path = "drs/op_list_recovery_plan_steps.rs"]
mod op_list_recovery_plan_steps;
#[path = "drs/op_list_recovery_plans.rs"]
mod op_list_recovery_plans;

fn client(context: &Context) -> Result<aws_sdk_drs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_drs::Client>("aws_sdk_drs", context.max_body_bytes(), || {
        let config = aws_sdk_drs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_drs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeJobs" | "describe_jobs" => true,
        "DescribeLaunchConfigurationTemplates" | "describe_launch_configuration_templates" => true,
        "DescribeRecoveryInstances" | "describe_recovery_instances" => true,
        "DescribeRecoverySnapshots" | "describe_recovery_snapshots" => true,
        "DescribeReplicationConfigurationTemplates" | "describe_replication_configuration_templates" => true,
        "DescribeSourceNetworks" | "describe_source_networks" => true,
        "DescribeSourceServers" | "describe_source_servers" => true,
        "ListRecoveryPlanExecutionSteps" | "list_recovery_plan_execution_steps" => true,
        "ListRecoveryPlanExecutions" | "list_recovery_plan_executions" => true,
        "ListRecoveryPlanSteps" | "list_recovery_plan_steps" => true,
        "ListRecoveryPlans" | "list_recovery_plans" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeJobs" | "describe_jobs" => op_describe_jobs::invoke(context, input).await,
        "DescribeLaunchConfigurationTemplates" | "describe_launch_configuration_templates" => op_describe_launch_configuration_templates::invoke(context, input).await,
        "DescribeRecoveryInstances" | "describe_recovery_instances" => op_describe_recovery_instances::invoke(context, input).await,
        "DescribeRecoverySnapshots" | "describe_recovery_snapshots" => op_describe_recovery_snapshots::invoke(context, input).await,
        "DescribeReplicationConfigurationTemplates" | "describe_replication_configuration_templates" => op_describe_replication_configuration_templates::invoke(context, input).await,
        "DescribeSourceNetworks" | "describe_source_networks" => op_describe_source_networks::invoke(context, input).await,
        "DescribeSourceServers" | "describe_source_servers" => op_describe_source_servers::invoke(context, input).await,
        "ListRecoveryPlanExecutionSteps" | "list_recovery_plan_execution_steps" => op_list_recovery_plan_execution_steps::invoke(context, input).await,
        "ListRecoveryPlanExecutions" | "list_recovery_plan_executions" => op_list_recovery_plan_executions::invoke(context, input).await,
        "ListRecoveryPlanSteps" | "list_recovery_plan_steps" => op_list_recovery_plan_steps::invoke(context, input).await,
        "ListRecoveryPlans" | "list_recovery_plans" => op_list_recovery_plans::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "drs"))),
    }
}
