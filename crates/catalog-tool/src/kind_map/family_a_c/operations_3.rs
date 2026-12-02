use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "appfabric" => {
        "ListIngestions" => "AWS::AppFabric::Ingestion",
    },
    "appflow" => {
        "DescribeConnectorProfiles" => "AWS::AppFlow::ConnectorProfile",
        "DescribeFlow" => "AWS::AppFlow::Flow",
        "ListConnectors" => "AWS::AppFlow::Connector",
        "ListFlows" => "AWS::AppFlow::Flow",
    },
    "appintegrations" => {
        "GetApplication" => "AWS::AppIntegrations::Application",
        "GetEventIntegration" => "AWS::AppIntegrations::EventIntegration",
        "ListApplicationAssociations" => "AWS::ApiOnly::AppIntegrationsApplicationAssociation",
        "ListApplications" => "AWS::AppIntegrations::Application",
        "ListDataIntegrationAssociations" => "AWS::ApiOnly::AppIntegrationsDataIntegrationAssociation",
        "ListDataIntegrations" => "AWS::AppIntegrations::DataIntegration",
        "ListEventIntegrationAssociations" => "AWS::ApiOnly::AppIntegrationsEventIntegrationAssociation",
        "ListEventIntegrations" => "AWS::AppIntegrations::EventIntegration",
    },
    "application-discovery-service" => {
        "DescribeAgents" => "AWS::ApiOnly::DiscoveryAgent",
        "DescribeContinuousExports" => "AWS::ApiOnly::DiscoveryContinuousExport",
    },
    "application-insights" => {
        "DescribeApplication" => "AWS::ApplicationInsights::Application",
        "ListApplications" => "AWS::ApplicationInsights::Application",
    },
    "application-signals" => {
        "GetServiceLevelObjective" => "AWS::ApplicationSignals::ServiceLevelObjective",
        "ListServiceLevelObjectives" => "AWS::ApplicationSignals::ServiceLevelObjective",
        "ListGroupingAttributeDefinitions" => "AWS::ApiOnly::ApplicationSignalsGroupingAttributeDefinition",
    },
    "applicationcostprofiler" => {
        "GetReportDefinition" => "AWS::ApiOnly::ApplicationCostProfilerReportDefinition",
    },
];
