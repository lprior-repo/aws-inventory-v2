use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreateBatchInferenceJob, CreateBatchSegmentJob, CreateCampaign, CreateDataDeletionJob,
        CreateDataset, CreateDatasetExportJob, CreateDatasetGroup, CreateDatasetImportJob,
        CreateEventTracker, CreateFilter, CreateMetricAttribution, CreateRecommender, CreateSchema,
        CreateSolution, CreateSolutionVersion, DeleteCampaign, DeleteDataset, DeleteDatasetGroup,
        DeleteEventTracker, DeleteFilter, DeleteMetricAttribution, DeleteRecommender, DeleteSchema,
        DeleteSolution, StartRecommender, StopRecommender, StopSolutionVersionCreation, TagResource,
        UntagResource, UpdateCampaign, UpdateDataset, UpdateMetricAttribution, UpdateRecommender,
        UpdateSolution,
    ],
    context("algorithmArn") => [DescribeAlgorithm],
    context("batchInferenceJobArn") => [DescribeBatchInferenceJob],
    context("batchSegmentJobArn") => [DescribeBatchSegmentJob],
    context("campaignArn") => [DescribeCampaign],
    context("dataDeletionJobArn") => [DescribeDataDeletionJob],
    context("datasetArn") => [DescribeDataset],
    context("datasetExportJobArn") => [DescribeDatasetExportJob],
    context("datasetGroupArn") => [DescribeDatasetGroup],
    context("datasetImportJobArn") => [DescribeDatasetImportJob],
    context("eventTrackerArn") => [DescribeEventTracker],
    context("featureTransformationArn") => [DescribeFeatureTransformation],
    context("filterArn") => [DescribeFilter],
    context("metricAttributionArn") => [DescribeMetricAttribution],
    context("recipeArn") => [DescribeRecipe],
    context("recommenderArn") => [DescribeRecommender],
    deny(DenyReason::Content) => [DescribeSchema],
    context("solutionArn") => [DescribeSolution],
    context("solutionVersionArn") => [DescribeSolutionVersion, GetSolutionMetrics],
    summary => [
        ListBatchInferenceJobs, ListBatchSegmentJobs, ListDataDeletionJobs, ListDatasetExportJobs,
        ListDatasetImportJobs, ListMetricAttributionMetrics, ListRecipes,
    ],
    context("resourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListCampaigns", "campaigns", Id::Arn("campaignArn"), LowerNext,
        &["campaignArn", "name", "status"]),
    inventory!(Region "ListDatasetGroups", "datasetGroups", Id::Arn("datasetGroupArn"), LowerNext,
        &["datasetGroupArn", "name", "status"]),
    Resource {
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        ..inventory!(Region "ListDatasets", "datasets", Id::Arn("datasetArn"), LowerNext,
            &["datasetArn", "name", "datasetType", "status"])
    },
    Resource {
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        ..inventory!(Region "ListEventTrackers", "eventTrackers", Id::Arn("eventTrackerArn"), LowerNext,
            &["eventTrackerArn", "name", "status"])
    },
    Resource {
        bindings: &[("datasetGroupArn", "ListDatasetGroups", "datasetGroupArn")],
        ..inventory!(Region "ListFilters", "Filters", Id::Arn("filterArn"), LowerNext,
            &["filterArn", "name", "datasetGroupArn", "status"])
    },
    inventory!(Region "ListRecommenders", "recommenders", Id::Arn("recommenderArn"), LowerNext,
        &["recommenderArn", "name", "datasetGroupArn", "recipeArn", "status"]),
    inventory!(Region "ListSchemas", "schemas", Id::Arn("schemaArn"), LowerNext,
        &["schemaArn", "name"]),
    inventory!(Region "ListSolutions", "solutions", Id::Arn("solutionArn"), LowerNext,
        &["solutionArn", "name", "status", "recipeArn"]),
    inventory!(Region "ListSolutionVersions", "solutionVersions", Id::Arn("solutionVersionArn"), LowerNext,
        &["solutionVersionArn", "status", "trainingMode", "trainingType"]),
    inventory!(Region "ListMetricAttributions", "metricAttributions", Id::Arn("metricAttributionArn"), LowerNext,
        &["metricAttributionArn", "name", "status"]),
];

define_overlay!("personalize", GROUPS, RESOURCES);
