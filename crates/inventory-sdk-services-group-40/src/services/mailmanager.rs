use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetArchive" | "get_archive" => true,
        "ListAddonInstances" | "list_addon_instances" => true,
        "ListAddonSubscriptions" | "list_addon_subscriptions" => true,
        "ListAddressLists" | "list_address_lists" => true,
        "ListArchives" | "list_archives" => true,
        "ListIngressPoints" | "list_ingress_points" => true,
        "ListRelays" | "list_relays" => true,
        "ListRuleSets" | "list_rule_sets" => true,
        "ListTrafficPolicies" | "list_traffic_policies" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetArchive" | "get_archive" => op_get_archive::invoke(context, input).await,
        "ListAddonInstances" | "list_addon_instances" => op_list_addon_instances::invoke(context, input).await,
        "ListAddonSubscriptions" | "list_addon_subscriptions" => op_list_addon_subscriptions::invoke(context, input).await,
        "ListAddressLists" | "list_address_lists" => op_list_address_lists::invoke(context, input).await,
        "ListArchives" | "list_archives" => op_list_archives::invoke(context, input).await,
        "ListIngressPoints" | "list_ingress_points" => op_list_ingress_points::invoke(context, input).await,
        "ListRelays" | "list_relays" => op_list_relays::invoke(context, input).await,
        "ListRuleSets" | "list_rule_sets" => op_list_rule_sets::invoke(context, input).await,
        "ListTrafficPolicies" | "list_traffic_policies" => op_list_traffic_policies::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mailmanager"))),
    }
}
