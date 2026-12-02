use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "endusermessaging/op_list_brand_profile_attributes.rs"]
mod op_list_brand_profile_attributes;
#[path = "endusermessaging/op_list_brand_profiles.rs"]
mod op_list_brand_profiles;
#[path = "endusermessaging/op_list_jobs.rs"]
mod op_list_jobs;
#[path = "endusermessaging/op_list_registrations_from_brand_profile.rs"]
mod op_list_registrations_from_brand_profile;

fn client(context: &Context) -> Result<aws_sdk_endusermessaging::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_endusermessaging::Client>("aws_sdk_endusermessaging", context.max_body_bytes(), || {
        let config = aws_sdk_endusermessaging::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_endusermessaging::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListBrandProfileAttributes" | "list_brand_profile_attributes" | "ListBrandProfiles" | "list_brand_profiles" | "ListJobs" | "list_jobs" | "ListRegistrationsFromBrandProfile" | "list_registrations_from_brand_profile")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBrandProfileAttributes" | "list_brand_profile_attributes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_brand_profile_attributes::invoke(context, input)); future.await }
        "ListBrandProfiles" | "list_brand_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_brand_profiles::invoke(context, input)); future.await }
        "ListJobs" | "list_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_jobs::invoke(context, input)); future.await }
        "ListRegistrationsFromBrandProfile" | "list_registrations_from_brand_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_registrations_from_brand_profile::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "endusermessaging"))),
    }
}
