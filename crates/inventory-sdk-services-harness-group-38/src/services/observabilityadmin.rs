use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "observabilityadmin/op_create_centralization_rule_for_organization.rs"]
mod op_create_centralization_rule_for_organization;
#[path = "observabilityadmin/op_create_s3_table_integration.rs"]
mod op_create_s3_table_integration;
#[path = "observabilityadmin/op_create_telemetry_pipeline.rs"]
mod op_create_telemetry_pipeline;
#[path = "observabilityadmin/op_create_telemetry_rule.rs"]
mod op_create_telemetry_rule;

fn client(context: &Context) -> Result<aws_sdk_observabilityadmin::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_observabilityadmin::Client>("aws_sdk_observabilityadmin", context.max_body_bytes(), || {
        let config = aws_sdk_observabilityadmin::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_observabilityadmin::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateCentralizationRuleForOrganization" | "create_centralization_rule_for_organization" => true,
        "CreateS3TableIntegration" | "create_s3_table_integration" => true,
        "CreateTelemetryPipeline" | "create_telemetry_pipeline" => true,
        "CreateTelemetryRule" | "create_telemetry_rule" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCentralizationRuleForOrganization" | "create_centralization_rule_for_organization" => op_create_centralization_rule_for_organization::invoke(context, input).await,
        "CreateS3TableIntegration" | "create_s3_table_integration" => op_create_s3_table_integration::invoke(context, input).await,
        "CreateTelemetryPipeline" | "create_telemetry_pipeline" => op_create_telemetry_pipeline::invoke(context, input).await,
        "CreateTelemetryRule" | "create_telemetry_rule" => op_create_telemetry_rule::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "observabilityadmin"))),
    }
}
