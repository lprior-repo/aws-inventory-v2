use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "backup",
        "ListIndexedRecoveryPoints",
        "AWS::ApiOnly::BackupRecoveryPoint",
    ),
    operation("backup", "ListLegalHolds", "AWS::ApiOnly::BackupLegalHold"),
    operation(
        "backup",
        "ListProtectedResources",
        "AWS::ApiOnly::BackupProtectedResource",
    ),
    operation(
        "backup",
        "ListRecoveryPointsByBackupVault",
        "AWS::ApiOnly::BackupRecoveryPoint",
    ),
    operation("backup", "ListReportJobs", "AWS::ApiOnly::BackupReportJob"),
    operation("backup", "ListReportPlans", "AWS::Backup::ReportPlan"),
    operation(
        "backup",
        "ListRestoreJobs",
        "AWS::ApiOnly::BackupRestoreJob",
    ),
    operation(
        "backup",
        "ListRestoreTestingPlans",
        "AWS::Backup::RestoreTestingPlan",
    ),
    operation("backup", "ListScanJobs", "AWS::ApiOnly::BackupScanJob"),
    operation(
        "backup",
        "ListTieringConfigurations",
        "AWS::Backup::TieringConfiguration",
    ),
    operation(
        "backupsearch",
        "ListSearchJobs",
        "AWS::ApiOnly::BackupSearchSearchJob",
    ),
    operation(
        "batch",
        "DescribeComputeEnvironments",
        "AWS::Batch::ComputeEnvironment",
    ),
    operation("batch", "DescribeJobQueues", "AWS::Batch::JobQueue"),
    operation(
        "batch",
        "DescribeServiceEnvironments",
        "AWS::Batch::ServiceEnvironment",
    ),
    operation(
        "batch",
        "ListConsumableResources",
        "AWS::Batch::ConsumableResource",
    ),
    operation(
        "batch",
        "ListSchedulingPolicies",
        "AWS::Batch::SchedulingPolicy",
    ),
    operation(
        "bcm-dashboards",
        "ListDashboards",
        "AWS::ApiOnly::BCMDashboardsDashboard",
    ),
    operation(
        "bcm-dashboards",
        "ListScheduledReports",
        "AWS::ApiOnly::BCMDashboardsScheduledReport",
    ),
    operation(
        "bcm-data-exports",
        "ListExports",
        "AWS::BCMDataExports::Export",
    ),
    operation(
        "bcm-pricing-calculator",
        "ListBillEstimates",
        "AWS::ApiOnly::BCMPricingCalculatorBillEstimate",
    ),
    operation(
        "braket",
        "SearchSpendingLimits",
        "AWS::Braket::SpendingLimit",
    ),
];
