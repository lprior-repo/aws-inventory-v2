use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "sagemaker/op_describe_training_plan_extension_history.rs"]
mod op_describe_training_plan_extension_history;
#[path = "sagemaker/op_list_ai_benchmark_jobs.rs"]
mod op_list_ai_benchmark_jobs;
#[path = "sagemaker/op_list_ai_recommendation_jobs.rs"]
mod op_list_ai_recommendation_jobs;
#[path = "sagemaker/op_list_ai_workload_configs.rs"]
mod op_list_ai_workload_configs;
#[path = "sagemaker/op_list_actions.rs"]
mod op_list_actions;
#[path = "sagemaker/op_list_algorithms.rs"]
mod op_list_algorithms;
#[path = "sagemaker/op_list_aliases.rs"]
mod op_list_aliases;
#[path = "sagemaker/op_list_apps.rs"]
mod op_list_apps;
#[path = "sagemaker/op_list_artifacts.rs"]
mod op_list_artifacts;
#[path = "sagemaker/op_list_associations.rs"]
mod op_list_associations;
#[path = "sagemaker/op_list_auto_ml_jobs.rs"]
mod op_list_auto_ml_jobs;
#[path = "sagemaker/op_list_candidates_for_auto_ml_job.rs"]
mod op_list_candidates_for_auto_ml_job;
#[path = "sagemaker/op_list_capacity_reservations.rs"]
mod op_list_capacity_reservations;
#[path = "sagemaker/op_list_cluster_events.rs"]
mod op_list_cluster_events;
#[path = "sagemaker/op_list_cluster_extensions.rs"]
mod op_list_cluster_extensions;
#[path = "sagemaker/op_list_cluster_nodes.rs"]
mod op_list_cluster_nodes;
#[path = "sagemaker/op_list_cluster_scheduler_configs.rs"]
mod op_list_cluster_scheduler_configs;
#[path = "sagemaker/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "sagemaker/op_list_code_repositories.rs"]
mod op_list_code_repositories;
#[path = "sagemaker/op_list_compilation_jobs.rs"]
mod op_list_compilation_jobs;
#[path = "sagemaker/op_list_compute_quotas.rs"]
mod op_list_compute_quotas;
#[path = "sagemaker/op_list_contexts.rs"]
mod op_list_contexts;
#[path = "sagemaker/op_list_data_quality_job_definitions.rs"]
mod op_list_data_quality_job_definitions;
#[path = "sagemaker/op_list_device_fleets.rs"]
mod op_list_device_fleets;
#[path = "sagemaker/op_list_devices.rs"]
mod op_list_devices;
#[path = "sagemaker/op_list_domains.rs"]
mod op_list_domains;
#[path = "sagemaker/op_list_edge_deployment_plans.rs"]
mod op_list_edge_deployment_plans;
#[path = "sagemaker/op_list_edge_packaging_jobs.rs"]
mod op_list_edge_packaging_jobs;
#[path = "sagemaker/op_list_endpoint_configs.rs"]
mod op_list_endpoint_configs;
#[path = "sagemaker/op_list_endpoints.rs"]
mod op_list_endpoints;
#[path = "sagemaker/op_list_experiments.rs"]
mod op_list_experiments;
#[path = "sagemaker/op_list_feature_groups.rs"]
mod op_list_feature_groups;
#[path = "sagemaker/op_list_flow_definitions.rs"]
mod op_list_flow_definitions;
#[path = "sagemaker/op_list_global_inference_gateways.rs"]
mod op_list_global_inference_gateways;
#[path = "sagemaker/op_list_hubs.rs"]
mod op_list_hubs;
#[path = "sagemaker/op_list_human_task_uis.rs"]
mod op_list_human_task_uis;
#[path = "sagemaker/op_list_hyper_parameter_tuning_jobs.rs"]
mod op_list_hyper_parameter_tuning_jobs;
#[path = "sagemaker/op_list_image_versions.rs"]
mod op_list_image_versions;
#[path = "sagemaker/op_list_images.rs"]
mod op_list_images;
#[path = "sagemaker/op_list_inference_components.rs"]
mod op_list_inference_components;
#[path = "sagemaker/op_list_inference_experiments.rs"]
mod op_list_inference_experiments;
#[path = "sagemaker/op_list_inference_gateways.rs"]
mod op_list_inference_gateways;
#[path = "sagemaker/op_list_inference_recommendations_jobs.rs"]
mod op_list_inference_recommendations_jobs;
#[path = "sagemaker/op_list_inference_routers.rs"]
mod op_list_inference_routers;
#[path = "sagemaker/op_list_labeling_jobs.rs"]
mod op_list_labeling_jobs;
#[path = "sagemaker/op_list_mlflow_apps.rs"]
mod op_list_mlflow_apps;
#[path = "sagemaker/op_list_mlflow_tracking_servers.rs"]
mod op_list_mlflow_tracking_servers;
#[path = "sagemaker/op_list_model_bias_job_definitions.rs"]
mod op_list_model_bias_job_definitions;
#[path = "sagemaker/op_list_model_card_versions.rs"]
mod op_list_model_card_versions;
#[path = "sagemaker/op_list_model_cards.rs"]
mod op_list_model_cards;
#[path = "sagemaker/op_list_model_explainability_job_definitions.rs"]
mod op_list_model_explainability_job_definitions;
#[path = "sagemaker/op_list_model_package_groups.rs"]
mod op_list_model_package_groups;
#[path = "sagemaker/op_list_model_packages.rs"]
mod op_list_model_packages;
#[path = "sagemaker/op_list_model_quality_job_definitions.rs"]
mod op_list_model_quality_job_definitions;
#[path = "sagemaker/op_list_models.rs"]
mod op_list_models;
#[path = "sagemaker/op_list_monitoring_schedules.rs"]
mod op_list_monitoring_schedules;
#[path = "sagemaker/op_list_notebook_instance_lifecycle_configs.rs"]
mod op_list_notebook_instance_lifecycle_configs;
#[path = "sagemaker/op_list_notebook_instances.rs"]
mod op_list_notebook_instances;
#[path = "sagemaker/op_list_optimization_jobs.rs"]
mod op_list_optimization_jobs;
#[path = "sagemaker/op_list_partner_apps.rs"]
mod op_list_partner_apps;
#[path = "sagemaker/op_list_pipelines.rs"]
mod op_list_pipelines;
#[path = "sagemaker/op_list_processing_jobs.rs"]
mod op_list_processing_jobs;
#[path = "sagemaker/op_list_projects.rs"]
mod op_list_projects;
#[path = "sagemaker/op_list_resource_catalogs.rs"]
mod op_list_resource_catalogs;
#[path = "sagemaker/op_list_spaces.rs"]
mod op_list_spaces;
#[path = "sagemaker/op_list_studio_lifecycle_configs.rs"]
mod op_list_studio_lifecycle_configs;
#[path = "sagemaker/op_list_tags.rs"]
mod op_list_tags;
#[path = "sagemaker/op_list_training_jobs.rs"]
mod op_list_training_jobs;
#[path = "sagemaker/op_list_training_plans.rs"]
mod op_list_training_plans;
#[path = "sagemaker/op_list_training_sessions.rs"]
mod op_list_training_sessions;
#[path = "sagemaker/op_list_transform_jobs.rs"]
mod op_list_transform_jobs;
#[path = "sagemaker/op_list_trial_components.rs"]
mod op_list_trial_components;
#[path = "sagemaker/op_list_trials.rs"]
mod op_list_trials;
#[path = "sagemaker/op_list_user_profiles.rs"]
mod op_list_user_profiles;
#[path = "sagemaker/op_list_workforces.rs"]
mod op_list_workforces;
#[path = "sagemaker/op_list_workteams.rs"]
mod op_list_workteams;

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
        "DescribeTrainingPlanExtensionHistory" | "describe_training_plan_extension_history" => true,
        "ListAIBenchmarkJobs" | "list_ai_benchmark_jobs" => true,
        "ListAIRecommendationJobs" | "list_ai_recommendation_jobs" => true,
        "ListAIWorkloadConfigs" | "list_ai_workload_configs" => true,
        "ListActions" | "list_actions" => true,
        "ListAlgorithms" | "list_algorithms" => true,
        "ListAliases" | "list_aliases" => true,
        "ListApps" | "list_apps" => true,
        "ListArtifacts" | "list_artifacts" => true,
        "ListAssociations" | "list_associations" => true,
        "ListAutoMLJobs" | "list_auto_ml_jobs" => true,
        "ListCandidatesForAutoMLJob" | "list_candidates_for_auto_ml_job" => true,
        "ListCapacityReservations" | "list_capacity_reservations" => true,
        "ListClusterEvents" | "list_cluster_events" => true,
        "ListClusterExtensions" | "list_cluster_extensions" => true,
        "ListClusterNodes" | "list_cluster_nodes" => true,
        "ListClusterSchedulerConfigs" | "list_cluster_scheduler_configs" => true,
        "ListClusters" | "list_clusters" => true,
        "ListCodeRepositories" | "list_code_repositories" => true,
        "ListCompilationJobs" | "list_compilation_jobs" => true,
        "ListComputeQuotas" | "list_compute_quotas" => true,
        "ListContexts" | "list_contexts" => true,
        "ListDataQualityJobDefinitions" | "list_data_quality_job_definitions" => true,
        "ListDeviceFleets" | "list_device_fleets" => true,
        "ListDevices" | "list_devices" => true,
        "ListDomains" | "list_domains" => true,
        "ListEdgeDeploymentPlans" | "list_edge_deployment_plans" => true,
        "ListEdgePackagingJobs" | "list_edge_packaging_jobs" => true,
        "ListEndpointConfigs" | "list_endpoint_configs" => true,
        "ListEndpoints" | "list_endpoints" => true,
        "ListExperiments" | "list_experiments" => true,
        "ListFeatureGroups" | "list_feature_groups" => true,
        "ListFlowDefinitions" | "list_flow_definitions" => true,
        "ListGlobalInferenceGateways" | "list_global_inference_gateways" => true,
        "ListHubs" | "list_hubs" => true,
        "ListHumanTaskUis" | "list_human_task_uis" => true,
        "ListHyperParameterTuningJobs" | "list_hyper_parameter_tuning_jobs" => true,
        "ListImageVersions" | "list_image_versions" => true,
        "ListImages" | "list_images" => true,
        "ListInferenceComponents" | "list_inference_components" => true,
        "ListInferenceExperiments" | "list_inference_experiments" => true,
        "ListInferenceGateways" | "list_inference_gateways" => true,
        "ListInferenceRecommendationsJobs" | "list_inference_recommendations_jobs" => true,
        "ListInferenceRouters" | "list_inference_routers" => true,
        "ListLabelingJobs" | "list_labeling_jobs" => true,
        "ListMlflowApps" | "list_mlflow_apps" => true,
        "ListMlflowTrackingServers" | "list_mlflow_tracking_servers" => true,
        "ListModelBiasJobDefinitions" | "list_model_bias_job_definitions" => true,
        "ListModelCardVersions" | "list_model_card_versions" => true,
        "ListModelCards" | "list_model_cards" => true,
        "ListModelExplainabilityJobDefinitions" | "list_model_explainability_job_definitions" => true,
        "ListModelPackageGroups" | "list_model_package_groups" => true,
        "ListModelPackages" | "list_model_packages" => true,
        "ListModelQualityJobDefinitions" | "list_model_quality_job_definitions" => true,
        "ListModels" | "list_models" => true,
        "ListMonitoringSchedules" | "list_monitoring_schedules" => true,
        "ListNotebookInstanceLifecycleConfigs" | "list_notebook_instance_lifecycle_configs" => true,
        "ListNotebookInstances" | "list_notebook_instances" => true,
        "ListOptimizationJobs" | "list_optimization_jobs" => true,
        "ListPartnerApps" | "list_partner_apps" => true,
        "ListPipelines" | "list_pipelines" => true,
        "ListProcessingJobs" | "list_processing_jobs" => true,
        "ListProjects" | "list_projects" => true,
        "ListResourceCatalogs" | "list_resource_catalogs" => true,
        "ListSpaces" | "list_spaces" => true,
        "ListStudioLifecycleConfigs" | "list_studio_lifecycle_configs" => true,
        "ListTags" | "list_tags" => true,
        "ListTrainingJobs" | "list_training_jobs" => true,
        "ListTrainingPlans" | "list_training_plans" => true,
        "ListTrainingSessions" | "list_training_sessions" => true,
        "ListTransformJobs" | "list_transform_jobs" => true,
        "ListTrialComponents" | "list_trial_components" => true,
        "ListTrials" | "list_trials" => true,
        "ListUserProfiles" | "list_user_profiles" => true,
        "ListWorkforces" | "list_workforces" => true,
        "ListWorkteams" | "list_workteams" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeTrainingPlanExtensionHistory" | "describe_training_plan_extension_history" => op_describe_training_plan_extension_history::invoke(context, input).await,
        "ListAIBenchmarkJobs" | "list_ai_benchmark_jobs" => op_list_ai_benchmark_jobs::invoke(context, input).await,
        "ListAIRecommendationJobs" | "list_ai_recommendation_jobs" => op_list_ai_recommendation_jobs::invoke(context, input).await,
        "ListAIWorkloadConfigs" | "list_ai_workload_configs" => op_list_ai_workload_configs::invoke(context, input).await,
        "ListActions" | "list_actions" => op_list_actions::invoke(context, input).await,
        "ListAlgorithms" | "list_algorithms" => op_list_algorithms::invoke(context, input).await,
        "ListAliases" | "list_aliases" => op_list_aliases::invoke(context, input).await,
        "ListApps" | "list_apps" => op_list_apps::invoke(context, input).await,
        "ListArtifacts" | "list_artifacts" => op_list_artifacts::invoke(context, input).await,
        "ListAssociations" | "list_associations" => op_list_associations::invoke(context, input).await,
        "ListAutoMLJobs" | "list_auto_ml_jobs" => op_list_auto_ml_jobs::invoke(context, input).await,
        "ListCandidatesForAutoMLJob" | "list_candidates_for_auto_ml_job" => op_list_candidates_for_auto_ml_job::invoke(context, input).await,
        "ListCapacityReservations" | "list_capacity_reservations" => op_list_capacity_reservations::invoke(context, input).await,
        "ListClusterEvents" | "list_cluster_events" => op_list_cluster_events::invoke(context, input).await,
        "ListClusterExtensions" | "list_cluster_extensions" => op_list_cluster_extensions::invoke(context, input).await,
        "ListClusterNodes" | "list_cluster_nodes" => op_list_cluster_nodes::invoke(context, input).await,
        "ListClusterSchedulerConfigs" | "list_cluster_scheduler_configs" => op_list_cluster_scheduler_configs::invoke(context, input).await,
        "ListClusters" | "list_clusters" => op_list_clusters::invoke(context, input).await,
        "ListCodeRepositories" | "list_code_repositories" => op_list_code_repositories::invoke(context, input).await,
        "ListCompilationJobs" | "list_compilation_jobs" => op_list_compilation_jobs::invoke(context, input).await,
        "ListComputeQuotas" | "list_compute_quotas" => op_list_compute_quotas::invoke(context, input).await,
        "ListContexts" | "list_contexts" => op_list_contexts::invoke(context, input).await,
        "ListDataQualityJobDefinitions" | "list_data_quality_job_definitions" => op_list_data_quality_job_definitions::invoke(context, input).await,
        "ListDeviceFleets" | "list_device_fleets" => op_list_device_fleets::invoke(context, input).await,
        "ListDevices" | "list_devices" => op_list_devices::invoke(context, input).await,
        "ListDomains" | "list_domains" => op_list_domains::invoke(context, input).await,
        "ListEdgeDeploymentPlans" | "list_edge_deployment_plans" => op_list_edge_deployment_plans::invoke(context, input).await,
        "ListEdgePackagingJobs" | "list_edge_packaging_jobs" => op_list_edge_packaging_jobs::invoke(context, input).await,
        "ListEndpointConfigs" | "list_endpoint_configs" => op_list_endpoint_configs::invoke(context, input).await,
        "ListEndpoints" | "list_endpoints" => op_list_endpoints::invoke(context, input).await,
        "ListExperiments" | "list_experiments" => op_list_experiments::invoke(context, input).await,
        "ListFeatureGroups" | "list_feature_groups" => op_list_feature_groups::invoke(context, input).await,
        "ListFlowDefinitions" | "list_flow_definitions" => op_list_flow_definitions::invoke(context, input).await,
        "ListGlobalInferenceGateways" | "list_global_inference_gateways" => op_list_global_inference_gateways::invoke(context, input).await,
        "ListHubs" | "list_hubs" => op_list_hubs::invoke(context, input).await,
        "ListHumanTaskUis" | "list_human_task_uis" => op_list_human_task_uis::invoke(context, input).await,
        "ListHyperParameterTuningJobs" | "list_hyper_parameter_tuning_jobs" => op_list_hyper_parameter_tuning_jobs::invoke(context, input).await,
        "ListImageVersions" | "list_image_versions" => op_list_image_versions::invoke(context, input).await,
        "ListImages" | "list_images" => op_list_images::invoke(context, input).await,
        "ListInferenceComponents" | "list_inference_components" => op_list_inference_components::invoke(context, input).await,
        "ListInferenceExperiments" | "list_inference_experiments" => op_list_inference_experiments::invoke(context, input).await,
        "ListInferenceGateways" | "list_inference_gateways" => op_list_inference_gateways::invoke(context, input).await,
        "ListInferenceRecommendationsJobs" | "list_inference_recommendations_jobs" => op_list_inference_recommendations_jobs::invoke(context, input).await,
        "ListInferenceRouters" | "list_inference_routers" => op_list_inference_routers::invoke(context, input).await,
        "ListLabelingJobs" | "list_labeling_jobs" => op_list_labeling_jobs::invoke(context, input).await,
        "ListMlflowApps" | "list_mlflow_apps" => op_list_mlflow_apps::invoke(context, input).await,
        "ListMlflowTrackingServers" | "list_mlflow_tracking_servers" => op_list_mlflow_tracking_servers::invoke(context, input).await,
        "ListModelBiasJobDefinitions" | "list_model_bias_job_definitions" => op_list_model_bias_job_definitions::invoke(context, input).await,
        "ListModelCardVersions" | "list_model_card_versions" => op_list_model_card_versions::invoke(context, input).await,
        "ListModelCards" | "list_model_cards" => op_list_model_cards::invoke(context, input).await,
        "ListModelExplainabilityJobDefinitions" | "list_model_explainability_job_definitions" => op_list_model_explainability_job_definitions::invoke(context, input).await,
        "ListModelPackageGroups" | "list_model_package_groups" => op_list_model_package_groups::invoke(context, input).await,
        "ListModelPackages" | "list_model_packages" => op_list_model_packages::invoke(context, input).await,
        "ListModelQualityJobDefinitions" | "list_model_quality_job_definitions" => op_list_model_quality_job_definitions::invoke(context, input).await,
        "ListModels" | "list_models" => op_list_models::invoke(context, input).await,
        "ListMonitoringSchedules" | "list_monitoring_schedules" => op_list_monitoring_schedules::invoke(context, input).await,
        "ListNotebookInstanceLifecycleConfigs" | "list_notebook_instance_lifecycle_configs" => op_list_notebook_instance_lifecycle_configs::invoke(context, input).await,
        "ListNotebookInstances" | "list_notebook_instances" => op_list_notebook_instances::invoke(context, input).await,
        "ListOptimizationJobs" | "list_optimization_jobs" => op_list_optimization_jobs::invoke(context, input).await,
        "ListPartnerApps" | "list_partner_apps" => op_list_partner_apps::invoke(context, input).await,
        "ListPipelines" | "list_pipelines" => op_list_pipelines::invoke(context, input).await,
        "ListProcessingJobs" | "list_processing_jobs" => op_list_processing_jobs::invoke(context, input).await,
        "ListProjects" | "list_projects" => op_list_projects::invoke(context, input).await,
        "ListResourceCatalogs" | "list_resource_catalogs" => op_list_resource_catalogs::invoke(context, input).await,
        "ListSpaces" | "list_spaces" => op_list_spaces::invoke(context, input).await,
        "ListStudioLifecycleConfigs" | "list_studio_lifecycle_configs" => op_list_studio_lifecycle_configs::invoke(context, input).await,
        "ListTags" | "list_tags" => op_list_tags::invoke(context, input).await,
        "ListTrainingJobs" | "list_training_jobs" => op_list_training_jobs::invoke(context, input).await,
        "ListTrainingPlans" | "list_training_plans" => op_list_training_plans::invoke(context, input).await,
        "ListTrainingSessions" | "list_training_sessions" => op_list_training_sessions::invoke(context, input).await,
        "ListTransformJobs" | "list_transform_jobs" => op_list_transform_jobs::invoke(context, input).await,
        "ListTrialComponents" | "list_trial_components" => op_list_trial_components::invoke(context, input).await,
        "ListTrials" | "list_trials" => op_list_trials::invoke(context, input).await,
        "ListUserProfiles" | "list_user_profiles" => op_list_user_profiles::invoke(context, input).await,
        "ListWorkforces" | "list_workforces" => op_list_workforces::invoke(context, input).await,
        "ListWorkteams" | "list_workteams" => op_list_workteams::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sagemaker"))),
    }
}
