use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "sagemaker",
        "ListDataQualityJobDefinitions",
        "AWS::SageMaker::DataQualityJobDefinition",
    ),
    operation("sagemaker", "ListDevices", "AWS::SageMaker::Device"),
    operation(
        "sagemaker",
        "ListEdgeDeploymentPlans",
        "AWS::ApiOnly::SageMakerEdgeDeploymentPlan",
    ),
    operation(
        "sagemaker",
        "ListEdgePackagingJobs",
        "AWS::ApiOnly::SageMakerEdgePackagingJob",
    ),
    operation(
        "sagemaker",
        "ListFlowDefinitions",
        "AWS::ApiOnly::SageMakerFlowDefinition",
    ),
    operation("sagemaker", "ListHubs", "AWS::ApiOnly::SageMakerHub"),
    operation(
        "sagemaker",
        "ListHumanTaskUis",
        "AWS::ApiOnly::SageMakerHumanTaskUi",
    ),
    operation(
        "sagemaker",
        "ListHyperParameterTuningJobs",
        "AWS::ApiOnly::SageMakerHyperParameterTuningJob",
    ),
    operation(
        "sagemaker",
        "ListInferenceExperiments",
        "AWS::SageMaker::InferenceExperiment",
    ),
    operation(
        "sagemaker",
        "ListLabelingJobs",
        "AWS::ApiOnly::SageMakerLabelingJob",
    ),
    operation(
        "sagemaker",
        "ListModelBiasJobDefinitions",
        "AWS::SageMaker::ModelBiasJobDefinition",
    ),
    operation("sagemaker", "ListModelCards", "AWS::SageMaker::ModelCard"),
    operation(
        "sagemaker",
        "ListModelExplainabilityJobDefinitions",
        "AWS::SageMaker::ModelExplainabilityJobDefinition",
    ),
    operation(
        "sagemaker",
        "ListModelPackages",
        "AWS::SageMaker::ModelPackage",
    ),
    operation(
        "sagemaker",
        "ListModelQualityJobDefinitions",
        "AWS::SageMaker::ModelQualityJobDefinition",
    ),
    operation(
        "sagemaker",
        "ListMonitoringSchedules",
        "AWS::SageMaker::MonitoringSchedule",
    ),
    operation(
        "sagemaker",
        "ListOptimizationJobs",
        "AWS::ApiOnly::SageMakerOptimizationJob",
    ),
    operation("sagemaker", "ListPartnerApps", "AWS::SageMaker::PartnerApp"),
    operation(
        "sagemaker",
        "ListProcessingJobs",
        "AWS::ApiOnly::SageMakerProcessingJob",
    ),
    operation("sagemaker", "ListProjects", "AWS::SageMaker::Project"),
];
