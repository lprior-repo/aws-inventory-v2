use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clienttoken_436c69656e74546f6b656e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientToken")) } }
fn convert_directoryalias_4469726563746f7279416c696173_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DirectoryAlias")) } }
fn convert_directoryid_4469726563746f72794964_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DirectoryId")) } }
fn convert_directorytype_4469726563746f727954797065_13(value: &inventory_core::record::Value) -> Result<aws_sdk_connect::types::DirectoryType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_connect::types::DirectoryType::from(value.as_str())), _ => Err(input_value_error("DirectoryType")) } }
fn convert_inboundcallsenabled_496e626f756e6443616c6c73456e61626c6564_19(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("InboundCallsEnabled")) } }
fn convert_outboundcallsenabled_4f7574626f756e6443616c6c73456e61626c6564_20(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("OutboundCallsEnabled")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
pub(super) fn convert_create_instance(output: &aws_sdk_connect::operation::create_instance::CreateInstanceOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.arn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_instance();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4299, 7932, 12358, 12646, 13159, 18496, 27120];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_clienttoken_436c69656e74546f6b656e_11(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7932).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_directory_id(Some(convert_directoryid_4469726563746f72794964_11(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identity_management_type(Some(convert_directorytype_4469726563746f727954797065_13(field_value)?)), None => return Err(input_value_error("missing required field IdentityManagementType")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12646).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_inbound_calls_enabled(Some(convert_inboundcallsenabled_496e626f756e6443616c6c73456e61626c6564_19(field_value)?)), None => return Err(input_value_error("missing required field InboundCallsEnabled")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13159).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_instance_alias(Some(convert_directoryalias_4469726563746f7279416c696173_14(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18496).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_outbound_calls_enabled(Some(convert_outboundcallsenabled_4f7574626f756e6443616c6c73456e61626c6564_20(field_value)?)), None => return Err(input_value_error("missing required field OutboundCallsEnabled")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_instance(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
