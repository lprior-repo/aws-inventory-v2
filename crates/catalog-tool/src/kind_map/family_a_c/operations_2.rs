use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation("app-mesh", "DescribeMesh", "AWS::AppMesh::Mesh"),
    operation("app-mesh", "ListMeshes", "AWS::AppMesh::Mesh"),
    operation(
        "app-mesh",
        "ListVirtualGateways",
        "AWS::AppMesh::VirtualGateway",
    ),
    operation("app-mesh", "ListVirtualNodes", "AWS::AppMesh::VirtualNode"),
    operation(
        "app-mesh",
        "ListVirtualRouters",
        "AWS::AppMesh::VirtualRouter",
    ),
    operation(
        "app-mesh",
        "ListVirtualServices",
        "AWS::AppMesh::VirtualService",
    ),
    operation("appconfig", "GetApplication", "AWS::AppConfig::Application"),
    operation(
        "appconfig",
        "GetDeploymentStrategy",
        "AWS::AppConfig::DeploymentStrategy",
    ),
    operation("appconfig", "GetExtension", "AWS::AppConfig::Extension"),
    operation(
        "appconfig",
        "GetExtensionAssociation",
        "AWS::AppConfig::ExtensionAssociation",
    ),
    operation(
        "appconfig",
        "ListApplications",
        "AWS::AppConfig::Application",
    ),
    operation(
        "appconfig",
        "ListConfigurationProfiles",
        "AWS::AppConfig::ConfigurationProfile",
    ),
    operation(
        "appconfig",
        "ListDeploymentStrategies",
        "AWS::AppConfig::DeploymentStrategy",
    ),
    operation(
        "appconfig",
        "ListEnvironments",
        "AWS::AppConfig::Environment",
    ),
    operation(
        "appconfig",
        "ListExperimentDefinitions",
        "AWS::ApiOnly::AppConfigExperiment",
    ),
    operation(
        "appconfig",
        "ListExtensionAssociations",
        "AWS::AppConfig::ExtensionAssociation",
    ),
    operation("appconfig", "ListExtensions", "AWS::AppConfig::Extension"),
    operation("appfabric", "GetAppBundle", "AWS::AppFabric::AppBundle"),
    operation(
        "appfabric",
        "ListAppAuthorizations",
        "AWS::AppFabric::AppAuthorization",
    ),
    operation("appfabric", "ListAppBundles", "AWS::AppFabric::AppBundle"),
];
