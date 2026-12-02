use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "elementalinference/op_list_dictionaries.rs"]
mod op_list_dictionaries;
#[path = "elementalinference/op_list_feeds.rs"]
mod op_list_feeds;
#[path = "elementalinference/op_list_functions.rs"]
mod op_list_functions;
#[path = "elementalinference/op_list_question_set_versions.rs"]
mod op_list_question_set_versions;
#[path = "elementalinference/op_list_question_sets.rs"]
mod op_list_question_sets;
#[path = "elementalinference/op_list_schedule_actions.rs"]
mod op_list_schedule_actions;

fn client(context: &Context) -> Result<aws_sdk_elementalinference::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elementalinference::Client>("aws_sdk_elementalinference", context.max_body_bytes(), || {
        let config = aws_sdk_elementalinference::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elementalinference::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListDictionaries" | "list_dictionaries" | "ListFeeds" | "list_feeds" | "ListFunctions" | "list_functions" | "ListQuestionSetVersions" | "list_question_set_versions" | "ListQuestionSets" | "list_question_sets" | "ListScheduleActions" | "list_schedule_actions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDictionaries" | "list_dictionaries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dictionaries::invoke(context, input)); future.await }
        "ListFeeds" | "list_feeds" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_feeds::invoke(context, input)); future.await }
        "ListFunctions" | "list_functions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_functions::invoke(context, input)); future.await }
        "ListQuestionSetVersions" | "list_question_set_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_question_set_versions::invoke(context, input)); future.await }
        "ListQuestionSets" | "list_question_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_question_sets::invoke(context, input)); future.await }
        "ListScheduleActions" | "list_schedule_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schedule_actions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elementalinference"))),
    }
}
