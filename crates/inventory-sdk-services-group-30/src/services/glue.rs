use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "glue/op_describe_integrations.rs"]
mod op_describe_integrations;
#[path = "glue/op_get_databases.rs"]
mod op_get_databases;
#[path = "glue/op_get_security_configurations.rs"]
mod op_get_security_configurations;
#[path = "glue/op_get_triggers.rs"]
mod op_get_triggers;
#[path = "glue/op_list_blueprints.rs"]
mod op_list_blueprints;
#[path = "glue/op_list_crawlers.rs"]
mod op_list_crawlers;
#[path = "glue/op_list_data_quality_evaluation_configs.rs"]
mod op_list_data_quality_evaluation_configs;
#[path = "glue/op_list_data_quality_rulesets.rs"]
mod op_list_data_quality_rulesets;
#[path = "glue/op_list_dev_endpoints.rs"]
mod op_list_dev_endpoints;
#[path = "glue/op_list_glossaries.rs"]
mod op_list_glossaries;
#[path = "glue/op_list_glossary_terms.rs"]
mod op_list_glossary_terms;
#[path = "glue/op_list_jobs.rs"]
mod op_list_jobs;
#[path = "glue/op_list_ml_transforms.rs"]
mod op_list_ml_transforms;
#[path = "glue/op_list_registries.rs"]
mod op_list_registries;
#[path = "glue/op_list_schema_versions.rs"]
mod op_list_schema_versions;
#[path = "glue/op_list_schemas.rs"]
mod op_list_schemas;
#[path = "glue/op_list_usage_profiles.rs"]
mod op_list_usage_profiles;
#[path = "glue/op_list_workflows.rs"]
mod op_list_workflows;

fn client(context: &Context) -> Result<aws_sdk_glue::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_glue::Client>("aws_sdk_glue", context.max_body_bytes(), || {
        let config = aws_sdk_glue::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_glue::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeIntegrations" | "describe_integrations" | "GetDatabases" | "get_databases" | "GetSecurityConfigurations" | "get_security_configurations" | "GetTriggers" | "get_triggers" | "ListBlueprints" | "list_blueprints" | "ListCrawlers" | "list_crawlers" | "ListDataQualityEvaluationConfigs" | "list_data_quality_evaluation_configs" | "ListDataQualityRulesets" | "list_data_quality_rulesets" | "ListDevEndpoints" | "list_dev_endpoints" | "ListGlossaries" | "list_glossaries" | "ListGlossaryTerms" | "list_glossary_terms" | "ListJobs" | "list_jobs" | "ListMLTransforms" | "list_ml_transforms" | "ListRegistries" | "list_registries" | "ListSchemaVersions" | "list_schema_versions" | "ListSchemas" | "list_schemas" | "ListUsageProfiles" | "list_usage_profiles" | "ListWorkflows" | "list_workflows")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeIntegrations" | "describe_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_integrations::invoke(context, input)); future.await }
        "GetDatabases" | "get_databases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_databases::invoke(context, input)); future.await }
        "GetSecurityConfigurations" | "get_security_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_security_configurations::invoke(context, input)); future.await }
        "GetTriggers" | "get_triggers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_triggers::invoke(context, input)); future.await }
        "ListBlueprints" | "list_blueprints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_blueprints::invoke(context, input)); future.await }
        "ListCrawlers" | "list_crawlers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_crawlers::invoke(context, input)); future.await }
        "ListDataQualityEvaluationConfigs" | "list_data_quality_evaluation_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_quality_evaluation_configs::invoke(context, input)); future.await }
        "ListDataQualityRulesets" | "list_data_quality_rulesets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_quality_rulesets::invoke(context, input)); future.await }
        "ListDevEndpoints" | "list_dev_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_dev_endpoints::invoke(context, input)); future.await }
        "ListGlossaries" | "list_glossaries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_glossaries::invoke(context, input)); future.await }
        "ListGlossaryTerms" | "list_glossary_terms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_glossary_terms::invoke(context, input)); future.await }
        "ListJobs" | "list_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_jobs::invoke(context, input)); future.await }
        "ListMLTransforms" | "list_ml_transforms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ml_transforms::invoke(context, input)); future.await }
        "ListRegistries" | "list_registries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_registries::invoke(context, input)); future.await }
        "ListSchemaVersions" | "list_schema_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schema_versions::invoke(context, input)); future.await }
        "ListSchemas" | "list_schemas" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schemas::invoke(context, input)); future.await }
        "ListUsageProfiles" | "list_usage_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_usage_profiles::invoke(context, input)); future.await }
        "ListWorkflows" | "list_workflows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workflows::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "glue"))),
    }
}
