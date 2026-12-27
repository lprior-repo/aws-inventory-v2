use crate::kind_map::RelationMapping;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const ENTRIES: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::Lightsail::DiskSnapshot" => "fromDiskArn" => "AWS::Lightsail::Disk" => "arn" => "FROM_DISK",
    selected_account_region => "AWS::Lightsail::InstanceSnapshot" => "fromInstanceArn" => "AWS::Lightsail::Instance" => "arn" => "FROM_INSTANCE",
    selected_account_region => "AWS::M2::Application" => "environmentId" => "AWS::M2::Environment" => "environmentId" => "IN_ENVIRONMENT",
    selected_account_region => "AWS::NeptuneGraph::GraphSnapshot" => "sourceGraphId" => "AWS::NeptuneGraph::Graph" => "id" => "SNAPSHOT_OF",
    selected_arn_account_region => "AWS::Oam::Link" => "SinkArn" => "AWS::Oam::Sink" => "Arn" => "TARGETS_SINK",
    selected_account_region => "AWS::PCS::ComputeNodeGroup" => "clusterId" => "AWS::PCS::Cluster" => "id" => "IN_CLUSTER",
    selected_account_region => "AWS::PCS::Queue" => "clusterId" => "AWS::PCS::Cluster" => "id" => "IN_CLUSTER",
    selected_account_region => "AWS::RDS::DBInstance" => "DBClusterIdentifier" => "AWS::RDS::DBCluster" => "DBClusterIdentifier" => "IN_CLUSTER",
    selected_account_region => "AWS::NetworkManager::Device" => "SiteId" => "AWS::NetworkManager::Site" => "SiteId" => "AT_SITE",
    selected_account_region => "AWS::NetworkManager::Link" => "SiteId" => "AWS::NetworkManager::Site" => "SiteId" => "AT_SITE",
    selected_account_region => "AWS::RDS::DBSubnetGroup" => "VpcId" => "AWS::EC2::VPC" => "VpcId" => "IN_VPC",
];
