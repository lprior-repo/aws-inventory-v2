service_decisions! {
    defer {
        SearchTrainingPlanOfferings => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members TrainingPlanOfferings, TrainingPlanExtensionOfferings. Pinned request/ownership contract: Searches for available training plan offerings based on specified criteria. Users search for available plan offerings based on their requirements (e.g., instance type, count, start time, duration). And then, they create a plan that best matches their needs using the ID of the plan offering they want to use. For more information about how to reserve GPU capacity for your SageMaker training jobs or SageMaker HyperPod clusters using Amazon SageMaker",
    }
    deny {
        Mutating => [
            SendPipelineExecutionStepFailure, SendPipelineExecutionStepSuccess,
            StartClusterHealthCheck, StartEdgeDeploymentStage, StartInferenceExperiment,
            StartMlflowTrackingServer, StartMonitoringSchedule, StartNotebookInstance,
            StartPipelineExecution, StartSession, StopAIBenchmarkJob, StopAIRecommendationJob,
            StopAutoMLJob, StopCompilationJob, StopEdgeDeploymentStage, StopEdgePackagingJob,
            StopHyperParameterTuningJob, StopInferenceExperiment, StopInferenceRecommendationsJob,
            StopJob, StopLabelingJob, StopMlflowTrackingServer, StopMonitoringSchedule,
            StopNotebookInstance, StopOptimizationJob, StopPipelineExecution, StopProcessingJob,
            StopTrainingJob, StopTrainingSession, StopTransformJob, UpdateAction,
            UpdateAppImageConfig, UpdateArtifact, UpdateCluster, UpdateClusterExtension,
            UpdateClusterSchedulerConfig, UpdateClusterSoftware, UpdateCodeRepository,
            UpdateComputeQuota, UpdateContext, UpdateDeviceFleet, UpdateDevices, UpdateDomain,
            UpdateEndpoint, UpdateEndpointWeightsAndCapacities, UpdateExperiment,
            UpdateFeatureGroup, UpdateFeatureMetadata, UpdateHub, UpdateHubContent,
            UpdateHubContentReference,
        ],
    }
}
