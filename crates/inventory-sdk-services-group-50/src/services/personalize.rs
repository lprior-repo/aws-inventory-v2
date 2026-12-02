use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListCampaigns" | "list_campaigns" | "ListDatasetGroups" | "list_dataset_groups" | "ListDatasets" | "list_datasets" | "ListEventTrackers" | "list_event_trackers" | "ListFilters" | "list_filters" | "ListMetricAttributions" | "list_metric_attributions" | "ListRecommenders" | "list_recommenders" | "ListSchemas" | "list_schemas" | "ListSolutionVersions" | "list_solution_versions" | "ListSolutions" | "list_solutions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCampaigns" | "list_campaigns" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_campaigns::invoke(context, input)); future.await }
        "ListDatasetGroups" | "list_dataset_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dataset_groups::invoke(context, input)); future.await }
        "ListDatasets" | "list_datasets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_datasets::invoke(context, input)); future.await }
        "ListEventTrackers" | "list_event_trackers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_event_trackers::invoke(context, input)); future.await }
        "ListFilters" | "list_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_filters::invoke(context, input)); future.await }
        "ListMetricAttributions" | "list_metric_attributions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_metric_attributions::invoke(context, input)); future.await }
        "ListRecommenders" | "list_recommenders" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recommenders::invoke(context, input)); future.await }
        "ListSchemas" | "list_schemas" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schemas::invoke(context, input)); future.await }
        "ListSolutionVersions" | "list_solution_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_solution_versions::invoke(context, input)); future.await }
        "ListSolutions" | "list_solutions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_solutions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "personalize"))),
    }
}
