use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "qbusiness/op_get_retriever.rs"]
mod op_get_retriever;
#[path = "qbusiness/op_list_applications.rs"]
mod op_list_applications;
#[path = "qbusiness/op_list_data_sources.rs"]
mod op_list_data_sources;
#[path = "qbusiness/op_list_indices.rs"]
mod op_list_indices;
#[path = "qbusiness/op_list_plugins.rs"]
mod op_list_plugins;
#[path = "qbusiness/op_list_retrievers.rs"]
mod op_list_retrievers;
#[path = "qbusiness/op_list_web_experiences.rs"]
mod op_list_web_experiences;

fn client(context: &Context) -> Result<aws_sdk_qbusiness::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_qbusiness::Client>("aws_sdk_qbusiness", context.max_body_bytes(), || {
        let config = aws_sdk_qbusiness::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_qbusiness::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetRetriever" | "get_retriever" | "ListApplications" | "list_applications" | "ListDataSources" | "list_data_sources" | "ListIndices" | "list_indices" | "ListPlugins" | "list_plugins" | "ListRetrievers" | "list_retrievers" | "ListWebExperiences" | "list_web_experiences")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetRetriever" | "get_retriever" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_retriever::invoke(context, input)); future.await }
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListDataSources" | "list_data_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_sources::invoke(context, input)); future.await }
        "ListIndices" | "list_indices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_indices::invoke(context, input)); future.await }
        "ListPlugins" | "list_plugins" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_plugins::invoke(context, input)); future.await }
        "ListRetrievers" | "list_retrievers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_retrievers::invoke(context, input)); future.await }
        "ListWebExperiences" | "list_web_experiences" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_web_experiences::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "qbusiness"))),
    }
}
