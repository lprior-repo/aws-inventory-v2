use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "healthlake/op_describe_fhir_datastore.rs"]
mod op_describe_fhir_datastore;
#[path = "healthlake/op_list_data_transformation_profile_versions.rs"]
mod op_list_data_transformation_profile_versions;
#[path = "healthlake/op_list_data_transformation_profiles.rs"]
mod op_list_data_transformation_profiles;
#[path = "healthlake/op_list_fhir_datastores.rs"]
mod op_list_fhir_datastores;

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
    matches!(operation, "DescribeFHIRDatastore" | "describe_fhir_datastore" | "ListDataTransformationProfileVersions" | "list_data_transformation_profile_versions" | "ListDataTransformationProfiles" | "list_data_transformation_profiles" | "ListFHIRDatastores" | "list_fhir_datastores")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeFHIRDatastore" | "describe_fhir_datastore" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fhir_datastore::invoke(context, input)); future.await }
        "ListDataTransformationProfileVersions" | "list_data_transformation_profile_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_transformation_profile_versions::invoke(context, input)); future.await }
        "ListDataTransformationProfiles" | "list_data_transformation_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_transformation_profiles::invoke(context, input)); future.await }
        "ListFHIRDatastores" | "list_fhir_datastores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_fhir_datastores::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "healthlake"))),
    }
}
