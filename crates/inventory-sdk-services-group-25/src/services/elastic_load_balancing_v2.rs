use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "elastic_load_balancing_v2/op_describe_account_limits.rs"]
mod op_describe_account_limits;
#[path = "elastic_load_balancing_v2/op_describe_listener_certificates.rs"]
mod op_describe_listener_certificates;
#[path = "elastic_load_balancing_v2/op_describe_listeners.rs"]
mod op_describe_listeners;
#[path = "elastic_load_balancing_v2/op_describe_load_balancers.rs"]
mod op_describe_load_balancers;
#[path = "elastic_load_balancing_v2/op_describe_rules.rs"]
mod op_describe_rules;
#[path = "elastic_load_balancing_v2/op_describe_target_groups.rs"]
mod op_describe_target_groups;
#[path = "elastic_load_balancing_v2/op_describe_trust_store_associations.rs"]
mod op_describe_trust_store_associations;
#[path = "elastic_load_balancing_v2/op_describe_trust_store_revocations.rs"]
mod op_describe_trust_store_revocations;
#[path = "elastic_load_balancing_v2/op_describe_trust_stores.rs"]
mod op_describe_trust_stores;

fn client(context: &Context) -> Result<aws_sdk_elasticloadbalancingv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elasticloadbalancingv2::Client>("aws_sdk_elasticloadbalancingv2", context.max_body_bytes(), || {
        let config = aws_sdk_elasticloadbalancingv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elasticloadbalancingv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAccountLimits" | "describe_account_limits" | "DescribeListenerCertificates" | "describe_listener_certificates" | "DescribeListeners" | "describe_listeners" | "DescribeLoadBalancers" | "describe_load_balancers" | "DescribeRules" | "describe_rules" | "DescribeTargetGroups" | "describe_target_groups" | "DescribeTrustStoreAssociations" | "describe_trust_store_associations" | "DescribeTrustStoreRevocations" | "describe_trust_store_revocations" | "DescribeTrustStores" | "describe_trust_stores")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccountLimits" | "describe_account_limits" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_account_limits::invoke(context, input)); future.await }
        "DescribeListenerCertificates" | "describe_listener_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_listener_certificates::invoke(context, input)); future.await }
        "DescribeListeners" | "describe_listeners" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_listeners::invoke(context, input)); future.await }
        "DescribeLoadBalancers" | "describe_load_balancers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_load_balancers::invoke(context, input)); future.await }
        "DescribeRules" | "describe_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_rules::invoke(context, input)); future.await }
        "DescribeTargetGroups" | "describe_target_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_target_groups::invoke(context, input)); future.await }
        "DescribeTrustStoreAssociations" | "describe_trust_store_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_trust_store_associations::invoke(context, input)); future.await }
        "DescribeTrustStoreRevocations" | "describe_trust_store_revocations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_trust_store_revocations::invoke(context, input)); future.await }
        "DescribeTrustStores" | "describe_trust_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_trust_stores::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elastic-load-balancing-v2"))),
    }
}
