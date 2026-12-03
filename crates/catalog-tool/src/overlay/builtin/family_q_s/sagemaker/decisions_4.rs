use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetSagemakerServicecatalogPortfolioStatus",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Status. Pinned request/ownership contract: Gets the status of Service Catalog in SageMaker. Service Catalog is used to create SageMaker projects.",
        ),
        (
            "ListMonitoringAlertHistory",
            "Returns alert history observations rather than independently identified configuration resources; event identity needs a documented schedule/alert/timestamp compound contract.",
        ),
        (
            "ListMonitoringExecutions",
            "Summary identity depends on schedule name and execution ScheduledTime; ProcessingJobArn is absent before a job starts. Requires an explicit timestamp-stable execution identity rather than treating an optional processing job ARN as universal.",
        ),
        (
            "ListPipelineExecutionSteps",
            "Requires a PipelineExecutionArn selector semantically even though optional in the pinned input. Returns execution step metadata, not complete pipeline root inventory.",
        ),
        (
            "ListPipelineVersions",
            "Required PipelineName would bind to ListPipelines.PipelineName, which is optional in PipelineSummary; no guaranteed parent binding exists.",
        ),
        (
            "ListTags",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Returns the tags for the specified SageMaker resource.",
        ),
        (
            "QueryLineage",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Vertices, Edges, NextToken. Pinned request/ownership contract: Use this action to inspect your lineage and discover relationships between entities. For more information, see Querying Lineage Entities in the Amazon SageMaker Developer Guide .",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "DetachClusterNodeVolume",
                "DisableSagemakerServicecatalogPortfolio",
                "DisassociateTrialComponent",
                "EnableSagemakerServicecatalogPortfolio",
                "GetScalingConfigurationRecommendation",
                "ImportHubContent",
                "PutModelPackageGroupPolicy",
                "RegisterDevices",
            ],
        ),
        (DenyReason::Secret, &["ListAppImageConfigs"]),
        (
            DenyReason::ReferenceData,
            &[
                "ListLineageGroups",
                "ListModelMetadata",
                "ListSubscribedWorkteams",
            ],
        ),
    ],
};
