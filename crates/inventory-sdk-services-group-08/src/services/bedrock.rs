use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetCustomModel" | "get_custom_model" | "GetImportedModel" | "get_imported_model" | "GetProject" | "get_project" | "GetProvisionedModelThroughput" | "get_provisioned_model_throughput" | "GetTrustedAccessProgram" | "get_trusted_access_program" | "ListAdvancedPromptOptimizationJobs" | "list_advanced_prompt_optimization_jobs" | "ListAutomatedReasoningPolicies" | "list_automated_reasoning_policies" | "ListCustomModelDeployments" | "list_custom_model_deployments" | "ListCustomModels" | "list_custom_models" | "ListEvaluationJobs" | "list_evaluation_jobs" | "ListGuardrails" | "list_guardrails" | "ListImportedModels" | "list_imported_models" | "ListInferenceProfiles" | "list_inference_profiles" | "ListMarketplaceModelEndpoints" | "list_marketplace_model_endpoints" | "ListModelCopyJobs" | "list_model_copy_jobs" | "ListModelCustomizationJobs" | "list_model_customization_jobs" | "ListModelImportJobs" | "list_model_import_jobs" | "ListModelInvocationJobs" | "list_model_invocation_jobs" | "ListProjects" | "list_projects" | "ListPromptRouters" | "list_prompt_routers" | "ListProvisionedModelThroughputs" | "list_provisioned_model_throughputs" | "ListTrustedAccessPrograms" | "list_trusted_access_programs")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetCustomModel" | "get_custom_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_custom_model::invoke(context, input)); future.await }
        "GetImportedModel" | "get_imported_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_imported_model::invoke(context, input)); future.await }
        "GetProject" | "get_project" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_project::invoke(context, input)); future.await }
        "GetProvisionedModelThroughput" | "get_provisioned_model_throughput" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_provisioned_model_throughput::invoke(context, input)); future.await }
        "GetTrustedAccessProgram" | "get_trusted_access_program" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_trusted_access_program::invoke(context, input)); future.await }
        "ListAdvancedPromptOptimizationJobs" | "list_advanced_prompt_optimization_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_advanced_prompt_optimization_jobs::invoke(context, input)); future.await }
        "ListAutomatedReasoningPolicies" | "list_automated_reasoning_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_automated_reasoning_policies::invoke(context, input)); future.await }
        "ListCustomModelDeployments" | "list_custom_model_deployments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_model_deployments::invoke(context, input)); future.await }
        "ListCustomModels" | "list_custom_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_models::invoke(context, input)); future.await }
        "ListEvaluationJobs" | "list_evaluation_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_evaluation_jobs::invoke(context, input)); future.await }
        "ListGuardrails" | "list_guardrails" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_guardrails::invoke(context, input)); future.await }
        "ListImportedModels" | "list_imported_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_imported_models::invoke(context, input)); future.await }
        "ListInferenceProfiles" | "list_inference_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_inference_profiles::invoke(context, input)); future.await }
        "ListMarketplaceModelEndpoints" | "list_marketplace_model_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_marketplace_model_endpoints::invoke(context, input)); future.await }
        "ListModelCopyJobs" | "list_model_copy_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_copy_jobs::invoke(context, input)); future.await }
        "ListModelCustomizationJobs" | "list_model_customization_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_customization_jobs::invoke(context, input)); future.await }
        "ListModelImportJobs" | "list_model_import_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_import_jobs::invoke(context, input)); future.await }
        "ListModelInvocationJobs" | "list_model_invocation_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_invocation_jobs::invoke(context, input)); future.await }
        "ListProjects" | "list_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_projects::invoke(context, input)); future.await }
        "ListPromptRouters" | "list_prompt_routers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_prompt_routers::invoke(context, input)); future.await }
        "ListProvisionedModelThroughputs" | "list_provisioned_model_throughputs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_provisioned_model_throughputs::invoke(context, input)); future.await }
        "ListTrustedAccessPrograms" | "list_trusted_access_programs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trusted_access_programs::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "bedrock"))),
    }
}
