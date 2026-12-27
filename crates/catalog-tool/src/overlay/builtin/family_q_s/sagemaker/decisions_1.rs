service_decisions! {
    defer {}
    deny {
        Mutating => [
            CreateModelCardExportJob, CreateModelExplainabilityJobDefinition, CreateModelPackage,
            CreateModelPackageGroup, CreateModelQualityJobDefinition, CreateMonitoringSchedule,
            CreateNotebookInstance, CreateNotebookInstanceLifecycleConfig, CreateOptimizationJob,
            CreatePartnerApp, CreatePartnerAppPresignedUrl, CreatePipeline,
            CreatePresignedDomainUrl, CreatePresignedMlflowAppUrl,
            CreatePresignedMlflowTrackingServerUrl, CreatePresignedNotebookInstanceUrl,
            CreateProcessingJob, CreateProject, CreateSpace, CreateStudioLifecycleConfig,
            CreateTrainingJob, CreateTrainingPlan, CreateTrainingSession, CreateTransformJob,
            CreateTrial, CreateTrialComponent, CreateUserProfile, CreateWorkforce, CreateWorkteam,
            DeleteAIBenchmarkJob, DeleteAIRecommendationJob, DeleteAIWorkloadConfig, DeleteAction,
            DeleteAlgorithm, DeleteApp, DeleteAppImageConfig, DeleteArtifact, DeleteAssociation,
            DeleteCluster, DeleteClusterExtension, DeleteClusterSchedulerConfig,
            DeleteCodeRepository, DeleteCompilationJob, DeleteComputeQuota, DeleteContext,
            DeleteDataQualityJobDefinition, DeleteDeviceFleet, DeleteDomain,
            DeleteEdgeDeploymentPlan, DeleteEdgeDeploymentStage, DeleteEndpoint,
            DeleteEndpointConfig, DeleteExperiment, DeleteFeatureGroup, DeleteFlowDefinition,
        ],
    }
}
