use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "partnercentral_revenue_measurement/op_create_marketplace_revenue_share.rs"]
mod op_create_marketplace_revenue_share;

fn client(context: &Context) -> Result<aws_sdk_partnercentralrevenuemeasurement::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_partnercentralrevenuemeasurement::Client>("aws_sdk_partnercentralrevenuemeasurement", context.max_body_bytes(), || {
        let config = aws_sdk_partnercentralrevenuemeasurement::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_partnercentralrevenuemeasurement::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateMarketplaceRevenueShare" | "create_marketplace_revenue_share")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateMarketplaceRevenueShare" | "create_marketplace_revenue_share" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_marketplace_revenue_share::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "partnercentral-revenue-measurement"))),
    }
}
