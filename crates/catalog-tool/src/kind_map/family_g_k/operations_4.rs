use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "iotfleetwise" => {
        "ListDecoderManifests" => "AWS::IoTFleetWise::DecoderManifest",
        "ListVehicles" => "AWS::IoTFleetWise::Vehicle",
        "ListCampaigns" => "AWS::IoTFleetWise::Campaign",
        "ListStateTemplates" => "AWS::IoTFleetWise::StateTemplate",
    },
    "iotsecuretunneling" => {
        "ListTunnels" => "AWS::IoTSecureTunneling::Tunnel",
    },
    "iotsitewise" => {
        "ListAssetModels" => "AWS::IoTSiteWise::AssetModel",
        "ListAssets" => "AWS::IoTSiteWise::Asset",
        "ListGateways" => "AWS::IoTSiteWise::Gateway",
        "ListPortals" => "AWS::IoTSiteWise::Portal",
        "ListComputationModels" => "AWS::IoTSiteWise::ComputationModel",
    },
    "iotthingsgraph" => {
        "SearchFlowTemplates" => "AWS::IoTThingsGraph::FlowTemplate",
        "SearchSystemTemplates" => "AWS::ApiOnly::IoTThingsGraphSystemTemplate",
        "SearchSystemInstances" => "AWS::ApiOnly::IoTThingsGraphSystemInstance",
    },
    "iottwinmaker" => {
        "ListWorkspaces" => "AWS::IoTTwinMaker::Workspace",
        "GetWorkspace" => "AWS::IoTTwinMaker::Workspace",
    },
    "ivs" => {
        "ListChannels" => "AWS::IVS::Channel",
        "ListRecordingConfigurations" => "AWS::IVS::RecordingConfiguration",
        "ListPlaybackKeyPairs" => "AWS::IVS::PlaybackKeyPair",
        "ListPlaybackRestrictionPolicies" => "AWS::IVS::PlaybackRestrictionPolicy",
    },
    "ivs-realtime" => {
        "ListStages" => "AWS::IVS::Stage",
    },
    "iotsitewise" => {
        "ListAssetModelCompositeModels" => "AWS::ApiOnly::IoTSiteWiseAssetModelCompositeModel",
        "ListAssetModelProperties" => "AWS::ApiOnly::IoTSiteWiseAssetModelProperty",
        "ListAssetProperties" => "AWS::ApiOnly::IoTSiteWiseAssetProperty",
    },
];
