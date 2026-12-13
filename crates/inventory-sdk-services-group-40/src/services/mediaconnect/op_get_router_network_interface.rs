use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};


pub(super) fn convert_get_router_network_interface(output: &aws_sdk_mediaconnect::operation::get_router_network_interface::GetRouterNetworkInterfaceOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(23028).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.router_network_interface.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_004::convert_shape_0155(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.get_router_network_interface();
let builder = match inventory_sdk_runtime::operation_text_input(input, 1663, "RouterNetworkInterfaceArn")? { Some(value) => builder.set_arn(Some(value)), None => return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("missing required field Arn")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    capture.finish_page(|| convert_get_router_network_interface(&output, &context.exclusions()))
}
