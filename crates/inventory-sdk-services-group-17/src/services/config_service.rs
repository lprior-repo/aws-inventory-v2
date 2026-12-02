use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "config_service/op_describe_aggregation_authorizations.rs"]
mod op_describe_aggregation_authorizations;
#[path = "config_service/op_describe_config_rule_evaluation_status.rs"]
mod op_describe_config_rule_evaluation_status;
#[path = "config_service/op_describe_config_rules.rs"]
mod op_describe_config_rules;
#[path = "config_service/op_describe_configuration_aggregators.rs"]
mod op_describe_configuration_aggregators;
#[path = "config_service/op_describe_configuration_recorder_status.rs"]
mod op_describe_configuration_recorder_status;
#[path = "config_service/op_describe_configuration_recorders.rs"]
mod op_describe_configuration_recorders;
#[path = "config_service/op_describe_conformance_pack_status.rs"]
mod op_describe_conformance_pack_status;
#[path = "config_service/op_describe_conformance_packs.rs"]
mod op_describe_conformance_packs;
#[path = "config_service/op_describe_delivery_channels.rs"]
mod op_describe_delivery_channels;
#[path = "config_service/op_describe_organization_config_rules.rs"]
mod op_describe_organization_config_rules;
#[path = "config_service/op_describe_organization_conformance_packs.rs"]
mod op_describe_organization_conformance_packs;
#[path = "config_service/op_describe_retention_configurations.rs"]
mod op_describe_retention_configurations;
#[path = "config_service/op_list_configuration_recorders.rs"]
mod op_list_configuration_recorders;
#[path = "config_service/op_list_connectors.rs"]
mod op_list_connectors;
#[path = "config_service/op_list_resource_evaluations.rs"]
mod op_list_resource_evaluations;
#[path = "config_service/op_list_stored_queries.rs"]
mod op_list_stored_queries;

fn client(context: &Context) -> Result<aws_sdk_config::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_config::Client>("aws_sdk_config", context.max_body_bytes(), || {
        let config = aws_sdk_config::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_config::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAggregationAuthorizations" | "describe_aggregation_authorizations" | "DescribeConfigRuleEvaluationStatus" | "describe_config_rule_evaluation_status" | "DescribeConfigRules" | "describe_config_rules" | "DescribeConfigurationAggregators" | "describe_configuration_aggregators" | "DescribeConfigurationRecorderStatus" | "describe_configuration_recorder_status" | "DescribeConfigurationRecorders" | "describe_configuration_recorders" | "DescribeConformancePackStatus" | "describe_conformance_pack_status" | "DescribeConformancePacks" | "describe_conformance_packs" | "DescribeDeliveryChannels" | "describe_delivery_channels" | "DescribeOrganizationConfigRules" | "describe_organization_config_rules" | "DescribeOrganizationConformancePacks" | "describe_organization_conformance_packs" | "DescribeRetentionConfigurations" | "describe_retention_configurations" | "ListConfigurationRecorders" | "list_configuration_recorders" | "ListConnectors" | "list_connectors" | "ListResourceEvaluations" | "list_resource_evaluations" | "ListStoredQueries" | "list_stored_queries")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAggregationAuthorizations" | "describe_aggregation_authorizations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_aggregation_authorizations::invoke(context, input)); future.await }
        "DescribeConfigRuleEvaluationStatus" | "describe_config_rule_evaluation_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_config_rule_evaluation_status::invoke(context, input)); future.await }
        "DescribeConfigRules" | "describe_config_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_config_rules::invoke(context, input)); future.await }
        "DescribeConfigurationAggregators" | "describe_configuration_aggregators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_configuration_aggregators::invoke(context, input)); future.await }
        "DescribeConfigurationRecorderStatus" | "describe_configuration_recorder_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_configuration_recorder_status::invoke(context, input)); future.await }
        "DescribeConfigurationRecorders" | "describe_configuration_recorders" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_configuration_recorders::invoke(context, input)); future.await }
        "DescribeConformancePackStatus" | "describe_conformance_pack_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_conformance_pack_status::invoke(context, input)); future.await }
        "DescribeConformancePacks" | "describe_conformance_packs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_conformance_packs::invoke(context, input)); future.await }
        "DescribeDeliveryChannels" | "describe_delivery_channels" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_delivery_channels::invoke(context, input)); future.await }
        "DescribeOrganizationConfigRules" | "describe_organization_config_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_organization_config_rules::invoke(context, input)); future.await }
        "DescribeOrganizationConformancePacks" | "describe_organization_conformance_packs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_organization_conformance_packs::invoke(context, input)); future.await }
        "DescribeRetentionConfigurations" | "describe_retention_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_retention_configurations::invoke(context, input)); future.await }
        "ListConfigurationRecorders" | "list_configuration_recorders" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configuration_recorders::invoke(context, input)); future.await }
        "ListConnectors" | "list_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors::invoke(context, input)); future.await }
        "ListResourceEvaluations" | "list_resource_evaluations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_evaluations::invoke(context, input)); future.await }
        "ListStoredQueries" | "list_stored_queries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_stored_queries::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "config-service"))),
    }
}
