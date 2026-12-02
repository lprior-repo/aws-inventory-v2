use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "managedblockchain" => {
        "ListAccessors" => "AWS::ManagedBlockchain::Accessor",
        "ListNetworks" => "AWS::ApiOnly::ManagedBlockchainNetwork",
        "ListMembers" => "AWS::ManagedBlockchain::Member",
    },
    "mediaconnect" => {
        "DescribeGatewayInstance" => "AWS::ApiOnly::MediaConnectGatewayInstance",
        "ListBridges" => "AWS::MediaConnect::Bridge",
        "ListFlows" => "AWS::MediaConnect::Flow",
        "ListGateways" => "AWS::MediaConnect::Gateway",
        "ListRouterInputs" => "AWS::MediaConnect::RouterInput",
        "ListRouterNetworkInterfaces" => "AWS::MediaConnect::RouterNetworkInterface",
        "ListRouterOutputs" => "AWS::MediaConnect::RouterOutput",
    },
    "mediaconvert" => {
        "ListQueues" => "AWS::MediaConvert::Queue",
    },
    "medialive" => {
        "ListChannels" => "AWS::MediaLive::Channel",
        "ListInputDevices" => "AWS::ApiOnly::MediaLiveInputDevice",
        "ListInputSecurityGroups" => "AWS::MediaLive::InputSecurityGroup",
        "ListInputs" => "AWS::MediaLive::Input",
        "ListMultiplexes" => "AWS::MediaLive::Multiplex",
        "ListNetworks" => "AWS::MediaLive::Network",
        "ListClusters" => "AWS::MediaLive::Cluster",
        "ListSdiSources" => "AWS::MediaLive::SdiSource",
        "ListSignalMaps" => "AWS::MediaLive::SignalMap",
        "ListCloudWatchAlarmTemplates" => "AWS::MediaLive::CloudWatchAlarmTemplate",
    },
];
