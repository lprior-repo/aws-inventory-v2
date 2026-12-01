use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "medialive",
        "ListCloudWatchAlarmTemplateGroups",
        "AWS::MediaLive::CloudWatchAlarmTemplateGroup",
    ),
    operation(
        "medialive",
        "ListEventBridgeRuleTemplates",
        "AWS::MediaLive::EventBridgeRuleTemplate",
    ),
    operation(
        "medialive",
        "ListEventBridgeRuleTemplateGroups",
        "AWS::MediaLive::EventBridgeRuleTemplateGroup",
    ),
    operation(
        "mediapackage-vod",
        "ListPackagingConfigurations",
        "AWS::MediaPackage::PackagingConfiguration",
    ),
    operation(
        "mediapackage-vod",
        "ListPackagingGroups",
        "AWS::MediaPackage::PackagingGroup",
    ),
    operation(
        "mediapackage-vod",
        "ListAssets",
        "AWS::ApiOnly::MediaPackageVodAsset",
    ),
    operation(
        "mediapackage",
        "ListOriginEndpoints",
        "AWS::MediaPackage::OriginEndpoint",
    ),
    operation(
        "mediapackage",
        "ListVodAssets",
        "AWS::ApiOnly::MediaPackageVodAsset",
    ),
    operation(
        "mediapackagev2",
        "ListChannelGroups",
        "AWS::MediaPackageV2::ChannelGroup",
    ),
    operation(
        "mediapackagev2",
        "ListChannels",
        "AWS::MediaPackageV2::Channel",
    ),
    operation(
        "mediapackagev2",
        "ListOriginEndpoints",
        "AWS::MediaPackageV2::OriginEndpoint",
    ),
    operation("mediastore", "ListContainers", "AWS::MediaStore::Container"),
    operation("mediatailor", "ListChannels", "AWS::MediaTailor::Channel"),
    operation(
        "mediatailor",
        "ListSourceLocations",
        "AWS::MediaTailor::SourceLocation",
    ),
    operation(
        "medical-imaging",
        "ListDatastores",
        "AWS::HealthImaging::Datastore",
    ),
    operation("memorydb", "DescribeClusters", "AWS::MemoryDB::Cluster"),
    operation(
        "memorydb",
        "DescribeMultiRegionClusters",
        "AWS::MemoryDB::MultiRegionCluster",
    ),
    operation(
        "memorydb",
        "DescribeParameterGroups",
        "AWS::MemoryDB::ParameterGroup",
    ),
    operation(
        "memorydb",
        "DescribeSubnetGroups",
        "AWS::MemoryDB::SubnetGroup",
    ),
    operation("memorydb", "DescribeACLs", "AWS::MemoryDB::ACL"),
    operation("memorydb", "DescribeUsers", "AWS::MemoryDB::User"),
    operation("memorydb", "DescribeSnapshots", "AWS::MemoryDB::Snapshot"),
];
