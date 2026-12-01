use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "verifiedpermissions/op_get_identity_source.rs"]
mod op_get_identity_source;
#[path = "verifiedpermissions/op_get_policy_store.rs"]
mod op_get_policy_store;
#[path = "verifiedpermissions/op_get_policy_store_alias.rs"]
mod op_get_policy_store_alias;
#[path = "verifiedpermissions/op_list_identity_sources.rs"]
mod op_list_identity_sources;
#[path = "verifiedpermissions/op_list_policies.rs"]
mod op_list_policies;
#[path = "verifiedpermissions/op_list_policy_store_aliases.rs"]
mod op_list_policy_store_aliases;
#[path = "verifiedpermissions/op_list_policy_stores.rs"]
mod op_list_policy_stores;
#[path = "verifiedpermissions/op_list_policy_templates.rs"]
mod op_list_policy_templates;
#[path = "verifiedpermissions/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_verifiedpermissions::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_verifiedpermissions::Client>("aws_sdk_verifiedpermissions", context.max_body_bytes(), || {
        let config = aws_sdk_verifiedpermissions::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_verifiedpermissions::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetIdentitySource" | "get_identity_source" => true,
        "GetPolicyStore" | "get_policy_store" => true,
        "GetPolicyStoreAlias" | "get_policy_store_alias" => true,
        "ListIdentitySources" | "list_identity_sources" => true,
        "ListPolicies" | "list_policies" => true,
        "ListPolicyStoreAliases" | "list_policy_store_aliases" => true,
        "ListPolicyStores" | "list_policy_stores" => true,
        "ListPolicyTemplates" | "list_policy_templates" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetIdentitySource" | "get_identity_source" => op_get_identity_source::invoke(context, input).await,
        "GetPolicyStore" | "get_policy_store" => op_get_policy_store::invoke(context, input).await,
        "GetPolicyStoreAlias" | "get_policy_store_alias" => op_get_policy_store_alias::invoke(context, input).await,
        "ListIdentitySources" | "list_identity_sources" => op_list_identity_sources::invoke(context, input).await,
        "ListPolicies" | "list_policies" => op_list_policies::invoke(context, input).await,
        "ListPolicyStoreAliases" | "list_policy_store_aliases" => op_list_policy_store_aliases::invoke(context, input).await,
        "ListPolicyStores" | "list_policy_stores" => op_list_policy_stores::invoke(context, input).await,
        "ListPolicyTemplates" | "list_policy_templates" => op_list_policy_templates::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "verifiedpermissions"))),
    }
}
