use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};


pub(super) fn convert_get_dashboard(output: &aws_sdk_cloudwatch::operation::get_dashboard::GetDashboardOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    inventory_core::record::Record::encode_text_fields(&[
        { let id = inventory_core::record::FieldId::new(6550).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.dashboard_arn.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
        { let id = inventory_core::record::FieldId::new(6552).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.dashboard_body.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
        { let id = inventory_core::record::FieldId::new(6559).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.dashboard_name.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
    ]).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.get_dashboard();
let builder = match inventory_sdk_runtime::operation_text_input(input, 6559, "DashboardName")? { Some(value) => builder.set_dashboard_name(Some(value)), None => return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("missing required field DashboardName")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    capture.finish_page(|| convert_get_dashboard(&output, &context.exclusions()))
}
