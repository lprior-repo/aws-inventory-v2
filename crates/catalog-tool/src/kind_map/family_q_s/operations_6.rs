use crate::kind_map::OperationMapping;
use crate::kind_map::source::operation;

pub(super) const ENTRIES: &[OperationMapping<'static>] = &[
    operation(
        "sagemaker",
        "ListNotebookInstanceLifecycleConfigs",
        "AWS::SageMaker::NotebookInstanceLifecycleConfig",
    ),
    operation("sagemaker", "ListDomains", "AWS::SageMaker::Domain"),
    operation(
        "sagemaker",
        "ListUserProfiles",
        "AWS::SageMaker::UserProfile",
    ),
    operation("sagemaker", "ListSpaces", "AWS::SageMaker::Space"),
    operation(
        "sagemaker",
        "ListFeatureGroups",
        "AWS::SageMaker::FeatureGroup",
    ),
    operation(
        "sagemaker",
        "ListModelPackageGroups",
        "AWS::SageMaker::ModelPackageGroup",
    ),
    operation("sagemaker", "ListPipelines", "AWS::SageMaker::Pipeline"),
    operation(
        "sagemaker",
        "ListExperiments",
        "AWS::ApiOnly::SageMakerExperiment",
    ),
    operation("sagemaker", "ListTrials", "AWS::ApiOnly::SageMakerTrial"),
    operation("sagemaker", "ListImages", "AWS::SageMaker::Image"),
    operation(
        "sagemaker",
        "ListClusters",
        "AWS::ApiOnly::SageMakerCluster",
    ),
    operation(
        "sagemaker",
        "ListDeviceFleets",
        "AWS::SageMaker::DeviceFleet",
    ),
    operation(
        "sagemaker",
        "ListMlflowTrackingServers",
        "AWS::SageMaker::MlflowTrackingServer",
    ),
    operation(
        "sagemaker",
        "ListMlflowApps",
        "AWS::ApiOnly::SageMakerMlflowApp",
    ),
    operation(
        "sagemaker",
        "ListInferenceComponents",
        "AWS::SageMaker::InferenceComponent",
    ),
    operation(
        "sagemaker",
        "ListAlgorithms",
        "AWS::ApiOnly::SageMakerAlgorithm",
    ),
    operation(
        "sagemaker",
        "ListAutoMLJobs",
        "AWS::ApiOnly::SageMakerAutoMLJob",
    ),
    operation(
        "sagemaker",
        "ListClusterSchedulerConfigs",
        "AWS::SageMaker::ClusterSchedulerConfig",
    ),
    operation(
        "sagemaker",
        "ListCompilationJobs",
        "AWS::ApiOnly::SageMakerCompilationJob",
    ),
    operation(
        "sagemaker",
        "ListComputeQuotas",
        "AWS::SageMaker::ComputeQuota",
    ),
];
