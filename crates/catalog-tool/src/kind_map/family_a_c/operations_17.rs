use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "comprehend" => {
        "ListDominantLanguageDetectionJobs" => "AWS::ApiOnly::ComprehendDominantLanguageDetectionJob",
        "ListEndpoints" => "AWS::ApiOnly::ComprehendEndpoint",
        "ListEntitiesDetectionJobs" => "AWS::ApiOnly::ComprehendEntitiesDetectionJob",
        "ListEntityRecognizers" => "AWS::Comprehend::EntityRecognizer",
        "ListEventsDetectionJobs" => "AWS::ApiOnly::ComprehendEventsDetectionJob",
        "ListFlywheels" => "AWS::Comprehend::Flywheel",
        "ListKeyPhrasesDetectionJobs" => "AWS::ApiOnly::ComprehendKeyPhrasesDetectionJob",
        "ListPiiEntitiesDetectionJobs" => "AWS::ApiOnly::ComprehendPiiEntitiesDetectionJob",
        "ListSentimentDetectionJobs" => "AWS::ApiOnly::ComprehendSentimentDetectionJob",
        "ListTargetedSentimentDetectionJobs" => "AWS::ApiOnly::ComprehendTargetedSentimentDetectionJob",
        "ListTopicsDetectionJobs" => "AWS::ApiOnly::ComprehendTopicsDetectionJob",
    },
    "comprehendmedical" => {
        "ListEntitiesDetectionV2Jobs" => "AWS::ApiOnly::ComprehendMedicalEntitiesDetectionJob",
        "ListICD10CMInferenceJobs" => "AWS::ApiOnly::ComprehendMedicalICD10CMInferenceJob",
        "ListPHIDetectionJobs" => "AWS::ApiOnly::ComprehendMedicalPHIDetectionJob",
        "ListRxNormInferenceJobs" => "AWS::ApiOnly::ComprehendMedicalRxNormInferenceJob",
        "ListSNOMEDCTInferenceJobs" => "AWS::ApiOnly::ComprehendMedicalSNOMEDCTInferenceJob",
    },
    "compute-optimizer-automation" => {
        "ListAutomationEvents" => "AWS::ApiOnly::ComputeOptimizerAutomationAutomationEvent",
        "ListAutomationRules" => "AWS::ApiOnly::ComputeOptimizerAutomationAutomationRule",
    },
    "compute-optimizer" => {
        "DescribeRecommendationExportJobs" => "AWS::ApiOnly::ComputeOptimizerRecommendationExportJob",
    },
    "config-service" => {
        "DescribeAggregationAuthorizations" => "AWS::Config::AggregationAuthorization",
    },
];
