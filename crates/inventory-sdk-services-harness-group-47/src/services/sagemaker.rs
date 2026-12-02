use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "sagemaker/op_add_association.rs"]
mod op_add_association;
#[path = "sagemaker/op_create_artifact.rs"]
mod op_create_artifact;
#[path = "sagemaker/op_create_cluster.rs"]
mod op_create_cluster;
#[path = "sagemaker/op_create_cluster_scheduler_config.rs"]
mod op_create_cluster_scheduler_config;
#[path = "sagemaker/op_create_code_repository.rs"]
mod op_create_code_repository;
#[path = "sagemaker/op_create_compute_quota.rs"]
mod op_create_compute_quota;
#[path = "sagemaker/op_create_domain.rs"]
mod op_create_domain;
#[path = "sagemaker/op_create_endpoint.rs"]
mod op_create_endpoint;
#[path = "sagemaker/op_create_endpoint_config.rs"]
mod op_create_endpoint_config;
#[path = "sagemaker/op_create_image.rs"]
mod op_create_image;
#[path = "sagemaker/op_create_image_version.rs"]
mod op_create_image_version;
#[path = "sagemaker/op_create_inference_recommendations_job.rs"]
mod op_create_inference_recommendations_job;
#[path = "sagemaker/op_create_model.rs"]
mod op_create_model;
#[path = "sagemaker/op_create_model_package.rs"]
mod op_create_model_package;
#[path = "sagemaker/op_create_model_package_group.rs"]
mod op_create_model_package_group;
#[path = "sagemaker/op_create_pipeline.rs"]
mod op_create_pipeline;
#[path = "sagemaker/op_create_transform_job.rs"]
mod op_create_transform_job;
#[path = "sagemaker/op_create_trial_component.rs"]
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
