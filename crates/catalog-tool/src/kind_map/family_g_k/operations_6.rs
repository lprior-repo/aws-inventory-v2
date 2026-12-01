use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "greengrassv2",
        "ListClientDevicesAssociatedWithCoreDevice",
        "AWS::ApiOnly::GreengrassCoreClientDeviceAssociation",
    ),
    operation(
        "guardduty",
        "ListCustomDetectionRules",
        "AWS::ApiOnly::GuardDutyCustomDetectionRule",
    ),
    operation(
        "guardduty",
        "ListCustomDetectionRuleAssociations",
        "AWS::ApiOnly::GuardDutyCustomDetectionRuleAssociation",
    ),
    operation("iam", "ListRoles", "AWS::IAM::Role"),
    operation("iam", "GetRole", "AWS::IAM::Role"),
    operation("iam", "GetGroup", "AWS::IAM::Group"),
    operation("iot", "ListSecurityProfiles", "AWS::IoT::SecurityProfile"),
    operation("iottwinmaker", "ListEntities", "AWS::IoTTwinMaker::Entity"),
    operation(
        "kinesis",
        "ListStreamConsumers",
        "AWS::Kinesis::StreamConsumer",
    ),
    operation("kinesis", "DescribeStreamSummary", "AWS::Kinesis::Stream"),
    operation(
        "kinesis-analytics-v2",
        "ListApplications",
        "AWS::KinesisAnalyticsV2::Application",
    ),
    operation(
        "kinesis-analytics-v2",
        "ListSnapshots",
        "AWS::KinesisAnalyticsV2::Snapshot",
    ),
    operation("kinesis-video", "ListStreams", "AWS::KinesisVideo::Stream"),
    operation(
        "kinesis-video",
        "ListSignalingChannels",
        "AWS::KinesisVideo::SignalingChannel",
    ),
];
