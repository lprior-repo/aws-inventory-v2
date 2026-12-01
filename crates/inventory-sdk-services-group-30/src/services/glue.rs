use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeIntegrations" | "describe_integrations" => true,
        "GetDatabases" | "get_databases" => true,
        "GetSecurityConfigurations" | "get_security_configurations" => true,
        "GetTriggers" | "get_triggers" => true,
        "ListBlueprints" | "list_blueprints" => true,
        "ListCrawlers" | "list_crawlers" => true,
        "ListDataQualityEvaluationConfigs" | "list_data_quality_evaluation_configs" => true,
        "ListDataQualityRulesets" | "list_data_quality_rulesets" => true,
        "ListDevEndpoints" | "list_dev_endpoints" => true,
        "ListGlossaries" | "list_glossaries" => true,
        "ListGlossaryTerms" | "list_glossary_terms" => true,
        "ListJobs" | "list_jobs" => true,
        "ListMLTransforms" | "list_ml_transforms" => true,
        "ListRegistries" | "list_registries" => true,
        "ListSchemaVersions" | "list_schema_versions" => true,
        "ListSchemas" | "list_schemas" => true,
        "ListUsageProfiles" | "list_usage_profiles" => true,
        "ListWorkflows" | "list_workflows" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeIntegrations" | "describe_integrations" => op_describe_integrations::invoke(context, input).await,
        "GetDatabases" | "get_databases" => op_get_databases::invoke(context, input).await,
        "GetSecurityConfigurations" | "get_security_configurations" => op_get_security_configurations::invoke(context, input).await,
        "GetTriggers" | "get_triggers" => op_get_triggers::invoke(context, input).await,
        "ListBlueprints" | "list_blueprints" => op_list_blueprints::invoke(context, input).await,
        "ListCrawlers" | "list_crawlers" => op_list_crawlers::invoke(context, input).await,
        "ListDataQualityEvaluationConfigs" | "list_data_quality_evaluation_configs" => op_list_data_quality_evaluation_configs::invoke(context, input).await,
        "ListDataQualityRulesets" | "list_data_quality_rulesets" => op_list_data_quality_rulesets::invoke(context, input).await,
        "ListDevEndpoints" | "list_dev_endpoints" => op_list_dev_endpoints::invoke(context, input).await,
        "ListGlossaries" | "list_glossaries" => op_list_glossaries::invoke(context, input).await,
        "ListGlossaryTerms" | "list_glossary_terms" => op_list_glossary_terms::invoke(context, input).await,
        "ListJobs" | "list_jobs" => op_list_jobs::invoke(context, input).await,
        "ListMLTransforms" | "list_ml_transforms" => op_list_ml_transforms::invoke(context, input).await,
        "ListRegistries" | "list_registries" => op_list_registries::invoke(context, input).await,
        "ListSchemaVersions" | "list_schema_versions" => op_list_schema_versions::invoke(context, input).await,
        "ListSchemas" | "list_schemas" => op_list_schemas::invoke(context, input).await,
        "ListUsageProfiles" | "list_usage_profiles" => op_list_usage_profiles::invoke(context, input).await,
        "ListWorkflows" | "list_workflows" => op_list_workflows::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "glue"))),
    }
}
