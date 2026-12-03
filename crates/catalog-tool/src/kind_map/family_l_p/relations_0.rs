use crate::kind_map::{RelationMapping, RelationPath, RelationSource, RelationTarget};

pub(super) const ENTRIES: &[RelationMapping<'static>] = &[
    RelationMapping::selected_account_region(
        "AWS::Lightsail::DiskSnapshot",
        "fromDiskArn",
        "AWS::Lightsail::Disk",
        "arn",
        "FROM_DISK",
    ),
    RelationMapping::selected_account_region(
        "AWS::Lightsail::InstanceSnapshot",
        "fromInstanceArn",
        "AWS::Lightsail::Instance",
        "arn",
        "FROM_INSTANCE",
    ),
    RelationMapping::selected_account_region(
        "AWS::M2::Application",
        "environmentId",
        "AWS::M2::Environment",
        "environmentId",
        "IN_ENVIRONMENT",
    ),
    RelationMapping::selected_account_region(
        "AWS::NeptuneGraph::GraphSnapshot",
        "sourceGraphId",
        "AWS::NeptuneGraph::Graph",
        "id",
        "SNAPSHOT_OF",
    ),
    RelationMapping {
        source_kind: "AWS::Oam::Link",
        source: RelationSource::SelectedOutput(RelationPath::Fields("SinkArn")),
        target_kind: "AWS::Oam::Sink",
        target: RelationTarget::SelectedOutput(RelationPath::Fields("Arn")),
        relation: "TARGETS_SINK",
        scope: "arn_account_region",
        guard: None,
    },
    RelationMapping::selected_account_region(
        "AWS::PCS::ComputeNodeGroup",
        "clusterId",
        "AWS::PCS::Cluster",
        "id",
        "IN_CLUSTER",
    ),
    RelationMapping::selected_account_region(
        "AWS::PCS::Queue",
        "clusterId",
        "AWS::PCS::Cluster",
        "id",
        "IN_CLUSTER",
    ),
    RelationMapping::selected_account_region(
        "AWS::NetworkManager::Device",
        "SiteId",
        "AWS::NetworkManager::Site",
        "SiteId",
        "AT_SITE",
    ),
    RelationMapping::selected_account_region(
        "AWS::NetworkManager::Link",
        "SiteId",
        "AWS::NetworkManager::Site",
        "SiteId",
        "AT_SITE",
    ),
];
