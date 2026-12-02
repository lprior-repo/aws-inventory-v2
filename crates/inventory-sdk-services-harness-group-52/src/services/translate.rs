use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "translate/op_import_terminology.rs"]
mod op_import_terminology;

fn client(context: &Context) -> Result<aws_sdk_translate::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_translate::Client>("aws_sdk_translate", context.max_body_bytes(), || {
        let config = aws_sdk_translate::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_translate::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ImportTerminology" | "import_terminology")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ImportTerminology" | "import_terminology" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_import_terminology::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "translate"))),
    }
}
