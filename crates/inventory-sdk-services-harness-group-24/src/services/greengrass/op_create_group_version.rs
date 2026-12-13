use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_string_5f5f737472696e67_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("__string")) } }
pub(super) fn convert_create_group_version(output: &aws_sdk_greengrass::operation::create_group_version::CreateGroupVersionOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    inventory_core::record::Record::encode_text_fields(&[
        { let id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.arn.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
        { let id = inventory_core::record::FieldId::new(6006).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.creation_timestamp.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
        { let id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.id.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
        { let id = inventory_core::record::FieldId::new(29780).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?; (id, output.version.as_deref().filter(|_| !exclusions.contains(id) && !excluded_fields.contains(&id.value()))) },
    ]).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_group_version();
let fields = inventory_sdk_runtime::operation_input_fields_sorted(&input, &[1170, 5211, 5647, 7794, 11183, 11614, 15380, 22320, 26648])?;
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1170).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_amzn_client_token(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5211).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_connector_definition_version_arn(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5647).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_core_definition_version_arn(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7794).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_device_definition_version_arn(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11183).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_function_definition_version_arn(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11614).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_group_id(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => return Err(input_value_error("missing required field GroupId")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15380).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_logger_definition_version_arn(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(22320).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_resource_definition_version_arn(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26648).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_subscription_definition_version_arn(Some(convert_string_5f5f737472696e67_8(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    capture.finish_page(|| convert_create_group_version(&output, &context.exclusions()))
}
