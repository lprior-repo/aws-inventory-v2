use crate::kind_map::ApiOnlyMapping;

pub(super) const ENTRIES: &[ApiOnlyMapping<'static>] = &[
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerHumanTaskUi",
        reason: "Distinct API-managed SageMakerHumanTaskUi resource identified by @HumanTaskUiArn in sagemaker ListHumanTaskUis HumanTaskUiSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerHyperParameterTuningJob",
        reason: "Distinct API-managed SageMakerHyperParameterTuningJob resource identified by @HyperParameterTuningJobArn in sagemaker ListHyperParameterTuningJobs HyperParameterTuningJobSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerInferenceRecommendationJob",
        reason: "Distinct API-managed SageMakerInferenceRecommendationJob resource identified by @JobArn in sagemaker ListInferenceRecommendationsJobs InferenceRecommendationsJobs. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerLabelingJob",
        reason: "Distinct API-managed SageMakerLabelingJob resource identified by @LabelingJobArn in sagemaker ListLabelingJobs LabelingJobSummaryList. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerLineageAction",
        reason: "Distinct API-managed SageMakerLineageAction resource identified by @ActionArn in sagemaker ListActions ActionSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerLineageArtifact",
        reason: "Distinct API-managed SageMakerLineageArtifact resource identified by @ArtifactArn in sagemaker ListArtifacts ArtifactSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerLineageAssociation",
        reason: "Distinct API-managed SageMakerLineageAssociation resource identified by SourceArn,DestinationArn,AssociationType in sagemaker ListAssociations AssociationSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerLineageContext",
        reason: "Distinct API-managed SageMakerLineageContext resource identified by @ContextArn in sagemaker ListContexts ContextSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerMlflowApp",
        reason: "Distinct API-managed SageMakerMlflowApp resource identified by @Arn in sagemaker ListMlflowApps Summaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerOptimizationJob",
        reason: "Distinct API-managed SageMakerOptimizationJob resource identified by @OptimizationJobArn in sagemaker ListOptimizationJobs OptimizationJobSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerProcessingJob",
        reason: "Distinct API-managed SageMakerProcessingJob resource identified by @ProcessingJobArn in sagemaker ListProcessingJobs ProcessingJobSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerResourceCatalog",
        reason: "Distinct API-managed SageMakerResourceCatalog resource identified by @ResourceCatalogArn in sagemaker ListResourceCatalogs ResourceCatalogs. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerTrainingJob",
        reason: "Distinct API-managed SageMakerTrainingJob resource identified by @TrainingJobArn in sagemaker ListTrainingJobs TrainingJobSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerTrainingPlan",
        reason: "Distinct API-managed SageMakerTrainingPlan resource identified by @TrainingPlanArn in sagemaker ListTrainingPlans TrainingPlanSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerTrainingPlanExtension",
        reason: "Distinct API-managed SageMakerTrainingPlanExtension resource enumerated by sagemaker DescribeTrainingPlanExtensionHistory. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerAlias",
        reason: "Distinct API-managed SageMakerAlias resource enumerated by sagemaker ListAliases. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerApp",
        reason: "Distinct API-managed SageMakerApp resource enumerated by sagemaker ListApps. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerAutoMLCandidate",
        reason: "Distinct API-managed SageMakerAutoMLCandidate resource enumerated by sagemaker ListCandidatesForAutoMLJob. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerClusterEvent",
        reason: "Distinct API-managed SageMakerClusterEvent resource enumerated by sagemaker ListClusterEvents. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerClusterExtension",
        reason: "Distinct API-managed SageMakerClusterExtension resource enumerated by sagemaker ListClusterExtensions. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerTrainingSession",
        reason: "Distinct API-managed SageMakerTrainingSession resource identified by @TrainingSessionArn in sagemaker ListTrainingSessions TrainingSessionSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerTransformJob",
        reason: "Distinct API-managed SageMakerTransformJob resource identified by @TransformJobArn in sagemaker ListTransformJobs TransformJobSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerTrial",
        reason: "Distinct API-managed SageMakerTrial resource identified by @TrialArn in sagemaker ListTrials TrialSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerTrialComponent",
        reason: "Distinct API-managed SageMakerTrialComponent resource identified by @TrialComponentArn in sagemaker ListTrialComponents TrialComponentSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerVectorEnrichmentJob",
        reason: "Distinct API-managed SageMakerVectorEnrichmentJob resource identified by @Arn in sagemaker-geospatial ListVectorEnrichmentJobs VectorEnrichmentJobSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SAPComponent",
        reason: "Distinct API-managed SAPComponent resource identified by @Arn in ssm-sap ListComponents Components. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerCapacityReservation",
        reason: "Distinct API-managed SageMakerCapacityReservation resource identified by @SMCapacityReservationArn in sagemaker ListCapacityReservations CapacityReservationSummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerGlobalInferenceGateway",
        reason: "Distinct API-managed SageMakerGlobalInferenceGateway resource identified by @Arn in sagemaker ListGlobalInferenceGateways GlobalInferenceGatewaySummaries. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerInferenceRouter",
        reason: "Distinct API-managed SageMakerInferenceRouter resource identified by @InferenceRouterArn in sagemaker ListInferenceRouters InferenceRouters. It is not the containing service, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerClusterNode",
        reason: "Distinct API-managed SageMakerClusterNode resource identified by ClusterName plus InstanceId in sagemaker ListClusterNodes ClusterNodeSummaries. It is not the containing cluster, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerModelCardVersion",
        reason: "Distinct API-managed SageMakerModelCardVersion resource identified by ModelCardName plus ModelCardVersion in sagemaker ListModelCardVersions ModelCardVersionSummaryList. It is not the containing model card, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
    ApiOnlyMapping {
        kind: "AWS::ApiOnly::SageMakerGlobalInferenceGatewayMember",
        reason: "Distinct API-managed SageMakerGlobalInferenceGatewayMember resource identified by ClusterArn, Namespace and Name in sagemaker ListInferenceGateways InferenceGatewaySummaries under one global inference gateway. It is not the containing global gateway, parent resource or operation execution itself; preserve this explicit resource identity rather than inventing a CFN resource type.",
    },
];
