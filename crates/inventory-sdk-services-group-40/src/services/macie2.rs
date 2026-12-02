use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "macie2/op_list_allow_lists.rs"]
mod op_list_allow_lists;
#[path = "macie2/op_list_classification_jobs.rs"]
mod op_list_classification_jobs;
#[path = "macie2/op_list_classification_scopes.rs"]
mod op_list_classification_scopes;
#[path = "macie2/op_list_custom_data_identifiers.rs"]
mod op_list_custom_data_identifiers;
#[path = "macie2/op_list_findings_filters.rs"]
mod op_list_findings_filters;
#[path = "macie2/op_list_members.rs"]
mod op_list_members;
#[path = "macie2/op_list_sensitivity_inspection_templates.rs"]
mod op_list_sensitivity_inspection_templates;

fn client(context: &Context) -> Result<aws_sdk_macie2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_macie2::Client>("aws_sdk_macie2", context.max_body_bytes(), || {
        let config = aws_sdk_macie2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_macie2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAllowLists" | "list_allow_lists" | "ListClassificationJobs" | "list_classification_jobs" | "ListClassificationScopes" | "list_classification_scopes" | "ListCustomDataIdentifiers" | "list_custom_data_identifiers" | "ListFindingsFilters" | "list_findings_filters" | "ListMembers" | "list_members" | "ListSensitivityInspectionTemplates" | "list_sensitivity_inspection_templates")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAllowLists" | "list_allow_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_allow_lists::invoke(context, input)); future.await }
        "ListClassificationJobs" | "list_classification_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_classification_jobs::invoke(context, input)); future.await }
        "ListClassificationScopes" | "list_classification_scopes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_classification_scopes::invoke(context, input)); future.await }
        "ListCustomDataIdentifiers" | "list_custom_data_identifiers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_data_identifiers::invoke(context, input)); future.await }
        "ListFindingsFilters" | "list_findings_filters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_findings_filters::invoke(context, input)); future.await }
        "ListMembers" | "list_members" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_members::invoke(context, input)); future.await }
        "ListSensitivityInspectionTemplates" | "list_sensitivity_inspection_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sensitivity_inspection_templates::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "macie2"))),
    }
}
