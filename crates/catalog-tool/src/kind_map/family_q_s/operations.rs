use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "quicksight" => { QuickSight::ApprovalPolicy => [ListApprovalPolicies] },
    "s3files" => {
        S3Files::FileSystem => [ListFileSystems],
        S3Files::MountTarget => [ListMountTargets],
    },
    "sesv2" => {
        SES::ConfigurationSet => [ListConfigurationSets],
        SES::EmailIdentity => [ListEmailIdentities],
        SES::Template => [ListEmailTemplates],
    },
    "sns" => { SNS::Topic => [GetTopicAttributes, GetDataProtectionPolicy] },
    "route-53" => {
        Route53::HostedZone => [GetHostedZone],
        Route53::DelegationSet => [GetReusableDelegationSet],
        Route53::TrafficPolicyInstance => [ListTrafficPolicyInstancesByHostedZone],
    },
];
