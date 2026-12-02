use crate::kind_map::OperationMapping;
use crate::kind_map::operation_rows::operation_rows;

pub(super) const ENTRIES: &[OperationMapping<'static>] = operation_rows![
    "sagemaker" => {
        "ListNotebookInstanceLifecycleConfigs" => "AWS::SageMaker::NotebookInstanceLifecycleConfig",
        "ListDomains" => "AWS::SageMaker::Domain",
        "ListUserProfiles" => "AWS::SageMaker::UserProfile",
        "ListSpaces" => "AWS::SageMaker::Space",
        "ListFeatureGroups" => "AWS::SageMaker::FeatureGroup",
        "ListModelPackageGroups" => "AWS::SageMaker::ModelPackageGroup",
        "ListPipelines" => "AWS::SageMaker::Pipeline",
        "ListExperiments" => "AWS::ApiOnly::SageMakerExperiment",
        "ListTrials" => "AWS::ApiOnly::SageMakerTrial",
        "ListImages" => "AWS::SageMaker::Image",
        "ListClusters" => "AWS::ApiOnly::SageMakerCluster",
        "ListDeviceFleets" => "AWS::SageMaker::DeviceFleet",
        "ListMlflowTrackingServers" => "AWS::SageMaker::MlflowTrackingServer",
        "ListMlflowApps" => "AWS::ApiOnly::SageMakerMlflowApp",
        "ListInferenceComponents" => "AWS::SageMaker::InferenceComponent",
        "ListAlgorithms" => "AWS::ApiOnly::SageMakerAlgorithm",
        "ListAutoMLJobs" => "AWS::ApiOnly::SageMakerAutoMLJob",
        "ListClusterSchedulerConfigs" => "AWS::SageMaker::ClusterSchedulerConfig",
        "ListCompilationJobs" => "AWS::ApiOnly::SageMakerCompilationJob",
        "ListComputeQuotas" => "AWS::SageMaker::ComputeQuota",
    },
];
