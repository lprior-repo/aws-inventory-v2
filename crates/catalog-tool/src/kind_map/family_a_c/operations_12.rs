use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "clouddirectory" => {
        "ListDirectories" => "AWS::ApiOnly::CloudDirectoryDirectory",
        "ListPublishedSchemaArns" => "AWS::ApiOnly::CloudDirectorySchema",
    },
    "cloudextensions" => {
        "ListProfiles" => "AWS::ApiOnly::CloudExtensionsProfile",
        "ListProfileEntries" => "AWS::ApiOnly::CloudExtensionsProfileEntry",
    },
    "cloudformation" => {
        "ListGeneratedTemplates" => "AWS::ApiOnly::CloudFormationGeneratedTemplate",
        "ListResourceScans" => "AWS::ApiOnly::CloudFormationResourceScan",
        "ListStacks" => "AWS::CloudFormation::Stack",
        "ListStackSets" => "AWS::CloudFormation::StackSet",
    },
    "cloudhsm-v2" => {
        "DescribeBackups" => "AWS::ApiOnly::CloudHSMV2Backup",
    },
    "cloudhsm" => {
        "DescribeHapg" => "AWS::ApiOnly::CloudHSMHAPG",
        "DescribeHsm" => "AWS::ApiOnly::CloudHSMHSM",
        "ListHapgs" => "AWS::ApiOnly::CloudHSMHAPG",
        "ListHsms" => "AWS::ApiOnly::CloudHSMHSM",
        "ListLunaClients" => "AWS::ApiOnly::CloudHSMClient",
    },
    "cloudsearch" => {
        "DescribeDomains" => "AWS::ApiOnly::CloudSearchDomain",
    },
    "cloudtrail" => {
        "DescribeTrails" => "AWS::CloudTrail::Trail",
        "GetChannel" => "AWS::CloudTrail::Channel",
        "GetEventDataStore" => "AWS::CloudTrail::EventDataStore",
        "GetTrail" => "AWS::CloudTrail::Trail",
        "ListTrails" => "AWS::CloudTrail::Trail",
        "ListChannels" => "AWS::CloudTrail::Channel",
        "ListDashboards" => "AWS::CloudTrail::Dashboard",
    },
];
