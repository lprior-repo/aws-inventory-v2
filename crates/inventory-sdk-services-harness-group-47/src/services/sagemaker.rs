use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "AddAssociation" | "add_association" => true,
        "CreateArtifact" | "create_artifact" => true,
        "CreateCluster" | "create_cluster" => true,
        "CreateClusterSchedulerConfig" | "create_cluster_scheduler_config" => true,
        "CreateCodeRepository" | "create_code_repository" => true,
        "CreateComputeQuota" | "create_compute_quota" => true,
        "CreateDomain" | "create_domain" => true,
        "CreateEndpoint" | "create_endpoint" => true,
        "CreateEndpointConfig" | "create_endpoint_config" => true,
        "CreateImage" | "create_image" => true,
        "CreateImageVersion" | "create_image_version" => true,
        "CreateInferenceRecommendationsJob" | "create_inference_recommendations_job" => true,
        "CreateModel" | "create_model" => true,
        "CreateModelPackage" | "create_model_package" => true,
        "CreateModelPackageGroup" | "create_model_package_group" => true,
        "CreatePipeline" | "create_pipeline" => true,
        "CreateTransformJob" | "create_transform_job" => true,
        "CreateTrialComponent" | "create_trial_component" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AddAssociation" | "add_association" => op_add_association::invoke(context, input).await,
        "CreateArtifact" | "create_artifact" => op_create_artifact::invoke(context, input).await,
        "CreateCluster" | "create_cluster" => op_create_cluster::invoke(context, input).await,
        "CreateClusterSchedulerConfig" | "create_cluster_scheduler_config" => op_create_cluster_scheduler_config::invoke(context, input).await,
        "CreateCodeRepository" | "create_code_repository" => op_create_code_repository::invoke(context, input).await,
        "CreateComputeQuota" | "create_compute_quota" => op_create_compute_quota::invoke(context, input).await,
        "CreateDomain" | "create_domain" => op_create_domain::invoke(context, input).await,
        "CreateEndpoint" | "create_endpoint" => op_create_endpoint::invoke(context, input).await,
        "CreateEndpointConfig" | "create_endpoint_config" => op_create_endpoint_config::invoke(context, input).await,
        "CreateImage" | "create_image" => op_create_image::invoke(context, input).await,
        "CreateImageVersion" | "create_image_version" => op_create_image_version::invoke(context, input).await,
        "CreateInferenceRecommendationsJob" | "create_inference_recommendations_job" => op_create_inference_recommendations_job::invoke(context, input).await,
        "CreateModel" | "create_model" => op_create_model::invoke(context, input).await,
        "CreateModelPackage" | "create_model_package" => op_create_model_package::invoke(context, input).await,
        "CreateModelPackageGroup" | "create_model_package_group" => op_create_model_package_group::invoke(context, input).await,
        "CreatePipeline" | "create_pipeline" => op_create_pipeline::invoke(context, input).await,
        "CreateTransformJob" | "create_transform_job" => op_create_transform_job::invoke(context, input).await,
        "CreateTrialComponent" | "create_trial_component" => op_create_trial_component::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sagemaker"))),
    }
}
