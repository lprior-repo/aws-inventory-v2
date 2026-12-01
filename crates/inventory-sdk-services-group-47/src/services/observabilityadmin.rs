use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "observabilityadmin/op_list_centralization_rules_for_organization.rs"]
mod op_list_centralization_rules_for_organization;
#[path = "observabilityadmin/op_list_dataset_integrations.rs"]
mod op_list_dataset_integrations;
#[path = "observabilityadmin/op_list_s3_table_integrations.rs"]
mod op_list_s3_table_integrations;
#[path = "observabilityadmin/op_list_telemetry_pipelines.rs"]
mod op_list_telemetry_pipelines;
#[path = "observabilityadmin/op_list_telemetry_rules.rs"]
mod op_list_telemetry_rules;
#[path = "observabilityadmin/op_list_telemetry_rules_for_organization.rs"]
mod op_list_telemetry_rules_for_organization;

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
        "ListCentralizationRulesForOrganization" | "list_centralization_rules_for_organization" => true,
        "ListDatasetIntegrations" | "list_dataset_integrations" => true,
        "ListS3TableIntegrations" | "list_s3_table_integrations" => true,
        "ListTelemetryPipelines" | "list_telemetry_pipelines" => true,
        "ListTelemetryRules" | "list_telemetry_rules" => true,
        "ListTelemetryRulesForOrganization" | "list_telemetry_rules_for_organization" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCentralizationRulesForOrganization" | "list_centralization_rules_for_organization" => op_list_centralization_rules_for_organization::invoke(context, input).await,
        "ListDatasetIntegrations" | "list_dataset_integrations" => op_list_dataset_integrations::invoke(context, input).await,
        "ListS3TableIntegrations" | "list_s3_table_integrations" => op_list_s3_table_integrations::invoke(context, input).await,
        "ListTelemetryPipelines" | "list_telemetry_pipelines" => op_list_telemetry_pipelines::invoke(context, input).await,
        "ListTelemetryRules" | "list_telemetry_rules" => op_list_telemetry_rules::invoke(context, input).await,
        "ListTelemetryRulesForOrganization" | "list_telemetry_rules_for_organization" => op_list_telemetry_rules_for_organization::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "observabilityadmin"))),
    }
}
