use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "sesv2",
        "ListDeliverabilityTestReports",
        "AWS::ApiOnly::SESDeliverabilityTestReport",
    ),
    operation(
        "sesv2",
        "ListRecommendations",
        "AWS::ApiOnly::SESRecommendation",
    ),
    operation(
        "shield",
        "ListProtectionGroups",
        "AWS::Shield::ProtectionGroup",
    ),
    operation("shield", "ListProtections", "AWS::Shield::Protection"),
    operation("shield", "ListAttacks", "AWS::ApiOnly::ShieldAttack"),
    operation(
        "signer",
        "ListSigningProfiles",
        "AWS::Signer::SigningProfile",
    ),
    operation(
        "signer",
        "ListSigningJobs",
        "AWS::ApiOnly::SignerSigningJob",
    ),
    operation("simpledbv2", "ListExports", "AWS::ApiOnly::SimpleDBExport"),
    operation(
        "snow-device-management",
        "ListDevices",
        "AWS::ApiOnly::SnowDevice",
    ),
    operation(
        "snow-device-management",
        "ListTasks",
        "AWS::ApiOnly::SnowDeviceTask",
    ),
    operation("snowball", "ListClusters", "AWS::ApiOnly::SnowballCluster"),
    operation("snowball", "ListJobs", "AWS::ApiOnly::SnowballJob"),
    operation(
        "snowball",
        "ListLongTermPricing",
        "AWS::ApiOnly::SnowballLongTermRental",
    ),
    operation(
        "socialmessaging",
        "ListLinkedWhatsAppBusinessAccounts",
        "AWS::ApiOnly::WhatsAppBusinessAccount",
    ),
    operation(
        "ssm",
        "DescribeInstanceInformation",
        "AWS::ApiOnly::SSMManagedInstance",
    ),
    operation(
        "ssm",
        "DescribeMaintenanceWindows",
        "AWS::SSM::MaintenanceWindow",
    ),
    operation("ssm", "DescribeParameters", "AWS::SSM::Parameter"),
    operation("ssm", "DescribePatchBaselines", "AWS::SSM::PatchBaseline"),
    operation("ssm", "ListAssociations", "AWS::SSM::Association"),
    operation("ssm", "ListOpsMetadata", "AWS::ApiOnly::SSMOpsMetadata"),
];
