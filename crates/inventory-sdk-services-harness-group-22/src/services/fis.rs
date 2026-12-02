use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "fis/op_create_experiment_template.rs"]
mod op_create_experiment_template;
#[path = "fis/op_start_experiment.rs"]
mod op_start_experiment;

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
    matches!(operation, "CreateExperimentTemplate" | "create_experiment_template" | "StartExperiment" | "start_experiment")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateExperimentTemplate" | "create_experiment_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_experiment_template::invoke(context, input)); future.await }
        "StartExperiment" | "start_experiment" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_experiment::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "fis"))),
    }
}
