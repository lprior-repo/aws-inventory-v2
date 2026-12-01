use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetCollaboration" | "get_collaboration" => true,
        "GetConfiguredTable" | "get_configured_table" => true,
        "GetMembership" | "get_membership" => true,
        "ListAnalysisTemplates" | "list_analysis_templates" => true,
        "ListCollaborations" | "list_collaborations" => true,
        "ListConfiguredAudienceModelAssociations" | "list_configured_audience_model_associations" => true,
        "ListConfiguredTableAssociations" | "list_configured_table_associations" => true,
        "ListConfiguredTables" | "list_configured_tables" => true,
        "ListIdMappingTables" | "list_id_mapping_tables" => true,
        "ListIdNamespaceAssociations" | "list_id_namespace_associations" => true,
        "ListIntermediateTables" | "list_intermediate_tables" => true,
        "ListMemberships" | "list_memberships" => true,
        "ListPrivacyBudgetTemplates" | "list_privacy_budget_templates" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetCollaboration" | "get_collaboration" => op_get_collaboration::invoke(context, input).await,
        "GetConfiguredTable" | "get_configured_table" => op_get_configured_table::invoke(context, input).await,
        "GetMembership" | "get_membership" => op_get_membership::invoke(context, input).await,
        "ListAnalysisTemplates" | "list_analysis_templates" => op_list_analysis_templates::invoke(context, input).await,
        "ListCollaborations" | "list_collaborations" => op_list_collaborations::invoke(context, input).await,
        "ListConfiguredAudienceModelAssociations" | "list_configured_audience_model_associations" => op_list_configured_audience_model_associations::invoke(context, input).await,
        "ListConfiguredTableAssociations" | "list_configured_table_associations" => op_list_configured_table_associations::invoke(context, input).await,
        "ListConfiguredTables" | "list_configured_tables" => op_list_configured_tables::invoke(context, input).await,
        "ListIdMappingTables" | "list_id_mapping_tables" => op_list_id_mapping_tables::invoke(context, input).await,
        "ListIdNamespaceAssociations" | "list_id_namespace_associations" => op_list_id_namespace_associations::invoke(context, input).await,
        "ListIntermediateTables" | "list_intermediate_tables" => op_list_intermediate_tables::invoke(context, input).await,
        "ListMemberships" | "list_memberships" => op_list_memberships::invoke(context, input).await,
        "ListPrivacyBudgetTemplates" | "list_privacy_budget_templates" => op_list_privacy_budget_templates::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cleanrooms"))),
    }
}
