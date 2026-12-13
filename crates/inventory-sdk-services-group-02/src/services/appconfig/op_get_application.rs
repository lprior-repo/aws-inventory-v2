use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};


pub(super) fn convert_get_application(output: &aws_sdk_appconfig::operation::get_application::GetApplicationOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    inventory_core::record::Record::encode_text_fields(&[
        { let id = inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.description.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
        { let id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.id.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
        { let id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.name.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
    ]).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.get_application();
let builder = match inventory_sdk_runtime::operation_text_input(input, 1446, "Name")? { Some(value) => builder.set_application_id(Some(value)), None => return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("missing required field ApplicationId")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    capture.finish_page(|| convert_get_application(&output, &context.exclusions()))
}
