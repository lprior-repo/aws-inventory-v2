use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "partnercentral_revenue_measurement/op_list_marketplace_revenue_shares.rs"]
mod op_list_marketplace_revenue_shares;
#[path = "partnercentral_revenue_measurement/op_list_revenue_attributions.rs"]
mod op_list_revenue_attributions;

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
    match operation {
        "ListMarketplaceRevenueShares" | "list_marketplace_revenue_shares" => true,
        "ListRevenueAttributions" | "list_revenue_attributions" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListMarketplaceRevenueShares" | "list_marketplace_revenue_shares" => op_list_marketplace_revenue_shares::invoke(context, input).await,
        "ListRevenueAttributions" | "list_revenue_attributions" => op_list_revenue_attributions::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "partnercentral-revenue-measurement"))),
    }
}
