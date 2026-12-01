use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "bedrock/op_get_custom_model.rs"]
mod op_get_custom_model;
#[path = "bedrock/op_get_imported_model.rs"]
mod op_get_imported_model;
#[path = "bedrock/op_get_project.rs"]
mod op_get_project;
#[path = "bedrock/op_get_provisioned_model_throughput.rs"]
mod op_get_provisioned_model_throughput;
#[path = "bedrock/op_get_trusted_access_program.rs"]
mod op_get_trusted_access_program;
#[path = "bedrock/op_list_advanced_prompt_optimization_jobs.rs"]
mod op_list_advanced_prompt_optimization_jobs;
#[path = "bedrock/op_list_automated_reasoning_policies.rs"]
mod op_list_automated_reasoning_policies;
#[path = "bedrock/op_list_custom_model_deployments.rs"]
mod op_list_custom_model_deployments;
#[path = "bedrock/op_list_custom_models.rs"]
mod op_list_custom_models;
#[path = "bedrock/op_list_evaluation_jobs.rs"]
mod op_list_evaluation_jobs;
#[path = "bedrock/op_list_guardrails.rs"]
mod op_list_guardrails;
#[path = "bedrock/op_list_imported_models.rs"]
mod op_list_imported_models;
#[path = "bedrock/op_list_inference_profiles.rs"]
mod op_list_inference_profiles;
#[path = "bedrock/op_list_marketplace_model_endpoints.rs"]
mod op_list_marketplace_model_endpoints;
#[path = "bedrock/op_list_model_copy_jobs.rs"]
mod op_list_model_copy_jobs;
#[path = "bedrock/op_list_model_customization_jobs.rs"]
mod op_list_model_customization_jobs;
#[path = "bedrock/op_list_model_import_jobs.rs"]
mod op_list_model_import_jobs;
#[path = "bedrock/op_list_model_invocation_jobs.rs"]
mod op_list_model_invocation_jobs;
#[path = "bedrock/op_list_projects.rs"]
mod op_list_projects;
#[path = "bedrock/op_list_prompt_routers.rs"]
mod op_list_prompt_routers;
#[path = "bedrock/op_list_provisioned_model_throughputs.rs"]
mod op_list_provisioned_model_throughputs;
#[path = "bedrock/op_list_trusted_access_programs.rs"]
mod op_list_trusted_access_programs;

fn client(context: &Context) -> Result<aws_sdk_bedrock::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_bedrock::Client>("aws_sdk_bedrock", context.max_body_bytes(), || {
        let config = aws_sdk_bedrock::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_bedrock::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetCustomModel" | "get_custom_model" => true,
        "GetImportedModel" | "get_imported_model" => true,
        "GetProject" | "get_project" => true,
        "GetProvisionedModelThroughput" | "get_provisioned_model_throughput" => true,
        "GetTrustedAccessProgram" | "get_trusted_access_program" => true,
        "ListAdvancedPromptOptimizationJobs" | "list_advanced_prompt_optimization_jobs" => true,
        "ListAutomatedReasoningPolicies" | "list_automated_reasoning_policies" => true,
        "ListCustomModelDeployments" | "list_custom_model_deployments" => true,
        "ListCustomModels" | "list_custom_models" => true,
        "ListEvaluationJobs" | "list_evaluation_jobs" => true,
        "ListGuardrails" | "list_guardrails" => true,
        "ListImportedModels" | "list_imported_models" => true,
        "ListInferenceProfiles" | "list_inference_profiles" => true,
        "ListMarketplaceModelEndpoints" | "list_marketplace_model_endpoints" => true,
        "ListModelCopyJobs" | "list_model_copy_jobs" => true,
        "ListModelCustomizationJobs" | "list_model_customization_jobs" => true,
        "ListModelImportJobs" | "list_model_import_jobs" => true,
        "ListModelInvocationJobs" | "list_model_invocation_jobs" => true,
        "ListProjects" | "list_projects" => true,
        "ListPromptRouters" | "list_prompt_routers" => true,
        "ListProvisionedModelThroughputs" | "list_provisioned_model_throughputs" => true,
        "ListTrustedAccessPrograms" | "list_trusted_access_programs" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetCustomModel" | "get_custom_model" => op_get_custom_model::invoke(context, input).await,
        "GetImportedModel" | "get_imported_model" => op_get_imported_model::invoke(context, input).await,
        "GetProject" | "get_project" => op_get_project::invoke(context, input).await,
        "GetProvisionedModelThroughput" | "get_provisioned_model_throughput" => op_get_provisioned_model_throughput::invoke(context, input).await,
        "GetTrustedAccessProgram" | "get_trusted_access_program" => op_get_trusted_access_program::invoke(context, input).await,
        "ListAdvancedPromptOptimizationJobs" | "list_advanced_prompt_optimization_jobs" => op_list_advanced_prompt_optimization_jobs::invoke(context, input).await,
        "ListAutomatedReasoningPolicies" | "list_automated_reasoning_policies" => op_list_automated_reasoning_policies::invoke(context, input).await,
        "ListCustomModelDeployments" | "list_custom_model_deployments" => op_list_custom_model_deployments::invoke(context, input).await,
        "ListCustomModels" | "list_custom_models" => op_list_custom_models::invoke(context, input).await,
        "ListEvaluationJobs" | "list_evaluation_jobs" => op_list_evaluation_jobs::invoke(context, input).await,
        "ListGuardrails" | "list_guardrails" => op_list_guardrails::invoke(context, input).await,
        "ListImportedModels" | "list_imported_models" => op_list_imported_models::invoke(context, input).await,
        "ListInferenceProfiles" | "list_inference_profiles" => op_list_inference_profiles::invoke(context, input).await,
        "ListMarketplaceModelEndpoints" | "list_marketplace_model_endpoints" => op_list_marketplace_model_endpoints::invoke(context, input).await,
        "ListModelCopyJobs" | "list_model_copy_jobs" => op_list_model_copy_jobs::invoke(context, input).await,
        "ListModelCustomizationJobs" | "list_model_customization_jobs" => op_list_model_customization_jobs::invoke(context, input).await,
        "ListModelImportJobs" | "list_model_import_jobs" => op_list_model_import_jobs::invoke(context, input).await,
        "ListModelInvocationJobs" | "list_model_invocation_jobs" => op_list_model_invocation_jobs::invoke(context, input).await,
        "ListProjects" | "list_projects" => op_list_projects::invoke(context, input).await,
        "ListPromptRouters" | "list_prompt_routers" => op_list_prompt_routers::invoke(context, input).await,
        "ListProvisionedModelThroughputs" | "list_provisioned_model_throughputs" => op_list_provisioned_model_throughputs::invoke(context, input).await,
        "ListTrustedAccessPrograms" | "list_trusted_access_programs" => op_list_trusted_access_programs::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock"))),
    }
}
