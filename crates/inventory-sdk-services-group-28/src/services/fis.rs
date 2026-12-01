use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "fis/op_list_experiment_target_account_configurations.rs"]
mod op_list_experiment_target_account_configurations;
#[path = "fis/op_list_experiment_templates.rs"]
mod op_list_experiment_templates;
#[path = "fis/op_list_experiments.rs"]
mod op_list_experiments;
#[path = "fis/op_list_target_account_configurations.rs"]
mod op_list_target_account_configurations;

fn client(context: &Context) -> Result<aws_sdk_fis::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_fis::Client>("aws_sdk_fis", context.max_body_bytes(), || {
        let config = aws_sdk_fis::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_fis::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListExperimentTargetAccountConfigurations" | "list_experiment_target_account_configurations" => true,
        "ListExperimentTemplates" | "list_experiment_templates" => true,
        "ListExperiments" | "list_experiments" => true,
        "ListTargetAccountConfigurations" | "list_target_account_configurations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListExperimentTargetAccountConfigurations" | "list_experiment_target_account_configurations" => op_list_experiment_target_account_configurations::invoke(context, input).await,
        "ListExperimentTemplates" | "list_experiment_templates" => op_list_experiment_templates::invoke(context, input).await,
        "ListExperiments" | "list_experiments" => op_list_experiments::invoke(context, input).await,
        "ListTargetAccountConfigurations" | "list_target_account_configurations" => op_list_target_account_configurations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "fis"))),
    }
}
