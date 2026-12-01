use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeBackupVault" | "describe_backup_vault" => true,
        "DescribeFramework" | "describe_framework" => true,
        "DescribeReportPlan" | "describe_report_plan" => true,
        "ListBackupAccessPoints" | "list_backup_access_points" => true,
        "ListBackupJobs" | "list_backup_jobs" => true,
        "ListBackupPlans" | "list_backup_plans" => true,
        "ListBackupSelections" | "list_backup_selections" => true,
        "ListBackupVaults" | "list_backup_vaults" => true,
        "ListCopyJobs" | "list_copy_jobs" => true,
        "ListFrameworks" | "list_frameworks" => true,
        "ListIndexedRecoveryPoints" | "list_indexed_recovery_points" => true,
        "ListLegalHolds" | "list_legal_holds" => true,
        "ListProtectedResources" | "list_protected_resources" => true,
        "ListRecoveryPointsByBackupVault" | "list_recovery_points_by_backup_vault" => true,
        "ListReportJobs" | "list_report_jobs" => true,
        "ListReportPlans" | "list_report_plans" => true,
        "ListRestoreJobs" | "list_restore_jobs" => true,
        "ListRestoreTestingPlans" | "list_restore_testing_plans" => true,
        "ListRestoreTestingSelections" | "list_restore_testing_selections" => true,
        "ListScanJobs" | "list_scan_jobs" => true,
        "ListTieringConfigurations" | "list_tiering_configurations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBackupVault" | "describe_backup_vault" => op_describe_backup_vault::invoke(context, input).await,
        "DescribeFramework" | "describe_framework" => op_describe_framework::invoke(context, input).await,
        "DescribeReportPlan" | "describe_report_plan" => op_describe_report_plan::invoke(context, input).await,
        "ListBackupAccessPoints" | "list_backup_access_points" => op_list_backup_access_points::invoke(context, input).await,
        "ListBackupJobs" | "list_backup_jobs" => op_list_backup_jobs::invoke(context, input).await,
        "ListBackupPlans" | "list_backup_plans" => op_list_backup_plans::invoke(context, input).await,
        "ListBackupSelections" | "list_backup_selections" => op_list_backup_selections::invoke(context, input).await,
        "ListBackupVaults" | "list_backup_vaults" => op_list_backup_vaults::invoke(context, input).await,
        "ListCopyJobs" | "list_copy_jobs" => op_list_copy_jobs::invoke(context, input).await,
        "ListFrameworks" | "list_frameworks" => op_list_frameworks::invoke(context, input).await,
        "ListIndexedRecoveryPoints" | "list_indexed_recovery_points" => op_list_indexed_recovery_points::invoke(context, input).await,
        "ListLegalHolds" | "list_legal_holds" => op_list_legal_holds::invoke(context, input).await,
        "ListProtectedResources" | "list_protected_resources" => op_list_protected_resources::invoke(context, input).await,
        "ListRecoveryPointsByBackupVault" | "list_recovery_points_by_backup_vault" => op_list_recovery_points_by_backup_vault::invoke(context, input).await,
        "ListReportJobs" | "list_report_jobs" => op_list_report_jobs::invoke(context, input).await,
        "ListReportPlans" | "list_report_plans" => op_list_report_plans::invoke(context, input).await,
        "ListRestoreJobs" | "list_restore_jobs" => op_list_restore_jobs::invoke(context, input).await,
        "ListRestoreTestingPlans" | "list_restore_testing_plans" => op_list_restore_testing_plans::invoke(context, input).await,
        "ListRestoreTestingSelections" | "list_restore_testing_selections" => op_list_restore_testing_selections::invoke(context, input).await,
        "ListScanJobs" | "list_scan_jobs" => op_list_scan_jobs::invoke(context, input).await,
        "ListTieringConfigurations" | "list_tiering_configurations" => op_list_tiering_configurations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backup"))),
    }
}
