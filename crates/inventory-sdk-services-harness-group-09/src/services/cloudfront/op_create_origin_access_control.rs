use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_originaccesscontrolconfig_4f726967696e416363657373436f6e74726f6c436f6e666967_25(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudfront::types::OriginAccessControlConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[7534, 17136, 18397, 25016, 25027]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_cloudfront::types::OriginAccessControlConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_string_737472696e67_6(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_string_737472696e67_6(field_value)?)), None => return Err(input_value_error("missing required field Name")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18397).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_origin_access_control_origin_type(Some(convert_originaccesscontrolorigintypes_4f726967696e416363657373436f6e74726f6c4f726967696e5479706573_30(field_value)?)), None => return Err(input_value_error("missing required field OriginAccessControlOriginType")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25016).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_signing_behavior(Some(convert_originaccesscontrolsigningbehaviors_4f726967696e416363657373436f6e74726f6c5369676e696e674265686176696f7273_35(field_value)?)), None => return Err(input_value_error("missing required field SigningBehavior")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25027).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_signing_protocol(Some(convert_originaccesscontrolsigningprotocols_4f726967696e416363657373436f6e74726f6c5369676e696e6750726f746f636f6c73_35(field_value)?)), None => return Err(input_value_error("missing required field SigningProtocol")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("OriginAccessControlConfig")) } }
fn convert_originaccesscontrolorigintypes_4f726967696e416363657373436f6e74726f6c4f726967696e5479706573_30(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudfront::types::OriginAccessControlOriginTypes, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_cloudfront::types::OriginAccessControlOriginTypes::from(value.as_str())), _ => Err(input_value_error("OriginAccessControlOriginTypes")) } }
fn convert_originaccesscontrolsigningbehaviors_4f726967696e416363657373436f6e74726f6c5369676e696e674265686176696f7273_35(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudfront::types::OriginAccessControlSigningBehaviors, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_cloudfront::types::OriginAccessControlSigningBehaviors::from(value.as_str())), _ => Err(input_value_error("OriginAccessControlSigningBehaviors")) } }
fn convert_originaccesscontrolsigningprotocols_4f726967696e416363657373436f6e74726f6c5369676e696e6750726f746f636f6c73_35(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudfront::types::OriginAccessControlSigningProtocols, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_cloudfront::types::OriginAccessControlSigningProtocols::from(value.as_str())), _ => Err(input_value_error("OriginAccessControlSigningProtocols")) } }
fn convert_string_737472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("string")) } }
pub(super) fn convert_create_origin_access_control(output: &aws_sdk_cloudfront::operation::create_origin_access_control::CreateOriginAccessControlOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(8548).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.e_tag.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(15273).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.location.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(18393).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.origin_access_control.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0023(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_origin_access_control();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[18394];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18394).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_origin_access_control_config(Some(convert_originaccesscontrolconfig_4f726967696e416363657373436f6e74726f6c436f6e666967_25(field_value)?)), None => return Err(input_value_error("missing required field OriginAccessControlConfig")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_origin_access_control(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
