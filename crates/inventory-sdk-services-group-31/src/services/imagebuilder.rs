use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "imagebuilder/op_list_component_build_versions.rs"]
mod op_list_component_build_versions;
#[path = "imagebuilder/op_list_components.rs"]
mod op_list_components;
#[path = "imagebuilder/op_list_container_recipes.rs"]
mod op_list_container_recipes;
#[path = "imagebuilder/op_list_distribution_configurations.rs"]
mod op_list_distribution_configurations;
#[path = "imagebuilder/op_list_image_packages.rs"]
mod op_list_image_packages;
#[path = "imagebuilder/op_list_image_pipelines.rs"]
mod op_list_image_pipelines;
#[path = "imagebuilder/op_list_image_recipes.rs"]
mod op_list_image_recipes;
#[path = "imagebuilder/op_list_images.rs"]
mod op_list_images;
#[path = "imagebuilder/op_list_infrastructure_configurations.rs"]
mod op_list_infrastructure_configurations;
#[path = "imagebuilder/op_list_lifecycle_policies.rs"]
mod op_list_lifecycle_policies;
#[path = "imagebuilder/op_list_workflow_build_versions.rs"]
mod op_list_workflow_build_versions;
#[path = "imagebuilder/op_list_workflows.rs"]
mod op_list_workflows;

fn client(context: &Context) -> Result<aws_sdk_imagebuilder::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_imagebuilder::Client>("aws_sdk_imagebuilder", context.max_body_bytes(), || {
        let config = aws_sdk_imagebuilder::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_imagebuilder::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListComponentBuildVersions" | "list_component_build_versions" | "ListComponents" | "list_components" | "ListContainerRecipes" | "list_container_recipes" | "ListDistributionConfigurations" | "list_distribution_configurations" | "ListImagePackages" | "list_image_packages" | "ListImagePipelines" | "list_image_pipelines" | "ListImageRecipes" | "list_image_recipes" | "ListImages" | "list_images" | "ListInfrastructureConfigurations" | "list_infrastructure_configurations" | "ListLifecyclePolicies" | "list_lifecycle_policies" | "ListWorkflowBuildVersions" | "list_workflow_build_versions" | "ListWorkflows" | "list_workflows")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListComponentBuildVersions" | "list_component_build_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_component_build_versions::invoke(context, input)); future.await }
        "ListComponents" | "list_components" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_components::invoke(context, input)); future.await }
        "ListContainerRecipes" | "list_container_recipes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_container_recipes::invoke(context, input)); future.await }
        "ListDistributionConfigurations" | "list_distribution_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_distribution_configurations::invoke(context, input)); future.await }
        "ListImagePackages" | "list_image_packages" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_image_packages::invoke(context, input)); future.await }
        "ListImagePipelines" | "list_image_pipelines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_image_pipelines::invoke(context, input)); future.await }
        "ListImageRecipes" | "list_image_recipes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_image_recipes::invoke(context, input)); future.await }
        "ListImages" | "list_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_images::invoke(context, input)); future.await }
        "ListInfrastructureConfigurations" | "list_infrastructure_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_infrastructure_configurations::invoke(context, input)); future.await }
        "ListLifecyclePolicies" | "list_lifecycle_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_lifecycle_policies::invoke(context, input)); future.await }
        "ListWorkflowBuildVersions" | "list_workflow_build_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workflow_build_versions::invoke(context, input)); future.await }
        "ListWorkflows" | "list_workflows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workflows::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "imagebuilder"))),
    }
}
