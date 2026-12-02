use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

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
    matches!(operation, "CreateInvoiceUnit" | "create_invoice_unit" | "CreateProcurementPortalPreference" | "create_procurement_portal_preference")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateInvoiceUnit" | "create_invoice_unit" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_invoice_unit::invoke(context, input)); future.await }
        "CreateProcurementPortalPreference" | "create_procurement_portal_preference" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_procurement_portal_preference::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "invoicing"))),
    }
}
