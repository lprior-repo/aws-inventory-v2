use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "b2bi" => {
        "GetPartnership" => "AWS::B2BI::Partnership",
        "GetProfile" => "AWS::B2BI::Profile",
        "ListCapabilities" => "AWS::B2BI::Capability",
        "ListPartnerships" => "AWS::B2BI::Partnership",
        "ListProfiles" => "AWS::B2BI::Profile",
    },
    "backup-gateway" => {
        "GetGateway" => "AWS::ApiOnly::BackupGatewayGateway",
        "GetHypervisor" => "AWS::BackupGateway::Hypervisor",
        "GetVirtualMachine" => "AWS::ApiOnly::BackupGatewayVirtualMachine",
        "ListGateways" => "AWS::ApiOnly::BackupGatewayGateway",
        "ListHypervisors" => "AWS::BackupGateway::Hypervisor",
        "ListVirtualMachines" => "AWS::ApiOnly::BackupGatewayVirtualMachine",
    },
    "backup" => {
        "DescribeBackupVault" => "AWS::Backup::BackupVault",
        "DescribeFramework" => "AWS::Backup::Framework",
        "DescribeReportPlan" => "AWS::Backup::ReportPlan",
        "ListBackupAccessPoints" => "AWS::ApiOnly::BackupAccessPoint",
        "ListBackupJobs" => "AWS::ApiOnly::BackupBackupJob",
        "ListBackupPlans" => "AWS::Backup::BackupPlan",
        "ListBackupVaults" => "AWS::Backup::BackupVault",
        "ListCopyJobs" => "AWS::ApiOnly::BackupCopyJob",
        "ListFrameworks" => "AWS::Backup::Framework",
    },
];
