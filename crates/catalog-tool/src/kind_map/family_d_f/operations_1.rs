use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("datazone", "ListDomains", "AWS::DataZone::Domain"),
    operation("datazone", "ListProjects", "AWS::DataZone::Project"),
    operation("datazone", "ListEnvironments", "AWS::DataZone::Environment"),
    operation(
        "datazone",
        "ListEnvironmentProfiles",
        "AWS::DataZone::EnvironmentProfile",
    ),
    operation("datazone", "ListDataSources", "AWS::DataZone::DataSource"),
    operation("dax", "DescribeClusters", "AWS::DAX::Cluster"),
    operation("dax", "DescribeParameterGroups", "AWS::DAX::ParameterGroup"),
    operation("dax", "DescribeSubnetGroups", "AWS::DAX::SubnetGroup"),
    operation("deadline", "ListFarms", "AWS::Deadline::Farm"),
    operation(
        "deadline",
        "ListLicenseEndpoints",
        "AWS::Deadline::LicenseEndpoint",
    ),
    operation("deadline", "ListMonitors", "AWS::Deadline::Monitor"),
    operation("deadline", "ListFleets", "AWS::Deadline::Fleet"),
    operation("deadline", "ListQueues", "AWS::Deadline::Queue"),
    operation("detective", "ListGraphs", "AWS::Detective::Graph"),
    operation(
        "device-farm",
        "ListDeviceInstances",
        "AWS::ApiOnly::DeviceFarmDeviceInstance",
    ),
    operation(
        "device-farm",
        "ListInstanceProfiles",
        "AWS::ApiOnly::DeviceFarmInstanceProfile",
    ),
    operation(
        "device-farm",
        "ListTestGridProjects",
        "AWS::ApiOnly::DeviceFarmTestGridProject",
    ),
    operation(
        "device-farm",
        "ListVPCEConfigurations",
        "AWS::ApiOnly::DeviceFarmVPCEConfiguration",
    ),
    operation(
        "devops-agent",
        "ListAgentSpaces",
        "AWS::ApiOnly::DevOpsAgentAgentSpace",
    ),
    operation(
        "devops-agent",
        "ListAssets",
        "AWS::ApiOnly::DevOpsAgentAsset",
    ),
    operation(
        "devops-agent",
        "ListAssetFiles",
        "AWS::ApiOnly::DevOpsAgentAssetFile",
    ),
    operation(
        "devops-agent",
        "ListAssetVersions",
        "AWS::ApiOnly::DevOpsAgentAssetVersion",
    ),
    operation(
        "devops-agent",
        "ListAssociations",
        "AWS::ApiOnly::DevOpsAgentAssociation",
    ),
    operation(
        "devops-agent",
        "ListBacklogTasks",
        "AWS::ApiOnly::DevOpsAgentBacklogTask",
    ),
    operation("devops-agent", "ListGoals", "AWS::ApiOnly::DevOpsAgentGoal"),
    operation(
        "devops-agent",
        "ListTriggers",
        "AWS::ApiOnly::DevOpsAgentTrigger",
    ),
    operation(
        "devops-agent",
        "ListPrivateConnections",
        "AWS::ApiOnly::DevOpsAgentPrivateConnection",
    ),
];
