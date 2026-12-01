use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateBatchInferenceJob",
            "CreateBatchSegmentJob",
            "CreateCampaign",
            "CreateDataDeletionJob",
            "CreateDataset",
            "CreateDatasetExportJob",
            "CreateDatasetGroup",
            "CreateDatasetImportJob",
            "CreateEventTracker",
            "CreateFilter",
            "CreateMetricAttribution",
            "CreateRecommender",
            "CreateSchema",
            "CreateSolution",
            "CreateSolutionVersion",
            "DeleteCampaign",
            "DeleteDataset",
            "DeleteDatasetGroup",
            "DeleteEventTracker",
            "DeleteFilter",
            "DeleteMetricAttribution",
            "DeleteRecommender",
            "DeleteSchema",
            "DeleteSolution",
            "StartRecommender",
            "StopRecommender",
            "StopSolutionVersionCreation",
            "TagResource",
            "UntagResource",
            "UpdateCampaign",
            "UpdateDataset",
            "UpdateMetricAttribution",
            "UpdateRecommender",
            "UpdateSolution",
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        &["DescribeAlgorithm"],
        "Expansion requires request context (algorithmArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeBatchInferenceJob"],
        "Expansion requires request context (batchInferenceJobArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeBatchSegmentJob"],
        "Expansion requires request context (batchSegmentJobArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeCampaign"],
        "Expansion requires request context (campaignArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeDataDeletionJob"],
        "Expansion requires request context (dataDeletionJobArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeDataset"],
        "Expansion requires request context (datasetArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeDatasetExportJob"],
        "Expansion requires request context (datasetExportJobArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeDatasetGroup"],
        "Expansion requires request context (datasetGroupArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeDatasetImportJob"],
        "Expansion requires request context (datasetImportJobArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeEventTracker"],
        "Expansion requires request context (eventTrackerArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeFeatureTransformation"],
        "Expansion requires request context (featureTransformationArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeFilter"],
        "Expansion requires request context (filterArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeMetricAttribution"],
        "Expansion requires request context (metricAttributionArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeRecipe"],
        "Expansion requires request context (recipeArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeRecommender"],
        "Expansion requires request context (recommenderArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::deny(&["DescribeSchema"], DenyReason::Content),
    Group::defer(
        &["DescribeSolution"],
        "Expansion requires request context (solutionArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["DescribeSolutionVersion", "GetSolutionMetrics"],
        "Expansion requires request context (solutionVersionArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &[
            "ListBatchInferenceJobs",
            "ListBatchSegmentJobs",
            "ListDataDeletionJobs",
            "ListDatasetExportJobs",
            "ListDatasetImportJobs",
            "ListMetricAttributionMetrics",
            "ListRecipes",
        ],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListCampaigns",
        "campaigns",
        Id::Arn("campaignArn"),
        Some(("nextToken", "nextToken")),
        &["campaignArn", "name", "status"],
        None,
    ),
    Resource::regional_inventory(
        "ListDatasetGroups",
        "datasetGroups",
        Id::Arn("datasetGroupArn"),
        Some(("nextToken", "nextToken")),
        &["datasetGroupArn", "name", "status"],
        None,
    ),
    Resource {
        operation: "ListDatasets",
        items: "datasets",
        id: Id::Arn("datasetArn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["datasetArn", "name", "datasetType", "status"],
        tags: None,
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        fixed: &[],
    },
    Resource {
        operation: "ListEventTrackers",
        items: "eventTrackers",
        id: Id::Arn("eventTrackerArn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["eventTrackerArn", "name", "status"],
        tags: None,
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        fixed: &[],
    },
    Resource {
        operation: "ListFilters",
        items: "Filters",
        id: Id::Arn("filterArn"),
        scope: Scope::Region,
        tokens: Some(("nextToken", "nextToken")),
        query: &["filterArn", "name", "datasetGroupArn", "status"],
        tags: None,
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        fixed: &[],
    },
    Resource::regional_inventory(
        "ListRecommenders",
        "recommenders",
        Id::Arn("recommenderArn"),
        Some(("nextToken", "nextToken")),
        &[
            "recommenderArn",
            "name",
            "datasetGroupArn",
            "recipeArn",
            "status",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListSchemas",
        "schemas",
        Id::Arn("schemaArn"),
        Some(("nextToken", "nextToken")),
        &["schemaArn", "name"],
        None,
    ),
    Resource::regional_inventory(
        "ListSolutions",
        "solutions",
        Id::Arn("solutionArn"),
        Some(("nextToken", "nextToken")),
        &["solutionArn", "name", "status", "recipeArn"],
        None,
    ),
    Resource::regional_inventory(
        "ListSolutionVersions",
        "solutionVersions",
        Id::Arn("solutionVersionArn"),
        Some(("nextToken", "nextToken")),
        &[
            "solutionVersionArn",
            "status",
            "trainingMode",
            "trainingType",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListMetricAttributions",
        "metricAttributions",
        Id::Arn("metricAttributionArn"),
        Some(("nextToken", "nextToken")),
        &["metricAttributionArn", "name", "status"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("personalize", GROUPS, RESOURCES)
}
