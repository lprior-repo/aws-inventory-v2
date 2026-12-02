use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "backup" => {
        "ListIndexedRecoveryPoints" => "AWS::ApiOnly::BackupRecoveryPoint",
        "ListLegalHolds" => "AWS::ApiOnly::BackupLegalHold",
        "ListProtectedResources" => "AWS::ApiOnly::BackupProtectedResource",
        "ListRecoveryPointsByBackupVault" => "AWS::ApiOnly::BackupRecoveryPoint",
        "ListReportJobs" => "AWS::ApiOnly::BackupReportJob",
        "ListReportPlans" => "AWS::Backup::ReportPlan",
        "ListRestoreJobs" => "AWS::ApiOnly::BackupRestoreJob",
        "ListRestoreTestingPlans" => "AWS::Backup::RestoreTestingPlan",
        "ListScanJobs" => "AWS::ApiOnly::BackupScanJob",
        "ListTieringConfigurations" => "AWS::Backup::TieringConfiguration",
    },
    "backupsearch" => {
        "ListSearchJobs" => "AWS::ApiOnly::BackupSearchSearchJob",
    },
    "batch" => {
        "DescribeComputeEnvironments" => "AWS::Batch::ComputeEnvironment",
        "DescribeJobQueues" => "AWS::Batch::JobQueue",
        "DescribeServiceEnvironments" => "AWS::Batch::ServiceEnvironment",
        "ListConsumableResources" => "AWS::Batch::ConsumableResource",
        "ListSchedulingPolicies" => "AWS::Batch::SchedulingPolicy",
    },
    "bcm-dashboards" => {
        "ListDashboards" => "AWS::ApiOnly::BCMDashboardsDashboard",
        "ListScheduledReports" => "AWS::ApiOnly::BCMDashboardsScheduledReport",
    },
    "bcm-data-exports" => {
        "ListExports" => "AWS::BCMDataExports::Export",
    },
    "bcm-pricing-calculator" => {
        "ListBillEstimates" => "AWS::ApiOnly::BCMPricingCalculatorBillEstimate",
    },
    "braket" => {
        "SearchSpendingLimits" => "AWS::Braket::SpendingLimit",
    },
];
