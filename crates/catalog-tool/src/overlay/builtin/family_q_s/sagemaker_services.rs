use super::construction::{Input, arn, correlated, key};

policies! {
    "sagemaker" {
        calls [
            arn("ListEndpoints", "Endpoints", "EndpointArn"),
            arn("ListEndpointConfigs", "EndpointConfigs", "EndpointConfigArn"),
            arn("ListModels", "Models", "ModelArn"),
            arn("ListNotebookInstances", "NotebookInstances", "NotebookInstanceArn"),
            arn("ListNotebookInstanceLifecycleConfigs", "NotebookInstanceLifecycleConfigs",
                "NotebookInstanceLifecycleConfigArn"),
            arn("ListDomains", "Domains", "DomainArn"),
            key("ListUserProfiles", "UserProfiles", &["DomainId", "UserProfileName"]),
            key("ListSpaces", "Spaces", &["DomainId", "SpaceName"]),
            arn("ListFeatureGroups", "FeatureGroupSummaries", "FeatureGroupArn"),
            arn("ListModelPackageGroups", "ModelPackageGroupSummaryList", "ModelPackageGroupArn")
                .query(&["ModelPackageGroupName"]),
            arn("ListPipelines", "PipelineSummaries", "PipelineArn"),
            arn("ListExperiments", "ExperimentSummaries", "ExperimentArn"),
            arn("ListTrials", "TrialSummaries", "TrialArn"),
            arn("ListImages", "Images", "ImageArn"),
            arn("ListClusters", "ClusterSummaries", "ClusterArn"),
            arn("ListMlflowTrackingServers", "TrackingServerSummaries", "TrackingServerArn"),
            arn("ListMlflowApps", "Summaries", "Arn"),
            arn("ListInferenceComponents", "InferenceComponents", "InferenceComponentArn"),
            arn("ListAlgorithms", "AlgorithmSummaryList", "AlgorithmArn"),
            arn("ListAutoMLJobs", "AutoMLJobSummaries", "AutoMLJobArn"),
            arn("ListClusterSchedulerConfigs", "ClusterSchedulerConfigSummaries",
                "ClusterSchedulerConfigArn"),
            arn("ListCompilationJobs", "CompilationJobSummaries", "CompilationJobArn"),
            arn("ListComputeQuotas", "ComputeQuotaSummaries", "ComputeQuotaArn"),
            arn("ListDataQualityJobDefinitions", "JobDefinitionSummaries",
                "MonitoringJobDefinitionArn"),
            arn("ListFlowDefinitions", "FlowDefinitionSummaries", "FlowDefinitionArn"),
            arn("ListHubs", "HubSummaries", "HubArn"),
            arn("ListHumanTaskUis", "HumanTaskUiSummaries", "HumanTaskUiArn"),
            arn("ListHyperParameterTuningJobs", "HyperParameterTuningJobSummaries",
                "HyperParameterTuningJobArn"),
            key("ListInferenceExperiments", "InferenceExperiments", &["Name"]),
            arn("ListLabelingJobs", "LabelingJobSummaryList", "LabelingJobArn"),
            arn("ListModelBiasJobDefinitions", "JobDefinitionSummaries",
                "MonitoringJobDefinitionArn"),
            arn("ListModelCards", "ModelCardSummaries", "ModelCardArn"),
            arn("ListModelExplainabilityJobDefinitions", "JobDefinitionSummaries",
                "MonitoringJobDefinitionArn"),
            arn("ListModelPackages", "ModelPackageSummaryList", "ModelPackageArn")
                .query(&["ModelPackageGroupName"]),
            arn("ListModelQualityJobDefinitions", "JobDefinitionSummaries",
                "MonitoringJobDefinitionArn"),
            arn("ListMonitoringSchedules", "MonitoringScheduleSummaries", "MonitoringScheduleArn"),
            correlated("ListModelCardVersions", "ModelCardVersionSummaryList", "ModelCardName",
                &["ModelCardVersion"])
                .input(&[Input::Parent("ModelCardName", "ListModelCards", "ModelCardName")]),
            arn("ListOptimizationJobs", "OptimizationJobSummaries", "OptimizationJobArn"),
            arn("ListPartnerApps", "Summaries", "Arn"),
            arn("ListProcessingJobs", "ProcessingJobSummaries", "ProcessingJobArn"),
            arn("ListProjects", "ProjectSummaryList", "ProjectArn"),
            arn("ListResourceCatalogs", "ResourceCatalogs", "ResourceCatalogArn"),
            arn("ListStudioLifecycleConfigs", "StudioLifecycleConfigs", "StudioLifecycleConfigArn"),
            arn("ListTrainingJobs", "TrainingJobSummaries", "TrainingJobArn"),
            arn("ListTrainingPlans", "TrainingPlanSummaries", "TrainingPlanArn"),
            arn("ListTrainingSessions", "TrainingSessionSummaries", "TrainingSessionArn"),
            arn("ListTransformJobs", "TransformJobSummaries", "TransformJobArn"),
            arn("ListCapacityReservations", "CapacityReservationSummaries",
                "SMCapacityReservationArn"),
            arn("ListGlobalInferenceGateways", "GlobalInferenceGatewaySummaries", "Arn"),
            arn("ListInferenceRouters", "InferenceRouters", "InferenceRouterArn"),
            correlated("ListInferenceGateways", "InferenceGatewaySummaries", "Identifier",
                &["ClusterArn", "Namespace", "Name"])
                .input(&[Input::Parent("Identifier", "ListGlobalInferenceGateways", "Arn")]),
            arn("ListTrialComponents", "TrialComponentSummaries", "TrialComponentArn"),
            arn("ListWorkforces", "Workforces", "WorkforceArn"),
            arn("ListWorkteams", "Workteams", "WorkteamArn"),
            arn("ListActions", "ActionSummaries", "ActionArn"),
            arn("ListArtifacts", "ArtifactSummaries", "ArtifactArn"),
            arn("ListContexts", "ContextSummaries", "ContextArn"),
            key("ListAssociations", "AssociationSummaries", &["SourceArn", "DestinationArn",
                "AssociationType"])
                .input(&[Input::AnyParent("SourceArn", &[
                    ("ListActions", "ActionArn"),
                    ("ListArtifacts", "ArtifactArn"),
                    ("ListContexts", "ContextArn"),
                    ("ListExperiments", "ExperimentArn"),
                    ("ListTrialComponents", "TrialComponentArn"),
                ])]),
            arn("ListAIBenchmarkJobs", "AIBenchmarkJobs", "AIBenchmarkJobArn"),
            arn("ListAIRecommendationJobs", "AIRecommendationJobs", "AIRecommendationJobArn"),
            arn("ListAIWorkloadConfigs", "AIWorkloadConfigs", "AIWorkloadConfigArn"),
            arn("ListCodeRepositories", "CodeRepositorySummaryList", "CodeRepositoryArn"),
            arn("ListInferenceRecommendationsJobs", "InferenceRecommendationsJobs", "JobArn"),
            key("ListApps", "Apps", &["DomainId", "AppType", "AppName"])
                .query(&["DomainId", "UserProfileName", "SpaceName"]),
            correlated("ListAliases", "SageMakerImageVersionAliases", "ImageName", &["$"])
                .input(&[Input::Parent("ImageName", "ListImages", "ImageName")]),
            correlated("ListCandidatesForAutoMLJob", "Candidates", "AutoMLJobName",
                &["CandidateName"])
                .input(&[Input::Parent("AutoMLJobName", "ListAutoMLJobs", "AutoMLJobName")]),
            key("ListClusterEvents", "Events", &["ClusterName", "EventId"])
                .input(&[Input::Parent("ClusterName", "ListClusters", "ClusterName")])
                .query(&["ClusterName"]),
            key("ListClusterExtensions", "Extensions", &["ExtensionArn"])
                .input(&[Input::Parent("ClusterArn", "ListClusters", "ClusterArn")]),
            correlated("DescribeTrainingPlanExtensionHistory", "TrainingPlanExtensions",
                "TrainingPlanArn", &["TrainingPlanExtensionOfferingId"])
                .input(&[Input::Parent("TrainingPlanArn", "ListTrainingPlans", "TrainingPlanArn")]),
            correlated("ListClusterNodes", "ClusterNodeSummaries", "ClusterName", &["InstanceId"])
                .input(&[Input::Parent("ClusterName", "ListClusters", "ClusterName")]),
        ];
        selectors [
            BatchDescribeModelPackage, BatchReplaceClusterNodes, DescribeAIBenchmarkJob,
            DescribeAIWorkloadConfig, DescribeAction, DescribeAlgorithm, DescribeApp,
            DescribeAppImageConfig, DescribeArtifact, DescribeAutoMLJob, DescribeAutoMLJobV2,
            DescribeCluster, DescribeClusterEvent, DescribeClusterExtension, DescribeClusterNode,
            DescribeClusterOperation, DescribeClusterSchedulerConfig, DescribeCodeRepository,
            DescribeCompilationJob, DescribeComputeQuota, DescribeContext,
            DescribeDataQualityJobDefinition, DescribeDevice, DescribeDeviceFleet, DescribeDomain,
            DescribeEdgeDeploymentPlan, DescribeEdgePackagingJob, DescribeExperiment,
            DescribeFeatureGroup, DescribeFeatureMetadata, DescribeFlowDefinition, DescribeHub,
            DescribeHubContent, DescribeHumanTaskUi, DescribeHyperParameterTuningJob, DescribeImage,
            DescribeImageVersion, DescribeInferenceComponent, DescribeInferenceExperiment,
            DescribeInferenceRecommendationsJob, DescribeJob, DescribeJobSchemaVersion,
            DescribeLabelingJob, DescribeLineageGroup, DescribeMlflowApp,
            DescribeMlflowTrackingServer, DescribeModel, DescribeModelBiasJobDefinition,
            DescribeModelCard, DescribeModelCardExportJob, DescribeModelExplainabilityJobDefinition,
            DescribeModelPackage, DescribeModelPackageGroup, DescribeModelQualityJobDefinition,
            DescribeMonitoringSchedule, DescribeNotebookInstance,
            DescribeNotebookInstanceLifecycleConfig, DescribeOptimizationJob, DescribePartnerApp,
            DescribePipeline, DescribePipelineDefinitionForExecution, DescribePipelineExecution,
            DescribeProcessingJob, DescribeProject, DescribeReservedCapacity, DescribeSpace,
            DescribeStudioLifecycleConfig, DescribeSubscribedWorkteam, DescribeTrainingJob,
            DescribeTrainingPlan, DescribeTrainingSession, DescribeTransformJob, DescribeTrial,
            DescribeTrialComponent, DescribeUserProfile, DescribeWorkforce, DescribeWorkteam,
            ExtendTrainingPlan, GetDeviceFleetReport, GetLineageGroupPolicy,
            GetModelPackageGroupPolicy, GetSearchSuggestions, ListClusterExtensionVersions,
            ListClusterOperations, ListHubContentVersions, ListHubContents,
            ListInferenceRecommendationsJobSteps, ListJobSchemaVersions, ListJobs,
            ListLabelingJobsForWorkteam, ListModelCardExportJobs, ListMonitoringAlerts,
            ListPipelineExecutions, ListPipelineParametersForExecution, ListStageDevices,
            ListTrainingJobsForHyperParameterTuningJob, ListUltraServersByReservedCapacity,
            RenderUiTemplate, RetryPipelineExecution, Search,
        ];
        rules {
            deny Mutating => [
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
            ];
            deny Secret => [DescribeAIRecommendationJob];
            defer DescribeEndpoint => "Required selectors EndpointName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members EndpointName, EndpointArn, EndpointConfigName, ProductionVariants, DataCaptureConfig, EndpointStatus, FailureReason, CreationTime, LastModifiedTime, LastDeploymentConfig, AsyncInferenceConfig, PendingDeploymentSummary, ExplainerConfig, ShadowProductionVariants, MetricsConfig. Pinned purpose: Returns the description of an endpoint.";
            defer DescribeEndpointConfig => "Required selectors EndpointConfigName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members EndpointConfigName, EndpointConfigArn, ProductionVariants, DataCaptureConfig, KmsKeyId, CreationTime, AsyncInferenceConfig, ExplainerConfig, ShadowProductionVariants, ExecutionRoleArn, VpcConfig, EnableNetworkIsolation, MetricsConfig. Pinned purpose: Returns the description of an endpoint configuration created using the CreateEndpointConfig API.";
            defer GetSagemakerServicecatalogPortfolioStatus => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Status. Pinned request/ownership contract: Gets the status of Service Catalog in SageMaker. Service Catalog is used to create SageMaker projects.";
            defer ListMonitoringAlertHistory => "Returns alert history observations rather than independently identified configuration resources; event identity needs a documented schedule/alert/timestamp compound contract.";
            defer ListMonitoringExecutions => "Summary identity depends on schedule name and execution ScheduledTime; ProcessingJobArn is absent before a job starts. Requires an explicit timestamp-stable execution identity rather than treating an optional processing job ARN as universal.";
            defer ListPipelineExecutionSteps => "Requires a PipelineExecutionArn selector semantically even though optional in the pinned input. Returns execution step metadata, not complete pipeline root inventory.";
            defer ListPipelineVersions => "Required PipelineName would bind to ListPipelines.PipelineName, which is optional in PipelineSummary; no guaranteed parent binding exists.";
            defer ListTags => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Returns the tags for the specified SageMaker resource.";
            defer QueryLineage => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Vertices, Edges, NextToken. Pinned request/ownership contract: Use this action to inspect your lineage and discover relationships between entities. For more information, see Querying Lineage Entities in the Amazon SageMaker Developer Guide .";
            deny Mutating => [
                DetachClusterNodeVolume, DisableSagemakerServicecatalogPortfolio,
                DisassociateTrialComponent, EnableSagemakerServicecatalogPortfolio,
                GetScalingConfigurationRecommendation, ImportHubContent, PutModelPackageGroupPolicy,
                RegisterDevices,
            ];
            deny Secret => [ListAppImageConfigs];
            deny ReferenceData => [ListLineageGroups, ListModelMetadata, ListSubscribedWorkteams];
            defer SearchTrainingPlanOfferings => "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members TrainingPlanOfferings, TrainingPlanExtensionOfferings. Pinned request/ownership contract: Searches for available training plan offerings based on specified criteria. Users search for available plan offerings based on their requirements (e.g., instance type, count, start time, duration). And then, they create a plan that best matches their needs using the ID of the plan offering they want to use. For more information about how to reserve GPU capacity for your SageMaker training jobs or SageMaker HyperPod clusters using Amazon SageMaker";
            deny Mutating => [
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
            ];
            defer ListDeviceFleets => "Amazon SageMaker Edge Manager reached end of life on April 26, 2024; its device fleet listing is retired, so the operation remains noncallable.";
            defer ListDevices => "Amazon SageMaker Edge Manager reached end of life on April 26, 2024; its device listing is retired, so the operation remains noncallable.";
            defer ListEdgeDeploymentPlans => "Amazon SageMaker Edge Manager reached end of life on April 26, 2024; its deployment plan listing is retired, so the operation remains noncallable.";
            defer ListEdgePackagingJobs => "Amazon SageMaker Edge Manager reached end of life on April 26, 2024; its packaging job listing is retired, so the operation remains noncallable.";
            defer DescribeCapacityReservation => "Requires a capacity-reservation ARN not emitted by a reviewed SageMaker inventory enumeration.";
            defer DescribeGlobalInferenceGateway => "Requires a gateway identifier not produced by a reviewed inventory binding.";
            defer DescribeInferenceRouter => "Requires an inference-router name not produced by a reviewed inventory binding.";
            defer DescribeResourceAssociations => "Requires a capacity-reservation ARN and returns association data without an approved complete resource identity.";
            defer GetCapacityReservationUsage => "Returns usage data for a capacity reservation without a reviewed inventory-owned ARN binding.";
            defer GetEndpointPolicy => "Requires a SageMaker endpoint identifier and returns policy content; no complete safe resource binding is reviewed.";
            deny Mutating => [
                UpdateImage, UpdateImageVersion, UpdateInferenceComponent,
                UpdateInferenceComponentRuntimeConfig, UpdateInferenceExperiment, UpdateMlflowApp,
                UpdateMlflowTrackingServer, UpdateModelCard, UpdateModelPackage, UpdateMonitoringAlert,
                UpdateMonitoringSchedule, UpdateNotebookInstance, UpdateNotebookInstanceLifecycleConfig,
                UpdatePartnerApp, UpdatePipeline, UpdatePipelineExecution, UpdatePipelineVersion,
                UpdateProject, UpdateSpace, UpdateTrainingJob, UpdateTrial, UpdateTrialComponent,
                UpdateUserProfile, UpdateWorkforce, UpdateWorkteam, AddInferenceGateway,
                CreateGlobalInferenceGateway, CreateInferenceRouter, DeleteEndpointPolicy,
                DeleteGlobalInferenceGateway, DeleteInferenceRouter, MoveClusterNodes,
                PutEndpointPolicy, RemoveInferenceGateway, UpdateGlobalInferenceGateway,
                UpdateInferenceRouter,
            ];
        }
    }

    "sagemaker-a2i-runtime" {
        rules {
            deny Mutating => [DeleteHumanLoop, StopHumanLoop];
            deny Content => [DescribeHumanLoop, ListHumanLoops];
            deny Paid => [StartHumanLoop];
        }
    }

    "sagemaker-edge" {
        selectors [GetDeployments, GetDeviceRegistration];
        rules {
            deny Mutating => [SendHeartbeat];
        }
    }

    "sagemaker-featurestore-runtime" {
        rules {
            deny Paid => [BatchGetRecord, GetRecord];
            deny Content => [BatchWriteRecord, ListRecords];
            deny Mutating => [DeleteRecord, PutRecord, UpdateRecord];
        }
    }

    "sagemaker-geospatial" {
        calls [
            arn("ListEarthObservationJobs", "EarthObservationJobSummaries", "Arn").tags("Tags"),
            arn("ListVectorEnrichmentJobs", "VectorEnrichmentJobSummaries", "Arn").tags("Tags"),
        ];
        selectors [
            GetEarthObservationJob, GetRasterDataCollection, GetTile, GetVectorEnrichmentJob,
            SearchRasterDataCollection,
        ];
        rules {
            defer ListTagsForResource => "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags attached to the resource.";
            deny Mutating => [
                DeleteEarthObservationJob, DeleteVectorEnrichmentJob, ExportEarthObservationJob,
                ExportVectorEnrichmentJob, StopEarthObservationJob, StopVectorEnrichmentJob,
                TagResource, UntagResource,
            ];
            deny ReferenceData => [ListRasterDataCollections];
            deny Paid => [StartEarthObservationJob, StartVectorEnrichmentJob];
        }
    }

    "sagemaker-metrics" {
        rules {
            defer BatchGetMetrics => "Required selectors MetricQueries are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members MetricQueryResults. Pinned purpose: Used to retrieve training metrics from SageMaker.";
            deny Mutating => [BatchPutMetrics];
        }
    }

    "sagemaker-runtime" {
        rules {
            deny Paid => [InvokeEndpoint, InvokeEndpointAsync, InvokeEndpointWithResponseStream];
        }
    }

    "sagemaker-runtime-http2" {
        rules {
            deny Paid => [InvokeEndpointWithBidirectionalStream];
        }
    }

    "sagemaker-gateway-runtime" {
        rules {
            deny Content => [
                InvokeGlobalInferenceGateway, InvokeGlobalInferenceGatewayWithResponseStream,
            ];
        }
    }

    "sagemaker-inference-router-runtime" {
        rules {
            deny Content => [InvokeInferenceRouter, InvokeInferenceRouterAsync];
        }
    }

    "sagemakerjobruntime" {
        rules {
            defer CompleteRollout => "Required selectors JobArn, TrajectoryId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Marks a rollout as complete, indicating that no further turns will be appended to the trajectory. After calling this operation, the trajectory is sealed and eligible for reward submission via the UpdateReward operation.";
            deny Mutating => [Sample, SampleWithResponseStream, UpdateReward];
        }
    }

    "sagemakertrainingsessionruntime" {
        selectors [
            GetSamplingOperationResult, GetTrainingOperationResult,
            SampleTrainingSessionWithResponseStream,
        ];
        rules {
            deny Mutating => [
                ExecuteSamplingOperation, ExecuteTrainingOperation, SampleTrainingSession,
            ];
        }
    }
}
