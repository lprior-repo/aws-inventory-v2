use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "datazone" => {
        "ListDomains" => "AWS::DataZone::Domain",
        "ListProjects" => "AWS::DataZone::Project",
        "ListEnvironments" => "AWS::DataZone::Environment",
        "ListEnvironmentProfiles" => "AWS::DataZone::EnvironmentProfile",
        "ListDataSources" => "AWS::DataZone::DataSource",
    },
    "dax" => {
        "DescribeClusters" => "AWS::DAX::Cluster",
        "DescribeParameterGroups" => "AWS::DAX::ParameterGroup",
        "DescribeSubnetGroups" => "AWS::DAX::SubnetGroup",
    },
    "deadline" => {
        "ListFarms" => "AWS::Deadline::Farm",
        "ListLicenseEndpoints" => "AWS::Deadline::LicenseEndpoint",
        "ListMonitors" => "AWS::Deadline::Monitor",
        "ListFleets" => "AWS::Deadline::Fleet",
        "ListQueues" => "AWS::Deadline::Queue",
    },
    "detective" => {
        "ListGraphs" => "AWS::Detective::Graph",
    },
    "device-farm" => {
        "ListDeviceInstances" => "AWS::ApiOnly::DeviceFarmDeviceInstance",
        "ListInstanceProfiles" => "AWS::ApiOnly::DeviceFarmInstanceProfile",
        "ListTestGridProjects" => "AWS::ApiOnly::DeviceFarmTestGridProject",
        "ListVPCEConfigurations" => "AWS::ApiOnly::DeviceFarmVPCEConfiguration",
    },
    "devops-agent" => {
        "ListAgentSpaces" => "AWS::ApiOnly::DevOpsAgentAgentSpace",
        "ListAssets" => "AWS::ApiOnly::DevOpsAgentAsset",
        "ListAssetFiles" => "AWS::ApiOnly::DevOpsAgentAssetFile",
        "ListAssetVersions" => "AWS::ApiOnly::DevOpsAgentAssetVersion",
        "ListAssociations" => "AWS::ApiOnly::DevOpsAgentAssociation",
        "ListBacklogTasks" => "AWS::ApiOnly::DevOpsAgentBacklogTask",
        "ListGoals" => "AWS::ApiOnly::DevOpsAgentGoal",
        "ListTriggers" => "AWS::ApiOnly::DevOpsAgentTrigger",
        "ListPrivateConnections" => "AWS::ApiOnly::DevOpsAgentPrivateConnection",
    },
];
