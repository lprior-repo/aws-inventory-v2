service_decisions! {
    defer {}
    deny {
        Mutating => [
            DeleteHub, DeleteHubContent, DeleteHubContentReference, DeleteHumanTaskUi,
            DeleteHyperParameterTuningJob, DeleteImage, DeleteImageVersion,
            DeleteInferenceComponent, DeleteInferenceExperiment, DeleteJob, DeleteMlflowApp,
            DeleteMlflowTrackingServer, DeleteModel, DeleteModelBiasJobDefinition, DeleteModelCard,
            DeleteModelExplainabilityJobDefinition, DeleteModelPackage, DeleteModelPackageGroup,
            DeleteModelPackageGroupPolicy, DeleteModelQualityJobDefinition,
            DeleteMonitoringSchedule, DeleteNotebookInstance, DeleteNotebookInstanceLifecycleConfig,
            DeleteOptimizationJob, DeletePartnerApp, DeletePipeline, DeleteProcessingJob,
            DeleteProject, DeleteSpace, DeleteStudioLifecycleConfig, DeleteTags, DeleteTrainingJob,
            DeleteTrainingSession, DeleteTrial, DeleteTrialComponent, DeleteUserProfile,
            DeleteWorkforce, DeleteWorkteam, DeregisterDevices,
        ],
        Secret => [DescribeAIRecommendationJob],
    }
}
