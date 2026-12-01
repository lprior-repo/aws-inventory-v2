use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "route_53/op_create_cidr_collection.rs"]
mod op_create_cidr_collection;
#[path = "route_53/op_create_health_check.rs"]
mod op_create_health_check;
#[path = "route_53/op_create_hosted_zone.rs"]
mod op_create_hosted_zone;
#[path = "route_53/op_create_key_signing_key.rs"]
mod op_create_key_signing_key;
#[path = "route_53/op_create_reusable_delegation_set.rs"]
mod op_create_reusable_delegation_set;
#[path = "route_53/op_create_traffic_policy.rs"]
mod op_create_traffic_policy;
#[path = "route_53/op_create_traffic_policy_instance.rs"]
mod op_create_traffic_policy_instance;
#[path = "route_53/op_enable_hosted_zone_dnssec.rs"]
mod op_enable_hosted_zone_dnssec;

fn client(context: &Context) -> Result<aws_sdk_route53::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_route53::Client>("aws_sdk_route53", context.max_body_bytes(), || {
        let config = aws_sdk_route53::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_route53::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateCidrCollection" | "create_cidr_collection" | "CreateHealthCheck" | "create_health_check" | "CreateHostedZone" | "create_hosted_zone" | "CreateKeySigningKey" | "create_key_signing_key" | "CreateReusableDelegationSet" | "create_reusable_delegation_set" | "CreateTrafficPolicy" | "create_traffic_policy" | "CreateTrafficPolicyInstance" | "create_traffic_policy_instance" | "EnableHostedZoneDNSSEC" | "enable_hosted_zone_dnssec")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCidrCollection" | "create_cidr_collection" => op_create_cidr_collection::invoke(context, input).await,
        "CreateHealthCheck" | "create_health_check" => op_create_health_check::invoke(context, input).await,
        "CreateHostedZone" | "create_hosted_zone" => op_create_hosted_zone::invoke(context, input).await,
        "CreateKeySigningKey" | "create_key_signing_key" => op_create_key_signing_key::invoke(context, input).await,
        "CreateReusableDelegationSet" | "create_reusable_delegation_set" => op_create_reusable_delegation_set::invoke(context, input).await,
        "CreateTrafficPolicy" | "create_traffic_policy" => op_create_traffic_policy::invoke(context, input).await,
        "CreateTrafficPolicyInstance" | "create_traffic_policy_instance" => op_create_traffic_policy_instance::invoke(context, input).await,
        "EnableHostedZoneDNSSEC" | "enable_hosted_zone_dnssec" => op_enable_hosted_zone_dnssec::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route-53"))),
    }
}
