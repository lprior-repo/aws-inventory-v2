use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "invoicing/op_create_invoice_unit.rs"]
mod op_create_invoice_unit;
#[path = "invoicing/op_create_procurement_portal_preference.rs"]
mod op_create_procurement_portal_preference;

fn client(context: &Context) -> Result<aws_sdk_invoicing::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_invoicing::Client>("aws_sdk_invoicing", context.max_body_bytes(), || {
        let config = aws_sdk_invoicing::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_invoicing::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateInvoiceUnit" | "create_invoice_unit" => true,
        "CreateProcurementPortalPreference" | "create_procurement_portal_preference" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateInvoiceUnit" | "create_invoice_unit" => op_create_invoice_unit::invoke(context, input).await,
        "CreateProcurementPortalPreference" | "create_procurement_portal_preference" => op_create_procurement_portal_preference::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "invoicing"))),
    }
}
