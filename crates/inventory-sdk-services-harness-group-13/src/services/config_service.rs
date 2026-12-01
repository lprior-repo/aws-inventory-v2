use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "config_service/op_put_aggregation_authorization.rs"]
mod op_put_aggregation_authorization;
#[path = "config_service/op_put_config_rule.rs"]
mod op_put_config_rule;
#[path = "config_service/op_put_configuration_aggregator.rs"]
mod op_put_configuration_aggregator;
#[path = "config_service/op_put_configuration_recorder.rs"]
mod op_put_configuration_recorder;
#[path = "config_service/op_put_conformance_pack.rs"]
mod op_put_conformance_pack;
#[path = "config_service/op_put_delivery_channel.rs"]
mod op_put_delivery_channel;
#[path = "config_service/op_put_retention_configuration.rs"]
mod op_put_retention_configuration;
#[path = "config_service/op_put_stored_query.rs"]
mod op_put_stored_query;
#[path = "config_service/op_start_config_rules_evaluation.rs"]
mod op_start_config_rules_evaluation;
#[path = "config_service/op_start_resource_evaluation.rs"]
mod op_start_resource_evaluation;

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
        "PutAggregationAuthorization" | "put_aggregation_authorization" => true,
        "PutConfigRule" | "put_config_rule" => true,
        "PutConfigurationAggregator" | "put_configuration_aggregator" => true,
        "PutConfigurationRecorder" | "put_configuration_recorder" => true,
        "PutConformancePack" | "put_conformance_pack" => true,
        "PutDeliveryChannel" | "put_delivery_channel" => true,
        "PutRetentionConfiguration" | "put_retention_configuration" => true,
        "PutStoredQuery" | "put_stored_query" => true,
        "StartConfigRulesEvaluation" | "start_config_rules_evaluation" => true,
        "StartResourceEvaluation" | "start_resource_evaluation" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "PutAggregationAuthorization" | "put_aggregation_authorization" => op_put_aggregation_authorization::invoke(context, input).await,
        "PutConfigRule" | "put_config_rule" => op_put_config_rule::invoke(context, input).await,
        "PutConfigurationAggregator" | "put_configuration_aggregator" => op_put_configuration_aggregator::invoke(context, input).await,
        "PutConfigurationRecorder" | "put_configuration_recorder" => op_put_configuration_recorder::invoke(context, input).await,
        "PutConformancePack" | "put_conformance_pack" => op_put_conformance_pack::invoke(context, input).await,
        "PutDeliveryChannel" | "put_delivery_channel" => op_put_delivery_channel::invoke(context, input).await,
        "PutRetentionConfiguration" | "put_retention_configuration" => op_put_retention_configuration::invoke(context, input).await,
        "PutStoredQuery" | "put_stored_query" => op_put_stored_query::invoke(context, input).await,
        "StartConfigRulesEvaluation" | "start_config_rules_evaluation" => op_start_config_rules_evaluation::invoke(context, input).await,
        "StartResourceEvaluation" | "start_resource_evaluation" => op_start_resource_evaluation::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "config-service"))),
    }
}
