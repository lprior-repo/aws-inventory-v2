use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "application_signals/op_create_service_level_objective.rs"]
mod op_create_service_level_objective;

fn client(context: &Context) -> Result<aws_sdk_applicationsignals::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_applicationsignals::Client>("aws_sdk_applicationsignals", context.max_body_bytes(), || {
        let config = aws_sdk_applicationsignals::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_applicationsignals::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateServiceLevelObjective" | "create_service_level_objective")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateServiceLevelObjective" | "create_service_level_objective" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_service_level_objective::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "application-signals"))),
    }
}
