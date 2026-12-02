use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mailmanager/op_get_archive.rs"]
mod op_get_archive;
#[path = "mailmanager/op_list_addon_instances.rs"]
mod op_list_addon_instances;
#[path = "mailmanager/op_list_addon_subscriptions.rs"]
mod op_list_addon_subscriptions;
#[path = "mailmanager/op_list_address_lists.rs"]
mod op_list_address_lists;
#[path = "mailmanager/op_list_archives.rs"]
mod op_list_archives;
#[path = "mailmanager/op_list_ingress_points.rs"]
mod op_list_ingress_points;
#[path = "mailmanager/op_list_relays.rs"]
mod op_list_relays;
#[path = "mailmanager/op_list_rule_sets.rs"]
mod op_list_rule_sets;
#[path = "mailmanager/op_list_traffic_policies.rs"]
mod op_list_traffic_policies;

fn client(context: &Context) -> Result<aws_sdk_mailmanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mailmanager::Client>("aws_sdk_mailmanager", context.max_body_bytes(), || {
        let config = aws_sdk_mailmanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mailmanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetArchive" | "get_archive" | "ListAddonInstances" | "list_addon_instances" | "ListAddonSubscriptions" | "list_addon_subscriptions" | "ListAddressLists" | "list_address_lists" | "ListArchives" | "list_archives" | "ListIngressPoints" | "list_ingress_points" | "ListRelays" | "list_relays" | "ListRuleSets" | "list_rule_sets" | "ListTrafficPolicies" | "list_traffic_policies")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetArchive" | "get_archive" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_archive::invoke(context, input)); future.await }
        "ListAddonInstances" | "list_addon_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_addon_instances::invoke(context, input)); future.await }
        "ListAddonSubscriptions" | "list_addon_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_addon_subscriptions::invoke(context, input)); future.await }
        "ListAddressLists" | "list_address_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_address_lists::invoke(context, input)); future.await }
        "ListArchives" | "list_archives" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_archives::invoke(context, input)); future.await }
        "ListIngressPoints" | "list_ingress_points" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ingress_points::invoke(context, input)); future.await }
        "ListRelays" | "list_relays" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_relays::invoke(context, input)); future.await }
        "ListRuleSets" | "list_rule_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rule_sets::invoke(context, input)); future.await }
        "ListTrafficPolicies" | "list_traffic_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_traffic_policies::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mailmanager"))),
    }
}
