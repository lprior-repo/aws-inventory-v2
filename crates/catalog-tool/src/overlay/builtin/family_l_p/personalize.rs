use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateBatchInferenceJob,
            CreateBatchSegmentJob,
            CreateCampaign,
            CreateDataDeletionJob,
            CreateDataset,
            CreateDatasetExportJob,
            CreateDatasetGroup,
            CreateDatasetImportJob,
            CreateEventTracker,
            CreateFilter,
            CreateMetricAttribution,
            CreateRecommender,
            CreateSchema,
            CreateSolution,
            CreateSolutionVersion,
            DeleteCampaign,
            DeleteDataset,
            DeleteDatasetGroup,
            DeleteEventTracker,
            DeleteFilter,
            DeleteMetricAttribution,
            DeleteRecommender,
            DeleteSchema,
            DeleteSolution,
            StartRecommender,
            StopRecommender,
            StopSolutionVersionCreation,
            TagResource,
            UntagResource,
            UpdateCampaign,
            UpdateDataset,
            UpdateMetricAttribution,
            UpdateRecommender,
            UpdateSolution
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![DescribeAlgorithm], "algorithmArn"),
    Group::context(ops![DescribeBatchInferenceJob], "batchInferenceJobArn"),
    Group::context(ops![DescribeBatchSegmentJob], "batchSegmentJobArn"),
    Group::context(ops![DescribeCampaign], "campaignArn"),
    Group::context(ops![DescribeDataDeletionJob], "dataDeletionJobArn"),
    Group::context(ops![DescribeDataset], "datasetArn"),
    Group::context(ops![DescribeDatasetExportJob], "datasetExportJobArn"),
    Group::context(ops![DescribeDatasetGroup], "datasetGroupArn"),
    Group::context(ops![DescribeDatasetImportJob], "datasetImportJobArn"),
    Group::context(ops![DescribeEventTracker], "eventTrackerArn"),
    Group::context(
        ops![DescribeFeatureTransformation],
        "featureTransformationArn",
    ),
    Group::context(ops![DescribeFilter], "filterArn"),
    Group::context(ops![DescribeMetricAttribution], "metricAttributionArn"),
    Group::context(ops![DescribeRecipe], "recipeArn"),
    Group::context(ops![DescribeRecommender], "recommenderArn"),
    Group::deny(ops![DescribeSchema], DenyReason::Content),
    Group::context(ops![DescribeSolution], "solutionArn"),
    Group::context(
        ops![DescribeSolutionVersion, GetSolutionMetrics],
        "solutionVersionArn",
    ),
    Group::summary(ops![
        ListBatchInferenceJobs,
        ListBatchSegmentJobs,
        ListDataDeletionJobs,
        ListDatasetExportJobs,
        ListDatasetImportJobs,
        ListMetricAttributionMetrics,
        ListRecipes
    ]),
    Group::context(ops![ListTagsForResource], "resourceArn"),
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
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        ..Resource::regional_inventory(
            "ListDatasets",
            "datasets",
            Id::Arn("datasetArn"),
            Some(("nextToken", "nextToken")),
            &["datasetArn", "name", "datasetType", "status"],
            None,
        )
    },
    Resource {
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        ..Resource::regional_inventory(
            "ListEventTrackers",
            "eventTrackers",
            Id::Arn("eventTrackerArn"),
            Some(("nextToken", "nextToken")),
            &["eventTrackerArn", "name", "status"],
            None,
        )
    },
    Resource {
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        ..Resource::regional_inventory(
            "ListFilters",
            "Filters",
            Id::Arn("filterArn"),
            Some(("nextToken", "nextToken")),
            &["filterArn", "name", "datasetGroupArn", "status"],
            None,
        )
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

define_overlay!("personalize", GROUPS, RESOURCES);
