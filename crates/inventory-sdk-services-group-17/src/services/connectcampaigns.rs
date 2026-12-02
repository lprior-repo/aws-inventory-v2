use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "connectcampaigns/op_describe_campaign.rs"]
mod op_describe_campaign;
#[path = "connectcampaigns/op_list_campaigns.rs"]
mod op_list_campaigns;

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
    matches!(operation, "DescribeCampaign" | "describe_campaign" | "ListCampaigns" | "list_campaigns")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeCampaign" | "describe_campaign" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_campaign::invoke(context, input)); future.await }
        "ListCampaigns" | "list_campaigns" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_campaigns::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connectcampaigns"))),
    }
}
