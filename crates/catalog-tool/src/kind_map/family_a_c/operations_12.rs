use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "clouddirectory",
        "ListDirectories",
        "AWS::ApiOnly::CloudDirectoryDirectory",
    ),
    operation(
        "clouddirectory",
        "ListPublishedSchemaArns",
        "AWS::ApiOnly::CloudDirectorySchema",
    ),
    operation(
        "cloudextensions",
        "ListProfiles",
        "AWS::ApiOnly::CloudExtensionsProfile",
    ),
    operation(
        "cloudextensions",
        "ListProfileEntries",
        "AWS::ApiOnly::CloudExtensionsProfileEntry",
    ),
    operation(
        "cloudformation",
        "ListGeneratedTemplates",
        "AWS::ApiOnly::CloudFormationGeneratedTemplate",
    ),
    operation(
        "cloudformation",
        "ListResourceScans",
        "AWS::ApiOnly::CloudFormationResourceScan",
    ),
    operation("cloudformation", "ListStacks", "AWS::CloudFormation::Stack"),
    operation(
        "cloudformation",
        "ListStackSets",
        "AWS::CloudFormation::StackSet",
    ),
    operation(
        "cloudhsm-v2",
        "DescribeBackups",
        "AWS::ApiOnly::CloudHSMV2Backup",
    ),
    operation("cloudhsm", "DescribeHapg", "AWS::ApiOnly::CloudHSMHAPG"),
    operation("cloudhsm", "DescribeHsm", "AWS::ApiOnly::CloudHSMHSM"),
    operation("cloudhsm", "ListHapgs", "AWS::ApiOnly::CloudHSMHAPG"),
    operation("cloudhsm", "ListHsms", "AWS::ApiOnly::CloudHSMHSM"),
    operation(
        "cloudhsm",
        "ListLunaClients",
        "AWS::ApiOnly::CloudHSMClient",
    ),
    operation(
        "cloudsearch",
        "DescribeDomains",
        "AWS::ApiOnly::CloudSearchDomain",
    ),
    operation("cloudtrail", "DescribeTrails", "AWS::CloudTrail::Trail"),
    operation("cloudtrail", "GetChannel", "AWS::CloudTrail::Channel"),
    operation(
        "cloudtrail",
        "GetEventDataStore",
        "AWS::CloudTrail::EventDataStore",
    ),
    operation("cloudtrail", "GetTrail", "AWS::CloudTrail::Trail"),
    operation("cloudtrail", "ListTrails", "AWS::CloudTrail::Trail"),
    operation("cloudtrail", "ListChannels", "AWS::CloudTrail::Channel"),
    operation("cloudtrail", "ListDashboards", "AWS::CloudTrail::Dashboard"),
];
