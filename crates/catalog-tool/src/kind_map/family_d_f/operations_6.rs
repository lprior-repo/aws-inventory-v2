use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "eventbridgev2" => {
        "ListEventBuses" => "AWS::ApiOnly::EventBridgeV2EventBus",
        "DescribeEventBus" => "AWS::ApiOnly::EventBridgeV2EventBus",
        "ListEventSources" => "AWS::ApiOnly::EventBridgeV2EventSource",
        "DescribeEventSource" => "AWS::ApiOnly::EventBridgeV2EventSource",
        "ListSubscribers" => "AWS::ApiOnly::EventBridgeV2Subscriber",
        "DescribeSubscriber" => "AWS::ApiOnly::EventBridgeV2Subscriber",
    },
    "evs" => {
        "ListEnvironments" => "AWS::EVS::Environment",
    },
    "fis" => {
        "ListExperimentTemplates" => "AWS::FIS::ExperimentTemplate",
        "ListExperiments" => "AWS::ApiOnly::FISExperiment",
    },
    "fms" => {
        "ListPolicies" => "AWS::FMS::Policy",
        "ListResourceSets" => "AWS::FMS::ResourceSet",
    },
    "forecast" => {
        "ListDatasetGroups" => "AWS::Forecast::DatasetGroup",
        "ListDatasetImportJobs" => "AWS::ApiOnly::ForecastDatasetImportJob",
        "ListDatasets" => "AWS::Forecast::Dataset",
        "ListExplainabilities" => "AWS::ApiOnly::ForecastExplainability",
        "ListExplainabilityExports" => "AWS::ApiOnly::ForecastExplainabilityExport",
        "ListForecastExportJobs" => "AWS::ApiOnly::ForecastForecastExportJob",
        "ListForecasts" => "AWS::ApiOnly::ForecastForecast",
        "ListMonitors" => "AWS::ApiOnly::ForecastMonitor",
        "ListPredictorBacktestExportJobs" => "AWS::ApiOnly::ForecastPredictorBacktestExportJob",
        "ListPredictors" => "AWS::ApiOnly::ForecastPredictor",
        "ListWhatIfAnalyses" => "AWS::ApiOnly::ForecastWhatIfAnalysis",
        "ListWhatIfForecastExports" => "AWS::ApiOnly::ForecastWhatIfForecastExport",
    },
    "eventbridge" => {
        "DescribeEventBus" => "AWS::ApiOnly::EventBridgeEventBus",
        "DescribeEventSource" => "AWS::ApiOnly::EventBridgeEventSource",
        "DescribeRule" => "AWS::ApiOnly::EventBridgeEventRule",
        "DescribeEndpoint" => "AWS::ApiOnly::EventBridgeEndpoint",
    },
    "eventbridgev2" => {
        "ListResourcePolicies" => "AWS::ApiOnly::EventBridgeV2ResourcePolicy",
    },
    "evs" => {
        "ListVmEntitlements" => "AWS::ApiOnly::EVSVmEntitlement",
    },
];
