use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "payments/op_list_payment_instruments.rs"]
mod op_list_payment_instruments;

fn client(context: &Context) -> Result<aws_sdk_payments::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_payments::Client>("aws_sdk_payments", context.max_body_bytes(), || {
        let config = aws_sdk_payments::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_payments::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListPaymentInstruments" | "list_payment_instruments")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListPaymentInstruments" | "list_payment_instruments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_payment_instruments::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "payments"))),
    }
}
