use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};


pub(super) fn convert_list_tags_for_resource(output: &aws_sdk_timestreamwrite::operation::list_tags_for_resource::ListTagsForResourceOutput, exclusions: &inventory_core::record::MemberExclusions, presence: &inventory_sdk_runtime::WirePresence) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    if presence.contains("Tags") {
        let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
        if let Some(member) = output.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_001::convert_shape_0047(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context).await?;
    let builder = client.list_tags_for_resource();
let builder = match inventory_sdk_runtime::operation_text_input(input, 22260, "AmazonResourceName")? { Some(value) => builder.set_resource_arn(Some(value)), None => return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("missing required field ResourceARN")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let (presence, presence_interceptor) = inventory_sdk_runtime::wire_presence(inventory_sdk_runtime::WireProtocol::Json, &["Tags"]);
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).interceptor(presence_interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    capture.finish_page(|| convert_list_tags_for_resource(&output, &context.exclusions(), &presence))
}
