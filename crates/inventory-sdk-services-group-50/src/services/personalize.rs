use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "personalize/op_list_campaigns.rs"]
mod op_list_campaigns;
#[path = "personalize/op_list_dataset_groups.rs"]
mod op_list_dataset_groups;
#[path = "personalize/op_list_datasets.rs"]
mod op_list_datasets;
#[path = "personalize/op_list_event_trackers.rs"]
mod op_list_event_trackers;
#[path = "personalize/op_list_filters.rs"]
mod op_list_filters;
#[path = "personalize/op_list_metric_attributions.rs"]
mod op_list_metric_attributions;
#[path = "personalize/op_list_recommenders.rs"]
mod op_list_recommenders;
#[path = "personalize/op_list_schemas.rs"]
mod op_list_schemas;
#[path = "personalize/op_list_solution_versions.rs"]
mod op_list_solution_versions;
#[path = "personalize/op_list_solutions.rs"]
mod op_list_solutions;

fn client(context: &Context) -> Result<aws_sdk_personalize::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_personalize::Client>("aws_sdk_personalize", context.max_body_bytes(), || {
        let config = aws_sdk_personalize::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_personalize::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListCampaigns" | "list_campaigns" => true,
        "ListDatasetGroups" | "list_dataset_groups" => true,
        "ListDatasets" | "list_datasets" => true,
        "ListEventTrackers" | "list_event_trackers" => true,
        "ListFilters" | "list_filters" => true,
        "ListMetricAttributions" | "list_metric_attributions" => true,
        "ListRecommenders" | "list_recommenders" => true,
        "ListSchemas" | "list_schemas" => true,
        "ListSolutionVersions" | "list_solution_versions" => true,
        "ListSolutions" | "list_solutions" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCampaigns" | "list_campaigns" => op_list_campaigns::invoke(context, input).await,
        "ListDatasetGroups" | "list_dataset_groups" => op_list_dataset_groups::invoke(context, input).await,
        "ListDatasets" | "list_datasets" => op_list_datasets::invoke(context, input).await,
        "ListEventTrackers" | "list_event_trackers" => op_list_event_trackers::invoke(context, input).await,
        "ListFilters" | "list_filters" => op_list_filters::invoke(context, input).await,
        "ListMetricAttributions" | "list_metric_attributions" => op_list_metric_attributions::invoke(context, input).await,
        "ListRecommenders" | "list_recommenders" => op_list_recommenders::invoke(context, input).await,
        "ListSchemas" | "list_schemas" => op_list_schemas::invoke(context, input).await,
        "ListSolutionVersions" | "list_solution_versions" => op_list_solution_versions::invoke(context, input).await,
        "ListSolutions" | "list_solutions" => op_list_solutions::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "personalize"))),
    }
}
