use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "healthlake/op_create_data_transformation_profile.rs"]
mod op_create_data_transformation_profile;
#[path = "healthlake/op_create_fhir_datastore.rs"]
mod op_create_fhir_datastore;
#[path = "healthlake/op_publish_data_transformation_profile.rs"]
mod op_publish_data_transformation_profile;

fn client(context: &Context) -> Result<aws_sdk_healthlake::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_healthlake::Client>("aws_sdk_healthlake", context.max_body_bytes(), || {
        let config = aws_sdk_healthlake::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_healthlake::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateDataTransformationProfile" | "create_data_transformation_profile" => true,
        "CreateFHIRDatastore" | "create_fhir_datastore" => true,
        "PublishDataTransformationProfile" | "publish_data_transformation_profile" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDataTransformationProfile" | "create_data_transformation_profile" => op_create_data_transformation_profile::invoke(context, input).await,
        "CreateFHIRDatastore" | "create_fhir_datastore" => op_create_fhir_datastore::invoke(context, input).await,
        "PublishDataTransformationProfile" | "publish_data_transformation_profile" => op_publish_data_transformation_profile::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "healthlake"))),
    }
}
