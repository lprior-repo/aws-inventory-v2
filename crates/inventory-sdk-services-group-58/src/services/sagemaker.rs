use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeTrainingPlanExtensionHistory" | "describe_training_plan_extension_history" | "ListAIBenchmarkJobs" | "list_ai_benchmark_jobs" | "ListAIRecommendationJobs" | "list_ai_recommendation_jobs" | "ListAIWorkloadConfigs" | "list_ai_workload_configs" | "ListActions" | "list_actions" | "ListAlgorithms" | "list_algorithms" | "ListAliases" | "list_aliases" | "ListApps" | "list_apps" | "ListArtifacts" | "list_artifacts" | "ListAssociations" | "list_associations" | "ListAutoMLJobs" | "list_auto_ml_jobs" | "ListCandidatesForAutoMLJob" | "list_candidates_for_auto_ml_job" | "ListCapacityReservations" | "list_capacity_reservations" | "ListClusterEvents" | "list_cluster_events" | "ListClusterExtensions" | "list_cluster_extensions" | "ListClusterNodes" | "list_cluster_nodes" | "ListClusterSchedulerConfigs" | "list_cluster_scheduler_configs" | "ListClusters" | "list_clusters" | "ListCodeRepositories" | "list_code_repositories" | "ListCompilationJobs" | "list_compilation_jobs" | "ListComputeQuotas" | "list_compute_quotas" | "ListContexts" | "list_contexts" | "ListDataQualityJobDefinitions" | "list_data_quality_job_definitions" | "ListDeviceFleets" | "list_device_fleets" | "ListDevices" | "list_devices" | "ListDomains" | "list_domains" | "ListEdgeDeploymentPlans" | "list_edge_deployment_plans" | "ListEdgePackagingJobs" | "list_edge_packaging_jobs" | "ListEndpointConfigs" | "list_endpoint_configs" | "ListEndpoints" | "list_endpoints" | "ListExperiments" | "list_experiments" | "ListFeatureGroups" | "list_feature_groups" | "ListFlowDefinitions" | "list_flow_definitions" | "ListGlobalInferenceGateways" | "list_global_inference_gateways" | "ListHubs" | "list_hubs" | "ListHumanTaskUis" | "list_human_task_uis" | "ListHyperParameterTuningJobs" | "list_hyper_parameter_tuning_jobs" | "ListImageVersions" | "list_image_versions" | "ListImages" | "list_images" | "ListInferenceComponents" | "list_inference_components" | "ListInferenceExperiments" | "list_inference_experiments" | "ListInferenceGateways" | "list_inference_gateways" | "ListInferenceRecommendationsJobs" | "list_inference_recommendations_jobs" | "ListInferenceRouters" | "list_inference_routers" | "ListLabelingJobs" | "list_labeling_jobs" | "ListMlflowApps" | "list_mlflow_apps" | "ListMlflowTrackingServers" | "list_mlflow_tracking_servers" | "ListModelBiasJobDefinitions" | "list_model_bias_job_definitions" | "ListModelCardVersions" | "list_model_card_versions" | "ListModelCards" | "list_model_cards" | "ListModelExplainabilityJobDefinitions" | "list_model_explainability_job_definitions" | "ListModelPackageGroups" | "list_model_package_groups" | "ListModelPackages" | "list_model_packages" | "ListModelQualityJobDefinitions" | "list_model_quality_job_definitions" | "ListModels" | "list_models" | "ListMonitoringSchedules" | "list_monitoring_schedules" | "ListNotebookInstanceLifecycleConfigs" | "list_notebook_instance_lifecycle_configs" | "ListNotebookInstances" | "list_notebook_instances" | "ListOptimizationJobs" | "list_optimization_jobs" | "ListPartnerApps" | "list_partner_apps" | "ListPipelines" | "list_pipelines" | "ListProcessingJobs" | "list_processing_jobs" | "ListProjects" | "list_projects" | "ListResourceCatalogs" | "list_resource_catalogs" | "ListSpaces" | "list_spaces" | "ListStudioLifecycleConfigs" | "list_studio_lifecycle_configs" | "ListTags" | "list_tags" | "ListTrainingJobs" | "list_training_jobs" | "ListTrainingPlans" | "list_training_plans" | "ListTrainingSessions" | "list_training_sessions" | "ListTransformJobs" | "list_transform_jobs" | "ListTrialComponents" | "list_trial_components" | "ListTrials" | "list_trials" | "ListUserProfiles" | "list_user_profiles" | "ListWorkforces" | "list_workforces" | "ListWorkteams" | "list_workteams")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeTrainingPlanExtensionHistory" | "describe_training_plan_extension_history" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_training_plan_extension_history::invoke(context, input)); future.await }
        "ListAIBenchmarkJobs" | "list_ai_benchmark_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ai_benchmark_jobs::invoke(context, input)); future.await }
        "ListAIRecommendationJobs" | "list_ai_recommendation_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ai_recommendation_jobs::invoke(context, input)); future.await }
        "ListAIWorkloadConfigs" | "list_ai_workload_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ai_workload_configs::invoke(context, input)); future.await }
        "ListActions" | "list_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_actions::invoke(context, input)); future.await }
        "ListAlgorithms" | "list_algorithms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_algorithms::invoke(context, input)); future.await }
        "ListAliases" | "list_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_aliases::invoke(context, input)); future.await }
        "ListApps" | "list_apps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_apps::invoke(context, input)); future.await }
        "ListArtifacts" | "list_artifacts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_artifacts::invoke(context, input)); future.await }
        "ListAssociations" | "list_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_associations::invoke(context, input)); future.await }
        "ListAutoMLJobs" | "list_auto_ml_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_auto_ml_jobs::invoke(context, input)); future.await }
        "ListCandidatesForAutoMLJob" | "list_candidates_for_auto_ml_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_candidates_for_auto_ml_job::invoke(context, input)); future.await }
        "ListCapacityReservations" | "list_capacity_reservations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_capacity_reservations::invoke(context, input)); future.await }
        "ListClusterEvents" | "list_cluster_events" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cluster_events::invoke(context, input)); future.await }
        "ListClusterExtensions" | "list_cluster_extensions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cluster_extensions::invoke(context, input)); future.await }
        "ListClusterNodes" | "list_cluster_nodes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cluster_nodes::invoke(context, input)); future.await }
        "ListClusterSchedulerConfigs" | "list_cluster_scheduler_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cluster_scheduler_configs::invoke(context, input)); future.await }
        "ListClusters" | "list_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_clusters::invoke(context, input)); future.await }
        "ListCodeRepositories" | "list_code_repositories" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_code_repositories::invoke(context, input)); future.await }
        "ListCompilationJobs" | "list_compilation_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_compilation_jobs::invoke(context, input)); future.await }
        "ListComputeQuotas" | "list_compute_quotas" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_compute_quotas::invoke(context, input)); future.await }
        "ListContexts" | "list_contexts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_contexts::invoke(context, input)); future.await }
        "ListDataQualityJobDefinitions" | "list_data_quality_job_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_quality_job_definitions::invoke(context, input)); future.await }
        "ListDeviceFleets" | "list_device_fleets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_device_fleets::invoke(context, input)); future.await }
        "ListDevices" | "list_devices" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_devices::invoke(context, input)); future.await }
        "ListDomains" | "list_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domains::invoke(context, input)); future.await }
        "ListEdgeDeploymentPlans" | "list_edge_deployment_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_edge_deployment_plans::invoke(context, input)); future.await }
        "ListEdgePackagingJobs" | "list_edge_packaging_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_edge_packaging_jobs::invoke(context, input)); future.await }
        "ListEndpointConfigs" | "list_endpoint_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_endpoint_configs::invoke(context, input)); future.await }
        "ListEndpoints" | "list_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_endpoints::invoke(context, input)); future.await }
        "ListExperiments" | "list_experiments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_experiments::invoke(context, input)); future.await }
        "ListFeatureGroups" | "list_feature_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_feature_groups::invoke(context, input)); future.await }
        "ListFlowDefinitions" | "list_flow_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_flow_definitions::invoke(context, input)); future.await }
        "ListGlobalInferenceGateways" | "list_global_inference_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_global_inference_gateways::invoke(context, input)); future.await }
        "ListHubs" | "list_hubs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_hubs::invoke(context, input)); future.await }
        "ListHumanTaskUis" | "list_human_task_uis" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_human_task_uis::invoke(context, input)); future.await }
        "ListHyperParameterTuningJobs" | "list_hyper_parameter_tuning_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_hyper_parameter_tuning_jobs::invoke(context, input)); future.await }
        "ListImageVersions" | "list_image_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_image_versions::invoke(context, input)); future.await }
        "ListImages" | "list_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_images::invoke(context, input)); future.await }
        "ListInferenceComponents" | "list_inference_components" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_inference_components::invoke(context, input)); future.await }
        "ListInferenceExperiments" | "list_inference_experiments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_inference_experiments::invoke(context, input)); future.await }
        "ListInferenceGateways" | "list_inference_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_inference_gateways::invoke(context, input)); future.await }
        "ListInferenceRecommendationsJobs" | "list_inference_recommendations_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_inference_recommendations_jobs::invoke(context, input)); future.await }
        "ListInferenceRouters" | "list_inference_routers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_inference_routers::invoke(context, input)); future.await }
        "ListLabelingJobs" | "list_labeling_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_labeling_jobs::invoke(context, input)); future.await }
        "ListMlflowApps" | "list_mlflow_apps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_mlflow_apps::invoke(context, input)); future.await }
        "ListMlflowTrackingServers" | "list_mlflow_tracking_servers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_mlflow_tracking_servers::invoke(context, input)); future.await }
        "ListModelBiasJobDefinitions" | "list_model_bias_job_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_bias_job_definitions::invoke(context, input)); future.await }
        "ListModelCardVersions" | "list_model_card_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_card_versions::invoke(context, input)); future.await }
        "ListModelCards" | "list_model_cards" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_cards::invoke(context, input)); future.await }
        "ListModelExplainabilityJobDefinitions" | "list_model_explainability_job_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_explainability_job_definitions::invoke(context, input)); future.await }
        "ListModelPackageGroups" | "list_model_package_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_package_groups::invoke(context, input)); future.await }
        "ListModelPackages" | "list_model_packages" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_packages::invoke(context, input)); future.await }
        "ListModelQualityJobDefinitions" | "list_model_quality_job_definitions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_model_quality_job_definitions::invoke(context, input)); future.await }
        "ListModels" | "list_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_models::invoke(context, input)); future.await }
        "ListMonitoringSchedules" | "list_monitoring_schedules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_monitoring_schedules::invoke(context, input)); future.await }
        "ListNotebookInstanceLifecycleConfigs" | "list_notebook_instance_lifecycle_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_notebook_instance_lifecycle_configs::invoke(context, input)); future.await }
        "ListNotebookInstances" | "list_notebook_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_notebook_instances::invoke(context, input)); future.await }
        "ListOptimizationJobs" | "list_optimization_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_optimization_jobs::invoke(context, input)); future.await }
        "ListPartnerApps" | "list_partner_apps" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_partner_apps::invoke(context, input)); future.await }
        "ListPipelines" | "list_pipelines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_pipelines::invoke(context, input)); future.await }
        "ListProcessingJobs" | "list_processing_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_processing_jobs::invoke(context, input)); future.await }
        "ListProjects" | "list_projects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_projects::invoke(context, input)); future.await }
        "ListResourceCatalogs" | "list_resource_catalogs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_catalogs::invoke(context, input)); future.await }
        "ListSpaces" | "list_spaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_spaces::invoke(context, input)); future.await }
        "ListStudioLifecycleConfigs" | "list_studio_lifecycle_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_studio_lifecycle_configs::invoke(context, input)); future.await }
        "ListTags" | "list_tags" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags::invoke(context, input)); future.await }
        "ListTrainingJobs" | "list_training_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_training_jobs::invoke(context, input)); future.await }
        "ListTrainingPlans" | "list_training_plans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_training_plans::invoke(context, input)); future.await }
        "ListTrainingSessions" | "list_training_sessions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_training_sessions::invoke(context, input)); future.await }
        "ListTransformJobs" | "list_transform_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_transform_jobs::invoke(context, input)); future.await }
        "ListTrialComponents" | "list_trial_components" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trial_components::invoke(context, input)); future.await }
        "ListTrials" | "list_trials" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trials::invoke(context, input)); future.await }
        "ListUserProfiles" | "list_user_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_user_profiles::invoke(context, input)); future.await }
        "ListWorkforces" | "list_workforces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workforces::invoke(context, input)); future.await }
        "ListWorkteams" | "list_workteams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workteams::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sagemaker"))),
    }
}
