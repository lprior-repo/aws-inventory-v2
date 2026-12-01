use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "managedblockchain",
        "ListAccessors",
        "AWS::ManagedBlockchain::Accessor",
    ),
    operation(
        "managedblockchain",
        "ListNetworks",
        "AWS::ApiOnly::ManagedBlockchainNetwork",
    ),
    operation(
        "managedblockchain",
        "ListMembers",
        "AWS::ManagedBlockchain::Member",
    ),
    operation(
        "mediaconnect",
        "DescribeGatewayInstance",
        "AWS::ApiOnly::MediaConnectGatewayInstance",
    ),
    operation("mediaconnect", "ListBridges", "AWS::MediaConnect::Bridge"),
    operation("mediaconnect", "ListFlows", "AWS::MediaConnect::Flow"),
    operation("mediaconnect", "ListGateways", "AWS::MediaConnect::Gateway"),
    operation(
        "mediaconnect",
        "ListRouterInputs",
        "AWS::MediaConnect::RouterInput",
    ),
    operation(
        "mediaconnect",
        "ListRouterNetworkInterfaces",
        "AWS::MediaConnect::RouterNetworkInterface",
    ),
    operation(
        "mediaconnect",
        "ListRouterOutputs",
        "AWS::MediaConnect::RouterOutput",
    ),
    operation("mediaconvert", "ListQueues", "AWS::MediaConvert::Queue"),
    operation("medialive", "ListChannels", "AWS::MediaLive::Channel"),
    operation(
        "medialive",
        "ListInputDevices",
        "AWS::ApiOnly::MediaLiveInputDevice",
    ),
    operation(
        "medialive",
        "ListInputSecurityGroups",
        "AWS::MediaLive::InputSecurityGroup",
    ),
    operation("medialive", "ListInputs", "AWS::MediaLive::Input"),
    operation("medialive", "ListMultiplexes", "AWS::MediaLive::Multiplex"),
    operation("medialive", "ListNetworks", "AWS::MediaLive::Network"),
    operation("medialive", "ListClusters", "AWS::MediaLive::Cluster"),
    operation("medialive", "ListSdiSources", "AWS::MediaLive::SdiSource"),
    operation("medialive", "ListSignalMaps", "AWS::MediaLive::SignalMap"),
    operation(
        "medialive",
        "ListCloudWatchAlarmTemplates",
        "AWS::MediaLive::CloudWatchAlarmTemplate",
    ),
];
