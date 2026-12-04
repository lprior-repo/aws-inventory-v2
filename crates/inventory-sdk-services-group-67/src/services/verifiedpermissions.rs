use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_get_identity_source;
mod op_get_policy_store;
mod op_get_policy_store_alias;
mod op_list_identity_sources;
mod op_list_policies;
mod op_list_policy_store_aliases;
mod op_list_policy_stores;
mod op_list_policy_templates;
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
    matches!(operation, "GetIdentitySource" | "get_identity_source" | "GetPolicyStore" | "get_policy_store" | "GetPolicyStoreAlias" | "get_policy_store_alias" | "ListIdentitySources" | "list_identity_sources" | "ListPolicies" | "list_policies" | "ListPolicyStoreAliases" | "list_policy_store_aliases" | "ListPolicyStores" | "list_policy_stores" | "ListPolicyTemplates" | "list_policy_templates" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetIdentitySource" | "get_identity_source" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_identity_source::invoke(context, input)); future.await }
        "GetPolicyStore" | "get_policy_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_policy_store::invoke(context, input)); future.await }
        "GetPolicyStoreAlias" | "get_policy_store_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_policy_store_alias::invoke(context, input)); future.await }
        "ListIdentitySources" | "list_identity_sources" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identity_sources::invoke(context, input)); future.await }
        "ListPolicies" | "list_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policies::invoke(context, input)); future.await }
        "ListPolicyStoreAliases" | "list_policy_store_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policy_store_aliases::invoke(context, input)); future.await }
        "ListPolicyStores" | "list_policy_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policy_stores::invoke(context, input)); future.await }
        "ListPolicyTemplates" | "list_policy_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_policy_templates::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "verifiedpermissions"))),
    }
}
