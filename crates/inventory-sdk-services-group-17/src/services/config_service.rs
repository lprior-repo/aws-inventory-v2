use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeAggregationAuthorizations" | "describe_aggregation_authorizations" => true,
        "DescribeConfigRuleEvaluationStatus" | "describe_config_rule_evaluation_status" => true,
        "DescribeConfigRules" | "describe_config_rules" => true,
        "DescribeConfigurationAggregators" | "describe_configuration_aggregators" => true,
        "DescribeConfigurationRecorderStatus" | "describe_configuration_recorder_status" => true,
        "DescribeConfigurationRecorders" | "describe_configuration_recorders" => true,
        "DescribeConformancePackStatus" | "describe_conformance_pack_status" => true,
        "DescribeConformancePacks" | "describe_conformance_packs" => true,
        "DescribeDeliveryChannels" | "describe_delivery_channels" => true,
        "DescribeOrganizationConfigRules" | "describe_organization_config_rules" => true,
        "DescribeOrganizationConformancePacks" | "describe_organization_conformance_packs" => true,
        "DescribeRetentionConfigurations" | "describe_retention_configurations" => true,
        "ListConfigurationRecorders" | "list_configuration_recorders" => true,
        "ListConnectors" | "list_connectors" => true,
        "ListResourceEvaluations" | "list_resource_evaluations" => true,
        "ListStoredQueries" | "list_stored_queries" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAggregationAuthorizations" | "describe_aggregation_authorizations" => op_describe_aggregation_authorizations::invoke(context, input).await,
        "DescribeConfigRuleEvaluationStatus" | "describe_config_rule_evaluation_status" => op_describe_config_rule_evaluation_status::invoke(context, input).await,
        "DescribeConfigRules" | "describe_config_rules" => op_describe_config_rules::invoke(context, input).await,
        "DescribeConfigurationAggregators" | "describe_configuration_aggregators" => op_describe_configuration_aggregators::invoke(context, input).await,
        "DescribeConfigurationRecorderStatus" | "describe_configuration_recorder_status" => op_describe_configuration_recorder_status::invoke(context, input).await,
        "DescribeConfigurationRecorders" | "describe_configuration_recorders" => op_describe_configuration_recorders::invoke(context, input).await,
        "DescribeConformancePackStatus" | "describe_conformance_pack_status" => op_describe_conformance_pack_status::invoke(context, input).await,
        "DescribeConformancePacks" | "describe_conformance_packs" => op_describe_conformance_packs::invoke(context, input).await,
        "DescribeDeliveryChannels" | "describe_delivery_channels" => op_describe_delivery_channels::invoke(context, input).await,
        "DescribeOrganizationConfigRules" | "describe_organization_config_rules" => op_describe_organization_config_rules::invoke(context, input).await,
        "DescribeOrganizationConformancePacks" | "describe_organization_conformance_packs" => op_describe_organization_conformance_packs::invoke(context, input).await,
        "DescribeRetentionConfigurations" | "describe_retention_configurations" => op_describe_retention_configurations::invoke(context, input).await,
        "ListConfigurationRecorders" | "list_configuration_recorders" => op_list_configuration_recorders::invoke(context, input).await,
        "ListConnectors" | "list_connectors" => op_list_connectors::invoke(context, input).await,
        "ListResourceEvaluations" | "list_resource_evaluations" => op_list_resource_evaluations::invoke(context, input).await,
        "ListStoredQueries" | "list_stored_queries" => op_list_stored_queries::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "config-service"))),
    }
}
