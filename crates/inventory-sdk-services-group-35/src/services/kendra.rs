use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "kendra/op_list_access_control_configurations.rs"]
mod op_list_access_control_configurations;
#[path = "kendra/op_list_data_sources.rs"]
mod op_list_data_sources;
#[path = "kendra/op_list_experiences.rs"]
mod op_list_experiences;
#[path = "kendra/op_list_faqs.rs"]
mod op_list_faqs;
#[path = "kendra/op_list_featured_results_sets.rs"]
mod op_list_featured_results_sets;
#[path = "kendra/op_list_indices.rs"]
mod op_list_indices;
#[path = "kendra/op_list_query_suggestions_block_lists.rs"]
mod op_list_query_suggestions_block_lists;
#[path = "kendra/op_list_thesauri.rs"]
mod op_list_thesauri;

fn client(context: &Context) -> Result<aws_sdk_kendra::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kendra::Client>("aws_sdk_kendra", context.max_body_bytes(), || {
        let config = aws_sdk_kendra::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kendra::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAccessControlConfigurations" | "list_access_control_configurations" | "ListDataSources" | "list_data_sources" | "ListExperiences" | "list_experiences" | "ListFaqs" | "list_faqs" | "ListFeaturedResultsSets" | "list_featured_results_sets" | "ListIndices" | "list_indices" | "ListQuerySuggestionsBlockLists" | "list_query_suggestions_block_lists" | "ListThesauri" | "list_thesauri")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccessControlConfigurations" | "list_access_control_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_control_configurations::invoke(context, input)); future.await }
        "ListDataSources" | "list_data_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_sources::invoke(context, input)); future.await }
        "ListExperiences" | "list_experiences" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_experiences::invoke(context, input)); future.await }
        "ListFaqs" | "list_faqs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_faqs::invoke(context, input)); future.await }
        "ListFeaturedResultsSets" | "list_featured_results_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_featured_results_sets::invoke(context, input)); future.await }
        "ListIndices" | "list_indices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_indices::invoke(context, input)); future.await }
        "ListQuerySuggestionsBlockLists" | "list_query_suggestions_block_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_query_suggestions_block_lists::invoke(context, input)); future.await }
        "ListThesauri" | "list_thesauri" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_thesauri::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kendra"))),
    }
}
