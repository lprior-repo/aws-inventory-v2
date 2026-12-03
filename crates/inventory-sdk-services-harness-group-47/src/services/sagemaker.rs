use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod op_add_association;
mod op_create_artifact;
mod op_create_cluster;
mod op_create_cluster_scheduler_config;
mod op_create_code_repository;
mod op_create_compute_quota;
mod op_create_domain;
mod op_create_endpoint;
mod op_create_endpoint_config;
mod op_create_image;
mod op_create_image_version;
mod op_create_inference_recommendations_job;
mod op_create_model;
mod op_create_model_package;
mod op_create_model_package_group;
mod op_create_pipeline;
mod op_create_transform_job;
mod op_create_trial_component;

fn client(context: &Context) -> Result<aws_sdk_sagemaker::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sagemaker::Client>("aws_sdk_sagemaker", context.max_body_bytes(), || {
        let config = aws_sdk_sagemaker::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sagemaker::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "AddAssociation" | "add_association" | "CreateArtifact" | "create_artifact" | "CreateCluster" | "create_cluster" | "CreateClusterSchedulerConfig" | "create_cluster_scheduler_config" | "CreateCodeRepository" | "create_code_repository" | "CreateComputeQuota" | "create_compute_quota" | "CreateDomain" | "create_domain" | "CreateEndpoint" | "create_endpoint" | "CreateEndpointConfig" | "create_endpoint_config" | "CreateImage" | "create_image" | "CreateImageVersion" | "create_image_version" | "CreateInferenceRecommendationsJob" | "create_inference_recommendations_job" | "CreateModel" | "create_model" | "CreateModelPackage" | "create_model_package" | "CreateModelPackageGroup" | "create_model_package_group" | "CreatePipeline" | "create_pipeline" | "CreateTransformJob" | "create_transform_job" | "CreateTrialComponent" | "create_trial_component")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AddAssociation" | "add_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_add_association::invoke(context, input)); future.await }
        "CreateArtifact" | "create_artifact" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_artifact::invoke(context, input)); future.await }
        "CreateCluster" | "create_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster::invoke(context, input)); future.await }
        "CreateClusterSchedulerConfig" | "create_cluster_scheduler_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster_scheduler_config::invoke(context, input)); future.await }
        "CreateCodeRepository" | "create_code_repository" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_code_repository::invoke(context, input)); future.await }
        "CreateComputeQuota" | "create_compute_quota" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_compute_quota::invoke(context, input)); future.await }
        "CreateDomain" | "create_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain::invoke(context, input)); future.await }
        "CreateEndpoint" | "create_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_endpoint::invoke(context, input)); future.await }
        "CreateEndpointConfig" | "create_endpoint_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_endpoint_config::invoke(context, input)); future.await }
        "CreateImage" | "create_image" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_image::invoke(context, input)); future.await }
        "CreateImageVersion" | "create_image_version" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_image_version::invoke(context, input)); future.await }
        "CreateInferenceRecommendationsJob" | "create_inference_recommendations_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_inference_recommendations_job::invoke(context, input)); future.await }
        "CreateModel" | "create_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_model::invoke(context, input)); future.await }
        "CreateModelPackage" | "create_model_package" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_model_package::invoke(context, input)); future.await }
        "CreateModelPackageGroup" | "create_model_package_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_model_package_group::invoke(context, input)); future.await }
        "CreatePipeline" | "create_pipeline" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_pipeline::invoke(context, input)); future.await }
        "CreateTransformJob" | "create_transform_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_transform_job::invoke(context, input)); future.await }
        "CreateTrialComponent" | "create_trial_component" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_trial_component::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sagemaker"))),
    }
}
