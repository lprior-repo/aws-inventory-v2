use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "app-mesh" => {
        "DescribeMesh" => "AWS::AppMesh::Mesh",
        "ListMeshes" => "AWS::AppMesh::Mesh",
        "ListVirtualGateways" => "AWS::AppMesh::VirtualGateway",
        "ListVirtualNodes" => "AWS::AppMesh::VirtualNode",
        "ListVirtualRouters" => "AWS::AppMesh::VirtualRouter",
        "ListVirtualServices" => "AWS::AppMesh::VirtualService",
    },
    "appconfig" => {
        "GetApplication" => "AWS::AppConfig::Application",
        "GetDeploymentStrategy" => "AWS::AppConfig::DeploymentStrategy",
        "GetExtension" => "AWS::AppConfig::Extension",
        "GetExtensionAssociation" => "AWS::AppConfig::ExtensionAssociation",
        "ListApplications" => "AWS::AppConfig::Application",
        "ListConfigurationProfiles" => "AWS::AppConfig::ConfigurationProfile",
        "ListDeploymentStrategies" => "AWS::AppConfig::DeploymentStrategy",
        "ListEnvironments" => "AWS::AppConfig::Environment",
        "ListExperimentDefinitions" => "AWS::ApiOnly::AppConfigExperiment",
        "ListExtensionAssociations" => "AWS::AppConfig::ExtensionAssociation",
        "ListExtensions" => "AWS::AppConfig::Extension",
    },
    "appfabric" => {
        "GetAppBundle" => "AWS::AppFabric::AppBundle",
        "ListAppAuthorizations" => "AWS::AppFabric::AppAuthorization",
        "ListAppBundles" => "AWS::AppFabric::AppBundle",
    },
];
