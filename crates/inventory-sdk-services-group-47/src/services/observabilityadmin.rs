use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListCentralizationRulesForOrganization" | "list_centralization_rules_for_organization" | "ListDatasetIntegrations" | "list_dataset_integrations" | "ListS3TableIntegrations" | "list_s3_table_integrations" | "ListTelemetryPipelines" | "list_telemetry_pipelines" | "ListTelemetryRules" | "list_telemetry_rules" | "ListTelemetryRulesForOrganization" | "list_telemetry_rules_for_organization")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCentralizationRulesForOrganization" | "list_centralization_rules_for_organization" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_centralization_rules_for_organization::invoke(context, input)); future.await }
        "ListDatasetIntegrations" | "list_dataset_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dataset_integrations::invoke(context, input)); future.await }
        "ListS3TableIntegrations" | "list_s3_table_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_s3_table_integrations::invoke(context, input)); future.await }
        "ListTelemetryPipelines" | "list_telemetry_pipelines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_telemetry_pipelines::invoke(context, input)); future.await }
        "ListTelemetryRules" | "list_telemetry_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_telemetry_rules::invoke(context, input)); future.await }
        "ListTelemetryRulesForOrganization" | "list_telemetry_rules_for_organization" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_telemetry_rules_for_organization::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "observabilityadmin"))),
    }
}
