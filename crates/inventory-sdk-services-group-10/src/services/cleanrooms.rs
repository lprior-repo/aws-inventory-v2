use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cleanrooms/op_get_collaboration.rs"]
mod op_get_collaboration;
#[path = "cleanrooms/op_get_configured_table.rs"]
mod op_get_configured_table;
#[path = "cleanrooms/op_get_membership.rs"]
mod op_get_membership;
#[path = "cleanrooms/op_list_analysis_templates.rs"]
mod op_list_analysis_templates;
#[path = "cleanrooms/op_list_collaborations.rs"]
mod op_list_collaborations;
#[path = "cleanrooms/op_list_configured_audience_model_associations.rs"]
mod op_list_configured_audience_model_associations;
#[path = "cleanrooms/op_list_configured_table_associations.rs"]
mod op_list_configured_table_associations;
#[path = "cleanrooms/op_list_configured_tables.rs"]
mod op_list_configured_tables;
#[path = "cleanrooms/op_list_id_mapping_tables.rs"]
mod op_list_id_mapping_tables;
#[path = "cleanrooms/op_list_id_namespace_associations.rs"]
mod op_list_id_namespace_associations;
#[path = "cleanrooms/op_list_intermediate_tables.rs"]
mod op_list_intermediate_tables;
#[path = "cleanrooms/op_list_memberships.rs"]
mod op_list_memberships;
#[path = "cleanrooms/op_list_privacy_budget_templates.rs"]
mod op_list_privacy_budget_templates;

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
    matches!(operation, "GetCollaboration" | "get_collaboration" | "GetConfiguredTable" | "get_configured_table" | "GetMembership" | "get_membership" | "ListAnalysisTemplates" | "list_analysis_templates" | "ListCollaborations" | "list_collaborations" | "ListConfiguredAudienceModelAssociations" | "list_configured_audience_model_associations" | "ListConfiguredTableAssociations" | "list_configured_table_associations" | "ListConfiguredTables" | "list_configured_tables" | "ListIdMappingTables" | "list_id_mapping_tables" | "ListIdNamespaceAssociations" | "list_id_namespace_associations" | "ListIntermediateTables" | "list_intermediate_tables" | "ListMemberships" | "list_memberships" | "ListPrivacyBudgetTemplates" | "list_privacy_budget_templates")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetCollaboration" | "get_collaboration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_collaboration::invoke(context, input)); future.await }
        "GetConfiguredTable" | "get_configured_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_configured_table::invoke(context, input)); future.await }
        "GetMembership" | "get_membership" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_membership::invoke(context, input)); future.await }
        "ListAnalysisTemplates" | "list_analysis_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_analysis_templates::invoke(context, input)); future.await }
        "ListCollaborations" | "list_collaborations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_collaborations::invoke(context, input)); future.await }
        "ListConfiguredAudienceModelAssociations" | "list_configured_audience_model_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configured_audience_model_associations::invoke(context, input)); future.await }
        "ListConfiguredTableAssociations" | "list_configured_table_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configured_table_associations::invoke(context, input)); future.await }
        "ListConfiguredTables" | "list_configured_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configured_tables::invoke(context, input)); future.await }
        "ListIdMappingTables" | "list_id_mapping_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_id_mapping_tables::invoke(context, input)); future.await }
        "ListIdNamespaceAssociations" | "list_id_namespace_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_id_namespace_associations::invoke(context, input)); future.await }
        "ListIntermediateTables" | "list_intermediate_tables" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_intermediate_tables::invoke(context, input)); future.await }
        "ListMemberships" | "list_memberships" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_memberships::invoke(context, input)); future.await }
        "ListPrivacyBudgetTemplates" | "list_privacy_budget_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_privacy_budget_templates::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cleanrooms"))),
    }
}
