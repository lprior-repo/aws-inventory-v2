use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListExperimentTargetAccountConfigurations" | "list_experiment_target_account_configurations" | "ListExperimentTemplates" | "list_experiment_templates" | "ListExperiments" | "list_experiments" | "ListTargetAccountConfigurations" | "list_target_account_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListExperimentTargetAccountConfigurations" | "list_experiment_target_account_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_experiment_target_account_configurations::invoke(context, input)); future.await }
        "ListExperimentTemplates" | "list_experiment_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_experiment_templates::invoke(context, input)); future.await }
        "ListExperiments" | "list_experiments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_experiments::invoke(context, input)); future.await }
        "ListTargetAccountConfigurations" | "list_target_account_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_target_account_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "fis"))),
    }
}
