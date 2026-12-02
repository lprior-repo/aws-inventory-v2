use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "connectcampaigns/op_create_campaign.rs"]
mod op_create_campaign;
#[path = "connectcampaigns/op_start_instance_onboarding_job.rs"]
mod op_start_instance_onboarding_job;

fn client(context: &Context) -> Result<aws_sdk_connectcampaigns::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_connectcampaigns::Client>("aws_sdk_connectcampaigns", context.max_body_bytes(), || {
        let config = aws_sdk_connectcampaigns::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_connectcampaigns::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateCampaign" | "create_campaign" | "StartInstanceOnboardingJob" | "start_instance_onboarding_job")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCampaign" | "create_campaign" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_campaign::invoke(context, input)); future.await }
        "StartInstanceOnboardingJob" | "start_instance_onboarding_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_instance_onboarding_job::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connectcampaigns"))),
    }
}
