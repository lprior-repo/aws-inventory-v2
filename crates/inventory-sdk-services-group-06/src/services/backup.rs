use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "backup/op_describe_backup_vault.rs"]
mod op_describe_backup_vault;
#[path = "backup/op_describe_framework.rs"]
mod op_describe_framework;
#[path = "backup/op_describe_report_plan.rs"]
mod op_describe_report_plan;
#[path = "backup/op_list_backup_access_points.rs"]
mod op_list_backup_access_points;
#[path = "backup/op_list_backup_jobs.rs"]
mod op_list_backup_jobs;
#[path = "backup/op_list_backup_plans.rs"]
mod op_list_backup_plans;
#[path = "backup/op_list_backup_selections.rs"]
mod op_list_backup_selections;
#[path = "backup/op_list_backup_vaults.rs"]
mod op_list_backup_vaults;
#[path = "backup/op_list_copy_jobs.rs"]
mod op_list_copy_jobs;
#[path = "backup/op_list_frameworks.rs"]
mod op_list_frameworks;
#[path = "backup/op_list_indexed_recovery_points.rs"]
mod op_list_indexed_recovery_points;
#[path = "backup/op_list_legal_holds.rs"]
mod op_list_legal_holds;
#[path = "backup/op_list_protected_resources.rs"]
mod op_list_protected_resources;
#[path = "backup/op_list_recovery_points_by_backup_vault.rs"]
mod op_list_recovery_points_by_backup_vault;
#[path = "backup/op_list_report_jobs.rs"]
mod op_list_report_jobs;
#[path = "backup/op_list_report_plans.rs"]
mod op_list_report_plans;
#[path = "backup/op_list_restore_jobs.rs"]
mod op_list_restore_jobs;
#[path = "backup/op_list_restore_testing_plans.rs"]
mod op_list_restore_testing_plans;
#[path = "backup/op_list_restore_testing_selections.rs"]
mod op_list_restore_testing_selections;
#[path = "backup/op_list_scan_jobs.rs"]
mod op_list_scan_jobs;
#[path = "backup/op_list_tiering_configurations.rs"]
mod op_list_tiering_configurations;

fn client(context: &Context) -> Result<aws_sdk_backup::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_backup::Client>("aws_sdk_backup", context.max_body_bytes(), || {
        let config = aws_sdk_backup::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_backup::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeBackupVault" | "describe_backup_vault" | "DescribeFramework" | "describe_framework" | "DescribeReportPlan" | "describe_report_plan" | "ListBackupAccessPoints" | "list_backup_access_points" | "ListBackupJobs" | "list_backup_jobs" | "ListBackupPlans" | "list_backup_plans" | "ListBackupSelections" | "list_backup_selections" | "ListBackupVaults" | "list_backup_vaults" | "ListCopyJobs" | "list_copy_jobs" | "ListFrameworks" | "list_frameworks" | "ListIndexedRecoveryPoints" | "list_indexed_recovery_points" | "ListLegalHolds" | "list_legal_holds" | "ListProtectedResources" | "list_protected_resources" | "ListRecoveryPointsByBackupVault" | "list_recovery_points_by_backup_vault" | "ListReportJobs" | "list_report_jobs" | "ListReportPlans" | "list_report_plans" | "ListRestoreJobs" | "list_restore_jobs" | "ListRestoreTestingPlans" | "list_restore_testing_plans" | "ListRestoreTestingSelections" | "list_restore_testing_selections" | "ListScanJobs" | "list_scan_jobs" | "ListTieringConfigurations" | "list_tiering_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBackupVault" | "describe_backup_vault" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_backup_vault::invoke(context, input)); future.await }
        "DescribeFramework" | "describe_framework" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_framework::invoke(context, input)); future.await }
        "DescribeReportPlan" | "describe_report_plan" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_report_plan::invoke(context, input)); future.await }
        "ListBackupAccessPoints" | "list_backup_access_points" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_backup_access_points::invoke(context, input)); future.await }
        "ListBackupJobs" | "list_backup_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_backup_jobs::invoke(context, input)); future.await }
        "ListBackupPlans" | "list_backup_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_backup_plans::invoke(context, input)); future.await }
        "ListBackupSelections" | "list_backup_selections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_backup_selections::invoke(context, input)); future.await }
        "ListBackupVaults" | "list_backup_vaults" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_backup_vaults::invoke(context, input)); future.await }
        "ListCopyJobs" | "list_copy_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_copy_jobs::invoke(context, input)); future.await }
        "ListFrameworks" | "list_frameworks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_frameworks::invoke(context, input)); future.await }
        "ListIndexedRecoveryPoints" | "list_indexed_recovery_points" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_indexed_recovery_points::invoke(context, input)); future.await }
        "ListLegalHolds" | "list_legal_holds" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_legal_holds::invoke(context, input)); future.await }
        "ListProtectedResources" | "list_protected_resources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_protected_resources::invoke(context, input)); future.await }
        "ListRecoveryPointsByBackupVault" | "list_recovery_points_by_backup_vault" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recovery_points_by_backup_vault::invoke(context, input)); future.await }
        "ListReportJobs" | "list_report_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_report_jobs::invoke(context, input)); future.await }
        "ListReportPlans" | "list_report_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_report_plans::invoke(context, input)); future.await }
        "ListRestoreJobs" | "list_restore_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_restore_jobs::invoke(context, input)); future.await }
        "ListRestoreTestingPlans" | "list_restore_testing_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_restore_testing_plans::invoke(context, input)); future.await }
        "ListRestoreTestingSelections" | "list_restore_testing_selections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_restore_testing_selections::invoke(context, input)); future.await }
        "ListScanJobs" | "list_scan_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scan_jobs::invoke(context, input)); future.await }
        "ListTieringConfigurations" | "list_tiering_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tiering_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backup"))),
    }
}
