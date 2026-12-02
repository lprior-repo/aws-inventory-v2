use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "invoicing/op_list_invoice_units.rs"]
mod op_list_invoice_units;
#[path = "invoicing/op_list_procurement_portal_preferences.rs"]
mod op_list_procurement_portal_preferences;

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
    matches!(operation, "ListInvoiceUnits" | "list_invoice_units" | "ListProcurementPortalPreferences" | "list_procurement_portal_preferences")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListInvoiceUnits" | "list_invoice_units" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_invoice_units::invoke(context, input)); future.await }
        "ListProcurementPortalPreferences" | "list_procurement_portal_preferences" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_procurement_portal_preferences::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "invoicing"))),
    }
}
