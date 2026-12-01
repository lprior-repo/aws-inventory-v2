use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "elastic_beanstalk/op_create_application.rs"]
mod op_create_application;
#[path = "elastic_beanstalk/op_create_application_version.rs"]
mod op_create_application_version;
#[path = "elastic_beanstalk/op_create_environment.rs"]
mod op_create_environment;
#[path = "elastic_beanstalk/op_list_available_solution_stacks.rs"]
mod op_list_available_solution_stacks;

fn client(context: &Context) -> Result<aws_sdk_elasticbeanstalk::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elasticbeanstalk::Client>("aws_sdk_elasticbeanstalk", context.max_body_bytes(), || {
        let config = aws_sdk_elasticbeanstalk::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elasticbeanstalk::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateApplication" | "create_application" => true,
        "CreateApplicationVersion" | "create_application_version" => true,
        "CreateEnvironment" | "create_environment" => true,
        "ListAvailableSolutionStacks" | "list_available_solution_stacks" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "CreateApplicationVersion" | "create_application_version" => op_create_application_version::invoke(context, input).await,
        "CreateEnvironment" | "create_environment" => op_create_environment::invoke(context, input).await,
        "ListAvailableSolutionStacks" | "list_available_solution_stacks" => op_list_available_solution_stacks::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elastic-beanstalk"))),
    }
}
