use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "sagemaker" => {
        "ListDataQualityJobDefinitions" => "AWS::SageMaker::DataQualityJobDefinition",
        "ListDevices" => "AWS::SageMaker::Device",
        "ListEdgeDeploymentPlans" => "AWS::ApiOnly::SageMakerEdgeDeploymentPlan",
        "ListEdgePackagingJobs" => "AWS::ApiOnly::SageMakerEdgePackagingJob",
        "ListFlowDefinitions" => "AWS::ApiOnly::SageMakerFlowDefinition",
        "ListHubs" => "AWS::ApiOnly::SageMakerHub",
        "ListHumanTaskUis" => "AWS::ApiOnly::SageMakerHumanTaskUi",
        "ListHyperParameterTuningJobs" => "AWS::ApiOnly::SageMakerHyperParameterTuningJob",
        "ListInferenceExperiments" => "AWS::SageMaker::InferenceExperiment",
        "ListLabelingJobs" => "AWS::ApiOnly::SageMakerLabelingJob",
        "ListModelBiasJobDefinitions" => "AWS::SageMaker::ModelBiasJobDefinition",
        "ListModelCards" => "AWS::SageMaker::ModelCard",
        "ListModelExplainabilityJobDefinitions" => "AWS::SageMaker::ModelExplainabilityJobDefinition",
        "ListModelPackages" => "AWS::SageMaker::ModelPackage",
        "ListModelQualityJobDefinitions" => "AWS::SageMaker::ModelQualityJobDefinition",
        "ListMonitoringSchedules" => "AWS::SageMaker::MonitoringSchedule",
        "ListOptimizationJobs" => "AWS::ApiOnly::SageMakerOptimizationJob",
        "ListPartnerApps" => "AWS::SageMaker::PartnerApp",
        "ListProcessingJobs" => "AWS::ApiOnly::SageMakerProcessingJob",
        "ListProjects" => "AWS::SageMaker::Project",
        "ListCapacityReservations" => "AWS::ApiOnly::SageMakerCapacityReservation",
        "ListGlobalInferenceGateways" => "AWS::ApiOnly::SageMakerGlobalInferenceGateway",
        "ListInferenceRouters" => "AWS::ApiOnly::SageMakerInferenceRouter",
        "ListClusterNodes" => "AWS::ApiOnly::SageMakerClusterNode",
        "ListModelCardVersions" => "AWS::ApiOnly::SageMakerModelCardVersion",
        "ListInferenceGateways" => "AWS::ApiOnly::SageMakerGlobalInferenceGatewayMember",
    },
];
