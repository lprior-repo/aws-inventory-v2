use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "identitystore" => {
        "ListIdentityStores" => "AWS::ApiOnly::IdentityStore",
        "DescribeIdentityStore" => "AWS::ApiOnly::IdentityStore",
    },
    "imagebuilder" => {
        "ListImagePipelines" => "AWS::ImageBuilder::ImagePipeline",
        "ListContainerRecipes" => "AWS::ImageBuilder::ContainerRecipe",
        "ListImageRecipes" => "AWS::ImageBuilder::ImageRecipe",
        "ListDistributionConfigurations" => "AWS::ImageBuilder::DistributionConfiguration",
        "ListInfrastructureConfigurations" => "AWS::ImageBuilder::InfrastructureConfiguration",
        "ListLifecyclePolicies" => "AWS::ImageBuilder::LifecyclePolicy",
        "ListImagePackages" => "AWS::ApiOnly::ImageBuilderImagePackage",
    },
    "inspector" => {
        "ListAssessmentTargets" => "AWS::Inspector::AssessmentTarget",
        "ListAssessmentTemplates" => "AWS::Inspector::AssessmentTemplate",
    },
    "inspector2" => {
        "ListFilters" => "AWS::InspectorV2::Filter",
        "ListCisScanConfigurations" => "AWS::InspectorV2::CisScanConfiguration",
        "ListCodeSecurityScanConfigurations" => "AWS::InspectorV2::CodeSecurityScanConfiguration",
        "ListCodeSecurityIntegrations" => "AWS::InspectorV2::CodeSecurityIntegration",
    },
    "interconnect" => {
        "ListConnections" => "AWS::Interconnect::Connection",
    },
    "internetmonitor" => {
        "ListMonitors" => "AWS::InternetMonitor::Monitor",
        "GetMonitor" => "AWS::InternetMonitor::Monitor",
    },
    "invoicing" => {
        "ListInvoiceUnits" => "AWS::Invoicing::InvoiceUnit",
    },
    "iot" => {
        "ListThingGroups" => "AWS::IoT::ThingGroup",
        "ListThingTypes" => "AWS::IoT::ThingType",
    },
];
