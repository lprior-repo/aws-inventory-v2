use crate::kind_map::RelationMapping;
use crate::kind_map::relation_selectors::relation_rows;

pub(super) const ENTRIES: &[RelationMapping<'static>] = relation_rows![
    selected_account_region => "AWS::GameLift::Alias" => "RoutingStrategy.FleetId" => "AWS::GameLift::Fleet" => "FleetId" => "TARGETS_FLEET",
    selected_account_region => "AWS::GameLift::Fleet" => "BuildArn" => "AWS::GameLift::Build" => "BuildArn" => "BUILT_FROM",
    selected_account_region => "AWS::ImageBuilder::ImagePipeline" => "imageRecipeArn" => "AWS::ImageBuilder::ImageRecipe" => "arn" => "USES_RECIPE",
    selected_account_region => "AWS::ImageBuilder::ImagePipeline" => "containerRecipeArn" => "AWS::ImageBuilder::ContainerRecipe" => "arn" => "USES_RECIPE",
    selected_account_region => "AWS::ImageBuilder::ImagePipeline" => "infrastructureConfigurationArn" => "AWS::ImageBuilder::InfrastructureConfiguration" => "arn" => "USES_INFRASTRUCTURE",
    selected_account_region => "AWS::ImageBuilder::ImagePipeline" => "distributionConfigurationArn" => "AWS::ImageBuilder::DistributionConfiguration" => "arn" => "USES_DISTRIBUTION",
    selected_account_region => "AWS::IoTFleetWise::Fleet" => "signalCatalogArn" => "AWS::IoTFleetWise::SignalCatalog" => "arn" => "USES_SIGNAL_CATALOG",
    selected_account_region => "AWS::IoTFleetWise::ModelManifest" => "signalCatalogArn" => "AWS::IoTFleetWise::SignalCatalog" => "arn" => "USES_SIGNAL_CATALOG",
    selected_account_region => "AWS::IoTFleetWise::DecoderManifest" => "modelManifestArn" => "AWS::IoTFleetWise::ModelManifest" => "arn" => "USES_MODEL_MANIFEST",
    selected_account_region => "AWS::IoTFleetWise::Vehicle" => "modelManifestArn" => "AWS::IoTFleetWise::ModelManifest" => "arn" => "USES_MODEL_MANIFEST",
    selected_account_region => "AWS::IoTFleetWise::Vehicle" => "decoderManifestArn" => "AWS::IoTFleetWise::DecoderManifest" => "arn" => "USES_DECODER_MANIFEST",
    selected_account_region => "AWS::IoTFleetWise::Campaign" => "signalCatalogArn" => "AWS::IoTFleetWise::SignalCatalog" => "arn" => "USES_SIGNAL_CATALOG",
    selected_account_region => "AWS::IoTFleetWise::StateTemplate" => "signalCatalogArn" => "AWS::IoTFleetWise::SignalCatalog" => "arn" => "USES_SIGNAL_CATALOG",
    selected_account_region => "AWS::IoTSiteWise::Asset" => "assetModelId" => "AWS::IoTSiteWise::AssetModel" => "id" => "INSTANCE_OF",
    selected_account_region => "AWS::Cassandra::Table" => "keyspaceName" => "AWS::Cassandra::Keyspace" => "keyspaceName" => "IN_KEYSPACE",
    selected_account_region => "AWS::MSK::VpcConnection" => "TargetClusterArn" => "AWS::MSK::Cluster" => "ClusterArn" => "CONNECTS_TO",
    selected_account_region => "AWS::ApiOnly::MSKClusterOperation" => "ClusterArn" => "AWS::MSK::Cluster" => "ClusterArn" => "BELONGS_TO",
];

pub(super) const REQUEST_ENTRIES: &[RelationMapping<'static>] = relation_rows![
    request_account => "AWS::GlobalAccelerator::Listener" => "AcceleratorArn" => "AWS::GlobalAccelerator::Accelerator" => "AcceleratorArn" => "IN_ACCELERATOR",
    request_account => "AWS::GlobalAccelerator::EndpointGroup" => "ListenerArn" => "AWS::GlobalAccelerator::Listener" => "ListenerArn" => "IN_LISTENER",
    request_account => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingListener" => "AcceleratorArn" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingAccelerator" => "AcceleratorArn" => "IN_ACCELERATOR",
    request_account => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingEndpointGroup" => "ListenerArn" => "AWS::ApiOnly::GlobalAcceleratorCustomRoutingListener" => "ListenerArn" => "IN_LISTENER",
    request_account_region => "AWS::ApiOnly::IoTSiteWiseAssetModelCompositeModel" => "assetModelId" => "AWS::IoTSiteWise::AssetModel" => "id" => "CONTAINED_IN",
    request_account_region => "AWS::ApiOnly::IoTSiteWiseAssetModelProperty" => "assetModelId" => "AWS::IoTSiteWise::AssetModel" => "id" => "CONTAINED_IN",
    request_account_region => "AWS::ApiOnly::IoTSiteWiseAssetProperty" => "assetId" => "AWS::IoTSiteWise::Asset" => "id" => "CONTAINED_IN",
    request_account_region => "AWS::MSK::VpcConnection" => "ClusterArn" => "AWS::MSK::Cluster" => "ClusterArn" => "CONNECTED_TO",
    request_account_region => "AWS::ApiOnly::IoTPolicyAttachment" => "target" => "AWS::IoT::ThingGroup" => "groupArn" => "ATTACHED_TO",
    selected_account_region => "AWS::ApiOnly::IoTPolicyAttachment" => "policyArn" => "AWS::IoT::Policy" => "policyArn" => "USES_POLICY",
];
