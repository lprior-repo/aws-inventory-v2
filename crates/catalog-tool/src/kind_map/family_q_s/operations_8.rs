use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "sagemaker" => {
        "ListResourceCatalogs" => "AWS::ApiOnly::SageMakerResourceCatalog",
        "ListStudioLifecycleConfigs" => "AWS::SageMaker::StudioLifecycleConfig",
        "ListTrainingJobs" => "AWS::ApiOnly::SageMakerTrainingJob",
        "ListTrainingPlans" => "AWS::ApiOnly::SageMakerTrainingPlan",
        "ListTrainingSessions" => "AWS::ApiOnly::SageMakerTrainingSession",
        "ListTransformJobs" => "AWS::ApiOnly::SageMakerTransformJob",
        "ListTrialComponents" => "AWS::ApiOnly::SageMakerTrialComponent",
        "ListWorkforces" => "AWS::SageMaker::Workforce",
        "ListWorkteams" => "AWS::SageMaker::Workteam",
        "ListActions" => "AWS::ApiOnly::SageMakerLineageAction",
        "ListArtifacts" => "AWS::ApiOnly::SageMakerLineageArtifact",
        "ListContexts" => "AWS::ApiOnly::SageMakerLineageContext",
        "ListAIBenchmarkJobs" => "AWS::ApiOnly::SageMakerAIBenchmarkJob",
        "ListAIRecommendationJobs" => "AWS::ApiOnly::SageMakerAIRecommendationJob",
        "ListAIWorkloadConfigs" => "AWS::ApiOnly::SageMakerAIWorkloadConfig",
        "ListAssociations" => "AWS::ApiOnly::SageMakerLineageAssociation",
        "ListCodeRepositories" => "AWS::SageMaker::CodeRepository",
        "ListInferenceRecommendationsJobs" => "AWS::ApiOnly::SageMakerInferenceRecommendationJob",
    },
    "sagemaker-geospatial" => {
        "ListEarthObservationJobs" => "AWS::ApiOnly::SageMakerEarthObservationJob",
        "ListVectorEnrichmentJobs" => "AWS::ApiOnly::SageMakerVectorEnrichmentJob",
    },
    "sagemaker" => {
        "DescribeTrainingPlanExtensionHistory" => "AWS::ApiOnly::SageMakerTrainingPlanExtension",
        "ListAliases" => "AWS::ApiOnly::SageMakerAlias",
        "ListApps" => "AWS::ApiOnly::SageMakerApp",
        "ListCandidatesForAutoMLJob" => "AWS::ApiOnly::SageMakerAutoMLCandidate",
        "ListClusterEvents" => "AWS::ApiOnly::SageMakerClusterEvent",
        "ListClusterExtensions" => "AWS::ApiOnly::SageMakerClusterExtension",
    },
];
