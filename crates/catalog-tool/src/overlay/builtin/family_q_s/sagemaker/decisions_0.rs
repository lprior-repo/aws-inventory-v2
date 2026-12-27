service_decisions! {
    defer {}
    deny {
        Mutating => [
            AddAssociation, AddTags, AssociateTrialComponent, AttachClusterNodeNetworkInterface,
            AttachClusterNodeVolume, BatchAddClusterNodes, BatchDeleteClusterNodes,
            BatchRebootClusterNodes, CreateAIBenchmarkJob, CreateAIRecommendationJob,
            CreateAIWorkloadConfig, CreateAction, CreateAlgorithm, CreateApp, CreateAppImageConfig,
            CreateArtifact, CreateAutoMLJob, CreateAutoMLJobV2, CreateCluster,
            CreateClusterExtension, CreateClusterSchedulerConfig, CreateCodeRepository,
            CreateCompilationJob, CreateComputeQuota, CreateContext, CreateDataQualityJobDefinition,
            CreateDeviceFleet, CreateDomain, CreateEdgeDeploymentPlan, CreateEdgeDeploymentStage,
            CreateEdgePackagingJob, CreateEndpoint, CreateEndpointConfig, CreateExperiment,
            CreateFeatureGroup, CreateFlowDefinition, CreateHub, CreateHubContentPresignedUrls,
            CreateHubContentReference, CreateHumanTaskUi, CreateHyperParameterTuningJob,
            CreateImage, CreateImageVersion, CreateInferenceComponent, CreateInferenceExperiment,
            CreateInferenceRecommendationsJob, CreateJob, CreateLabelingJob, CreateMlflowApp,
            CreateMlflowTrackingServer, CreateModel, CreateModelBiasJobDefinition, CreateModelCard,
        ],
    }
}
