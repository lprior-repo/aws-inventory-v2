use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "chime_sdk_meetings/op_create_meeting.rs"]
mod op_create_meeting;

fn client(context: &Context) -> Result<aws_sdk_chimesdkmeetings::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_chimesdkmeetings::Client>("aws_sdk_chimesdkmeetings", context.max_body_bytes(), || {
        let config = aws_sdk_chimesdkmeetings::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_chimesdkmeetings::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateMeeting" | "create_meeting")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateMeeting" | "create_meeting" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_meeting::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "chime-sdk-meetings"))),
    }
}
