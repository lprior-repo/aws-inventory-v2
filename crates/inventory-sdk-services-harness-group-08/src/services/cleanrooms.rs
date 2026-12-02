use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cleanrooms/op_create_analysis_template.rs"]
mod op_create_analysis_template;
#[path = "cleanrooms/op_create_collaboration.rs"]
mod op_create_collaboration;
#[path = "cleanrooms/op_create_configured_table.rs"]
mod op_create_configured_table;
#[path = "cleanrooms/op_create_configured_table_association.rs"]
mod op_create_configured_table_association;
#[path = "cleanrooms/op_create_membership.rs"]
mod op_create_membership;
#[path = "cleanrooms/op_create_privacy_budget_template.rs"]
mod op_create_privacy_budget_template;

fn client(context: &Context) -> Result<aws_sdk_cleanrooms::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cleanrooms::Client>("aws_sdk_cleanrooms", context.max_body_bytes(), || {
        let config = aws_sdk_cleanrooms::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cleanrooms::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAnalysisTemplate" | "create_analysis_template" | "CreateCollaboration" | "create_collaboration" | "CreateConfiguredTable" | "create_configured_table" | "CreateConfiguredTableAssociation" | "create_configured_table_association" | "CreateMembership" | "create_membership" | "CreatePrivacyBudgetTemplate" | "create_privacy_budget_template")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAnalysisTemplate" | "create_analysis_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_analysis_template::invoke(context, input)); future.await }
        "CreateCollaboration" | "create_collaboration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_collaboration::invoke(context, input)); future.await }
        "CreateConfiguredTable" | "create_configured_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configured_table::invoke(context, input)); future.await }
        "CreateConfiguredTableAssociation" | "create_configured_table_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configured_table_association::invoke(context, input)); future.await }
        "CreateMembership" | "create_membership" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_membership::invoke(context, input)); future.await }
        "CreatePrivacyBudgetTemplate" | "create_privacy_budget_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_privacy_budget_template::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cleanrooms"))),
    }
}
