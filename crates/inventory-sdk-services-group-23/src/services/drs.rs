use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeJobs" | "describe_jobs" | "DescribeLaunchConfigurationTemplates" | "describe_launch_configuration_templates" | "DescribeRecoveryInstances" | "describe_recovery_instances" | "DescribeRecoverySnapshots" | "describe_recovery_snapshots" | "DescribeReplicationConfigurationTemplates" | "describe_replication_configuration_templates" | "DescribeSourceNetworks" | "describe_source_networks" | "DescribeSourceServers" | "describe_source_servers" | "ListRecoveryPlanExecutionSteps" | "list_recovery_plan_execution_steps" | "ListRecoveryPlanExecutions" | "list_recovery_plan_executions" | "ListRecoveryPlanSteps" | "list_recovery_plan_steps" | "ListRecoveryPlans" | "list_recovery_plans")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeJobs" | "describe_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_jobs::invoke(context, input)); future.await }
        "DescribeLaunchConfigurationTemplates" | "describe_launch_configuration_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_launch_configuration_templates::invoke(context, input)); future.await }
        "DescribeRecoveryInstances" | "describe_recovery_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_recovery_instances::invoke(context, input)); future.await }
        "DescribeRecoverySnapshots" | "describe_recovery_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_recovery_snapshots::invoke(context, input)); future.await }
        "DescribeReplicationConfigurationTemplates" | "describe_replication_configuration_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replication_configuration_templates::invoke(context, input)); future.await }
        "DescribeSourceNetworks" | "describe_source_networks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_source_networks::invoke(context, input)); future.await }
        "DescribeSourceServers" | "describe_source_servers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_source_servers::invoke(context, input)); future.await }
        "ListRecoveryPlanExecutionSteps" | "list_recovery_plan_execution_steps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recovery_plan_execution_steps::invoke(context, input)); future.await }
        "ListRecoveryPlanExecutions" | "list_recovery_plan_executions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recovery_plan_executions::invoke(context, input)); future.await }
        "ListRecoveryPlanSteps" | "list_recovery_plan_steps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recovery_plan_steps::invoke(context, input)); future.await }
        "ListRecoveryPlans" | "list_recovery_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recovery_plans::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "drs"))),
    }
}
