use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeAIBenchmarkJob",
            "Required selectors AIBenchmarkJobName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AIBenchmarkJobName, AIBenchmarkJobArn, AIBenchmarkJobStatus, FailureReason, BenchmarkTarget, OutputConfig, AIWorkloadConfigIdentifier, RoleArn, NetworkConfig, CreationTime, StartTime, EndTime, Tags. Pinned purpose: Returns details of an AI benchmark job, including its status, configuration, target endpoint, and timing information.",
        ),
        (
            "DescribeAIWorkloadConfig",
            "Required selectors AIWorkloadConfigName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AIWorkloadConfigName, AIWorkloadConfigArn, DatasetConfig, AIWorkloadConfigs, Tags, CreationTime. Pinned purpose: Returns details of an AI workload configuration, including the dataset configuration, benchmark tool settings, tags, and creation time.",
        ),
        (
            "DescribeAction",
            "Required selectors ActionName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ActionName, ActionArn, Source, ActionType, Description, Status, Properties, CreationTime, CreatedBy, LastModifiedTime, LastModifiedBy, MetadataProperties, LineageGroupArn. Pinned purpose: Describes an action.",
        ),
        (
            "DescribeAlgorithm",
            "Required selectors AlgorithmName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AlgorithmName, AlgorithmArn, AlgorithmDescription, CreationTime, TrainingSpecification, InferenceSpecification, ValidationSpecification, AlgorithmStatus, AlgorithmStatusDetails, ProductId, CertifyForMarketplace. Pinned purpose: Returns a description of the specified algorithm that is in your account.",
        ),
        (
            "DescribeApp",
            "Required selectors DomainId, AppType, AppName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AppArn, AppType, AppName, DomainId, UserProfileName, SpaceName, Status, EffectiveTrustedIdentityPropagationStatus, RecoveryMode, LastHealthCheckTimestamp, LastUserActivityTimestamp, CreationTime, FailureReason, ResourceSpec, BuiltInLifecycleConfigArn. Pinned purpose: Describes the app.",
        ),
        (
            "DescribeAppImageConfig",
            "Required selectors AppImageConfigName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AppImageConfigArn, AppImageConfigName, CreationTime, LastModifiedTime, KernelGatewayImageConfig, JupyterLabAppImageConfig, CodeEditorAppImageConfig. Pinned purpose: Describes an AppImageConfig.",
        ),
        (
            "DescribeArtifact",
            "Required selectors ArtifactArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ArtifactName, ArtifactArn, Source, ArtifactType, Properties, CreationTime, CreatedBy, LastModifiedTime, LastModifiedBy, MetadataProperties, LineageGroupArn. Pinned purpose: Describes an artifact.",
        ),
        (
            "DescribeAutoMLJob",
            "Required selectors AutoMLJobName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AutoMLJobName, AutoMLJobArn, InputDataConfig, OutputDataConfig, RoleArn, AutoMLJobObjective, ProblemType, AutoMLJobConfig, CreationTime, EndTime, LastModifiedTime, FailureReason, PartialFailureReasons, BestCandidate, AutoMLJobStatus, AutoMLJobSecondaryStatus, GenerateCandidateDefinitionsOnly, AutoMLJobArtifacts, ResolvedAttributes, ModelDeployConfig, ModelDeployResult. Pinned purpose: Returns information about an AutoML job created by calling CreateAutoMLJob . AutoML jobs created by calling CreateAutoMLJobV2 cannot be described by DescribeAutoMLJob .",
        ),
        (
            "DescribeAutoMLJobV2",
            "Required selectors AutoMLJobName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AutoMLJobName, AutoMLJobArn, AutoMLJobInputDataConfig, OutputDataConfig, RoleArn, AutoMLJobObjective, AutoMLProblemTypeConfig, AutoMLProblemTypeConfigName, CreationTime, EndTime, LastModifiedTime, FailureReason, PartialFailureReasons, BestCandidate, AutoMLJobStatus, AutoMLJobSecondaryStatus, AutoMLJobArtifacts, ResolvedAttributes, ModelDeployConfig, ModelDeployResult, DataSplitConfig, SecurityConfig, AutoMLComputeConfig. Pinned purpose: Returns information about an AutoML job created by calling CreateAutoMLJobV2 or CreateAutoMLJob .",
        ),
        (
            "DescribeCluster",
            "Required selectors ClusterName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ClusterArn, ClusterName, ClusterStatus, CreationTime, FailureMessage, InstanceGroups, RestrictedInstanceGroups, RestrictedInstanceGroupsConfig, VpcConfig, Orchestrator, TieredStorageConfig, NodeRecovery, NodeProvisioningMode, ClusterRole, AutoScaling. Pinned purpose: Retrieves information of a SageMaker HyperPod cluster.",
        ),
        (
            "DescribeClusterEvent",
            "Required selectors EventId, ClusterName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members EventDetails. Pinned purpose: Retrieves detailed information about a specific event for a given HyperPod cluster. This functionality is only supported when the NodeProvisioningMode is set to Continuous .",
        ),
        (
            "DescribeClusterExtension",
            "Required selectors ClusterArn, ExtensionArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ExtensionDetails, NodeSummary, Health. Pinned purpose: Retrieves information about an extension installed on a SageMaker HyperPod cluster. The information includes the extension's version, configuration, and status, and a summary of how many cluster nodes are running the current version and configuration",
        ),
        (
            "DescribeClusterNode",
            "Required selectors ClusterName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members NodeDetails. Pinned purpose: Retrieves information of a node (also called a instance interchangeably) of a SageMaker HyperPod cluster.",
        ),
        (
            "DescribeClusterOperation",
            "Required selectors ClusterName, OperationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members OperationId, ClusterArn, Type, Status, CreationTime, ScalingDetails, DeepHealthCheckDetails. Pinned purpose: Retrieves detailed information about a specific operation for a given HyperPod cluster, such as a scaling operation or a deep health check. Use the OperationId returned by the ListClusterOperations operation to identify the operation to describe.",
        ),
        (
            "DescribeClusterSchedulerConfig",
            "Required selectors ClusterSchedulerConfigId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ClusterSchedulerConfigArn, ClusterSchedulerConfigId, Name, ClusterSchedulerConfigVersion, Status, FailureReason, StatusDetails, ClusterArn, SchedulerConfig, Description, CreationTime, CreatedBy, LastModifiedTime, LastModifiedBy. Pinned purpose: Description of the cluster policy. This policy is used for task prioritization and fair-share allocation. This helps prioritize critical workloads and distributes idle compute across entities.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "DeleteHub",
                "DeleteHubContent",
                "DeleteHubContentReference",
                "DeleteHumanTaskUi",
                "DeleteHyperParameterTuningJob",
                "DeleteImage",
                "DeleteImageVersion",
                "DeleteInferenceComponent",
                "DeleteInferenceExperiment",
                "DeleteJob",
                "DeleteMlflowApp",
                "DeleteMlflowTrackingServer",
                "DeleteModel",
                "DeleteModelBiasJobDefinition",
                "DeleteModelCard",
                "DeleteModelExplainabilityJobDefinition",
                "DeleteModelPackage",
                "DeleteModelPackageGroup",
                "DeleteModelPackageGroupPolicy",
                "DeleteModelQualityJobDefinition",
                "DeleteMonitoringSchedule",
                "DeleteNotebookInstance",
                "DeleteNotebookInstanceLifecycleConfig",
                "DeleteOptimizationJob",
                "DeletePartnerApp",
                "DeletePipeline",
                "DeleteProcessingJob",
                "DeleteProject",
                "DeleteSpace",
                "DeleteStudioLifecycleConfig",
                "DeleteTags",
                "DeleteTrainingJob",
                "DeleteTrainingSession",
                "DeleteTrial",
                "DeleteTrialComponent",
                "DeleteUserProfile",
                "DeleteWorkforce",
                "DeleteWorkteam",
                "DeregisterDevices",
            ],
        ),
        (DenyReason::Secret, &["DescribeAIRecommendationJob"]),
    ],
};
