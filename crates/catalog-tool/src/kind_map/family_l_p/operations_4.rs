use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "medialive" => {
        "ListCloudWatchAlarmTemplateGroups" => "AWS::MediaLive::CloudWatchAlarmTemplateGroup",
        "ListEventBridgeRuleTemplates" => "AWS::MediaLive::EventBridgeRuleTemplate",
        "ListEventBridgeRuleTemplateGroups" => "AWS::MediaLive::EventBridgeRuleTemplateGroup",
    },
    "mediapackage-vod" => {
        "ListPackagingConfigurations" => "AWS::MediaPackage::PackagingConfiguration",
        "ListPackagingGroups" => "AWS::MediaPackage::PackagingGroup",
        "ListAssets" => "AWS::ApiOnly::MediaPackageVodAsset",
    },
    "mediapackage" => {
        "ListOriginEndpoints" => "AWS::MediaPackage::OriginEndpoint",
        "ListVodAssets" => "AWS::ApiOnly::MediaPackageVodAsset",
    },
    "mediapackagev2" => {
        "ListChannelGroups" => "AWS::MediaPackageV2::ChannelGroup",
        "ListChannels" => "AWS::MediaPackageV2::Channel",
        "ListOriginEndpoints" => "AWS::MediaPackageV2::OriginEndpoint",
    },
    "mediastore" => {
        "ListContainers" => "AWS::MediaStore::Container",
    },
    "mediatailor" => {
        "ListChannels" => "AWS::MediaTailor::Channel",
        "ListSourceLocations" => "AWS::MediaTailor::SourceLocation",
    },
    "medical-imaging" => {
        "ListDatastores" => "AWS::HealthImaging::Datastore",
    },
    "memorydb" => {
        "DescribeClusters" => "AWS::MemoryDB::Cluster",
        "DescribeMultiRegionClusters" => "AWS::MemoryDB::MultiRegionCluster",
        "DescribeParameterGroups" => "AWS::MemoryDB::ParameterGroup",
        "DescribeSubnetGroups" => "AWS::MemoryDB::SubnetGroup",
        "DescribeACLs" => "AWS::MemoryDB::ACL",
        "DescribeUsers" => "AWS::MemoryDB::User",
        "DescribeSnapshots" => "AWS::MemoryDB::Snapshot",
    },
];
