use super::super::policy::{Id, Resource};

pub(super) const RESOURCES: &[Resource] = &[
    inventory!(Region "ListChannels", "Channels", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name", "RoleArn", "State"], tags: "Tags"),
    inventory!(Region "ListInputDevices", "InputDevices", Id::Arn("Arn"), Next,
        &[
            "Arn", "ConnectionState", "DeviceSettingsSyncState", "DeviceUpdateStatus", "Id", "Name",
            "Type", "OutputType",
        ], tags: "Tags"),
    inventory!(Region "ListInputSecurityGroups", "InputSecurityGroups", Id::Arn("Arn"), Next,
        &["Arn", "Id", "State"], tags: "Tags"),
    inventory!(Region "ListInputs", "Inputs", Id::Arn("Arn"), Next,
        &["Arn", "Id", "InputSourceType", "Name", "RoleArn", "State", "Type"], tags: "Tags"),
    inventory!(Region "ListMultiplexes", "Multiplexes", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name", "State"], tags: "Tags"),
    inventory!(Region "ListNetworks", "Networks", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name", "State"]),
    inventory!(Region "ListClusters", "Clusters", Id::Arn("Arn"), Next,
        &["Arn", "ClusterType", "Id", "InstanceRoleArn", "Name", "State"]),
    inventory!(Region "ListSdiSources", "SdiSources", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name", "State", "Type"]),
    inventory!(Region "ListSignalMaps", "SignalMaps", Id::Arn("Arn"), Next,
        &["Arn", "Id", "MonitorDeploymentStatus", "Name", "Status"], tags: "Tags"),
    inventory!(Region "ListCloudWatchAlarmTemplates", "CloudWatchAlarmTemplates", Id::Arn("Arn"), Next,
        &["Arn", "GroupId", "Id", "MetricName", "Name", "TargetResourceType"], tags: "Tags"),
    inventory!(Region "ListCloudWatchAlarmTemplateGroups", "CloudWatchAlarmTemplateGroups", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name"], tags: "Tags"),
    inventory!(Region "ListEventBridgeRuleTemplates", "EventBridgeRuleTemplates", Id::Arn("Arn"), Next,
        &["Arn", "EventType", "GroupId", "Id", "Name"], tags: "Tags"),
    inventory!(Region "ListEventBridgeRuleTemplateGroups", "EventBridgeRuleTemplateGroups", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name"], tags: "Tags"),
    Resource {
        bindings: &[("ClusterId", "ListClusters", "Id")],
        ..inventory!(Region "ListChannelPlacementGroups", "ChannelPlacementGroups", Id::Arn("Arn"), Next,
            &["Arn", "Id", "ClusterId", "Name", "State"])
    },
    Resource {
        bindings: &[("ClusterId", "ListClusters", "Id")],
        ..inventory!(Region "ListNodes", "Nodes", Id::Arn("Arn"), Next,
            &["Arn", "Id", "ClusterId", "Name", "State"])
    },
];
