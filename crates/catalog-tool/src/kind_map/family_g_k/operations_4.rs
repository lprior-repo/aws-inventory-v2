use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "iotfleetwise",
        "ListDecoderManifests",
        "AWS::IoTFleetWise::DecoderManifest",
    ),
    operation("iotfleetwise", "ListVehicles", "AWS::IoTFleetWise::Vehicle"),
    operation(
        "iotfleetwise",
        "ListCampaigns",
        "AWS::IoTFleetWise::Campaign",
    ),
    operation(
        "iotfleetwise",
        "ListStateTemplates",
        "AWS::IoTFleetWise::StateTemplate",
    ),
    operation(
        "iotsecuretunneling",
        "ListTunnels",
        "AWS::IoTSecureTunneling::Tunnel",
    ),
    operation(
        "iotsitewise",
        "ListAssetModels",
        "AWS::IoTSiteWise::AssetModel",
    ),
    operation("iotsitewise", "ListAssets", "AWS::IoTSiteWise::Asset"),
    operation("iotsitewise", "ListGateways", "AWS::IoTSiteWise::Gateway"),
    operation("iotsitewise", "ListPortals", "AWS::IoTSiteWise::Portal"),
    operation(
        "iotsitewise",
        "ListComputationModels",
        "AWS::IoTSiteWise::ComputationModel",
    ),
    operation(
        "iotthingsgraph",
        "SearchFlowTemplates",
        "AWS::IoTThingsGraph::FlowTemplate",
    ),
    operation(
        "iotthingsgraph",
        "SearchSystemTemplates",
        "AWS::ApiOnly::IoTThingsGraphSystemTemplate",
    ),
    operation(
        "iotthingsgraph",
        "SearchSystemInstances",
        "AWS::ApiOnly::IoTThingsGraphSystemInstance",
    ),
    operation(
        "iottwinmaker",
        "ListWorkspaces",
        "AWS::IoTTwinMaker::Workspace",
    ),
    operation(
        "iottwinmaker",
        "GetWorkspace",
        "AWS::IoTTwinMaker::Workspace",
    ),
    operation("ivs", "ListChannels", "AWS::IVS::Channel"),
    operation(
        "ivs",
        "ListRecordingConfigurations",
        "AWS::IVS::RecordingConfiguration",
    ),
    operation("ivs", "ListPlaybackKeyPairs", "AWS::IVS::PlaybackKeyPair"),
    operation(
        "ivs",
        "ListPlaybackRestrictionPolicies",
        "AWS::IVS::PlaybackRestrictionPolicy",
    ),
    operation("ivs-realtime", "ListStages", "AWS::IVS::Stage"),
    operation(
        "iotsitewise",
        "ListAssetModelCompositeModels",
        "AWS::ApiOnly::IoTSiteWiseAssetModelCompositeModel",
    ),
    operation(
        "iotsitewise",
        "ListAssetModelProperties",
        "AWS::ApiOnly::IoTSiteWiseAssetModelProperty",
    ),
    operation(
        "iotsitewise",
        "ListAssetProperties",
        "AWS::ApiOnly::IoTSiteWiseAssetProperty",
    ),
];
