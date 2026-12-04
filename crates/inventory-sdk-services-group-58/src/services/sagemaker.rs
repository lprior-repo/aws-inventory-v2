use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_training_plan_extension_history;
mod op_list_ai_benchmark_jobs;
mod op_list_ai_recommendation_jobs;
mod op_list_ai_workload_configs;
mod op_list_actions;
mod op_list_algorithms;
mod op_list_aliases;
mod op_list_apps;
mod op_list_artifacts;
mod op_list_associations;
mod op_list_auto_ml_jobs;
mod op_list_candidates_for_auto_ml_job;
mod op_list_capacity_reservations;
mod op_list_cluster_events;
mod op_list_cluster_extensions;
mod op_list_cluster_nodes;
mod op_list_cluster_scheduler_configs;
mod op_list_clusters;
mod op_list_code_repositories;
mod op_list_compilation_jobs;
mod op_list_compute_quotas;
mod op_list_contexts;
mod op_list_data_quality_job_definitions;
mod op_list_device_fleets;
mod op_list_devices;
mod op_list_domains;
mod op_list_edge_deployment_plans;
mod op_list_edge_packaging_jobs;
mod op_list_endpoint_configs;
mod op_list_endpoints;
mod op_list_experiments;
mod op_list_feature_groups;
mod op_list_flow_definitions;
mod op_list_global_inference_gateways;
mod op_list_hubs;
mod op_list_human_task_uis;
mod op_list_hyper_parameter_tuning_jobs;
mod op_list_image_versions;
mod op_list_images;
mod op_list_inference_components;
mod op_list_inference_experiments;
mod op_list_inference_gateways;
mod op_list_inference_recommendations_jobs;
mod op_list_inference_routers;
mod op_list_labeling_jobs;
mod op_list_mlflow_apps;
mod op_list_mlflow_tracking_servers;
mod op_list_model_bias_job_definitions;
mod op_list_model_card_versions;
mod op_list_model_cards;
mod op_list_model_explainability_job_definitions;
mod op_list_model_package_groups;
mod op_list_model_packages;
mod op_list_model_quality_job_definitions;
mod op_list_models;
mod op_list_monitoring_schedules;
mod op_list_notebook_instance_lifecycle_configs;
mod op_list_notebook_instances;
mod op_list_optimization_jobs;
mod op_list_partner_apps;
mod op_list_pipelines;
mod op_list_processing_jobs;
mod op_list_projects;
mod op_list_resource_catalogs;
mod op_list_spaces;
mod op_list_studio_lifecycle_configs;
mod op_list_tags;
mod op_list_training_jobs;
mod op_list_training_plans;
mod op_list_training_sessions;
mod op_list_transform_jobs;
mod op_list_trial_components;
mod op_list_trials;
mod op_list_user_profiles;
mod op_list_workforces;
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
