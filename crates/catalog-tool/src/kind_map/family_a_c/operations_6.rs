use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("b2bi", "GetPartnership", "AWS::B2BI::Partnership"),
    operation("b2bi", "GetProfile", "AWS::B2BI::Profile"),
    operation("b2bi", "ListCapabilities", "AWS::B2BI::Capability"),
    operation("b2bi", "ListPartnerships", "AWS::B2BI::Partnership"),
    operation("b2bi", "ListProfiles", "AWS::B2BI::Profile"),
    operation(
        "backup-gateway",
        "GetGateway",
        "AWS::ApiOnly::BackupGatewayGateway",
    ),
    operation(
        "backup-gateway",
        "GetHypervisor",
        "AWS::BackupGateway::Hypervisor",
    ),
    operation(
        "backup-gateway",
        "GetVirtualMachine",
        "AWS::ApiOnly::BackupGatewayVirtualMachine",
    ),
    operation(
        "backup-gateway",
        "ListGateways",
        "AWS::ApiOnly::BackupGatewayGateway",
    ),
    operation(
        "backup-gateway",
        "ListHypervisors",
        "AWS::BackupGateway::Hypervisor",
    ),
    operation(
        "backup-gateway",
        "ListVirtualMachines",
        "AWS::ApiOnly::BackupGatewayVirtualMachine",
    ),
    operation("backup", "DescribeBackupVault", "AWS::Backup::BackupVault"),
    operation("backup", "DescribeFramework", "AWS::Backup::Framework"),
    operation("backup", "DescribeReportPlan", "AWS::Backup::ReportPlan"),
    operation(
        "backup",
        "ListBackupAccessPoints",
        "AWS::ApiOnly::BackupAccessPoint",
    ),
    operation("backup", "ListBackupJobs", "AWS::ApiOnly::BackupBackupJob"),
    operation("backup", "ListBackupPlans", "AWS::Backup::BackupPlan"),
    operation("backup", "ListBackupVaults", "AWS::Backup::BackupVault"),
    operation("backup", "ListCopyJobs", "AWS::ApiOnly::BackupCopyJob"),
    operation("backup", "ListFrameworks", "AWS::Backup::Framework"),
];
