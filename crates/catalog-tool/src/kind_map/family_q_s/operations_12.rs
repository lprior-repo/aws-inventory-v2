use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "sesv2" => {
        "ListDeliverabilityTestReports" => "AWS::ApiOnly::SESDeliverabilityTestReport",
        "ListRecommendations" => "AWS::ApiOnly::SESRecommendation",
    },
    "shield" => {
        "ListProtectionGroups" => "AWS::Shield::ProtectionGroup",
        "ListProtections" => "AWS::Shield::Protection",
        "ListAttacks" => "AWS::ApiOnly::ShieldAttack",
    },
    "signer" => {
        "ListSigningProfiles" => "AWS::Signer::SigningProfile",
        "ListSigningJobs" => "AWS::ApiOnly::SignerSigningJob",
    },
    "simpledbv2" => {
        "ListExports" => "AWS::ApiOnly::SimpleDBExport",
    },
    "snow-device-management" => {
        "ListDevices" => "AWS::ApiOnly::SnowDevice",
        "ListTasks" => "AWS::ApiOnly::SnowDeviceTask",
    },
    "snowball" => {
        "ListClusters" => "AWS::ApiOnly::SnowballCluster",
        "ListJobs" => "AWS::ApiOnly::SnowballJob",
        "ListLongTermPricing" => "AWS::ApiOnly::SnowballLongTermRental",
    },
    "socialmessaging" => {
        "ListLinkedWhatsAppBusinessAccounts" => "AWS::ApiOnly::WhatsAppBusinessAccount",
    },
    "ssm" => {
        "DescribeInstanceInformation" => "AWS::ApiOnly::SSMManagedInstance",
        "DescribeMaintenanceWindows" => "AWS::SSM::MaintenanceWindow",
        "DescribeParameters" => "AWS::SSM::Parameter",
        "DescribePatchBaselines" => "AWS::SSM::PatchBaseline",
        "ListAssociations" => "AWS::SSM::Association",
        "ListOpsMetadata" => "AWS::ApiOnly::SSMOpsMetadata",
    },
];
