use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "elastic_load_balancing_v2/op_create_load_balancer.rs"]
mod op_create_load_balancer;
#[path = "elastic_load_balancing_v2/op_create_target_group.rs"]
mod op_create_target_group;
#[path = "elastic_load_balancing_v2/op_create_trust_store.rs"]
mod op_create_trust_store;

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
    match operation {
        "CreateLoadBalancer" | "create_load_balancer" => true,
        "CreateTargetGroup" | "create_target_group" => true,
        "CreateTrustStore" | "create_trust_store" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateLoadBalancer" | "create_load_balancer" => op_create_load_balancer::invoke(context, input).await,
        "CreateTargetGroup" | "create_target_group" => op_create_target_group::invoke(context, input).await,
        "CreateTrustStore" | "create_trust_store" => op_create_trust_store::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elastic-load-balancing-v2"))),
    }
}
