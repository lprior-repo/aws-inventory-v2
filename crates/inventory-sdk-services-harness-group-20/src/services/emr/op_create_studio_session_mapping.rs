use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_identitytype_4964656e7469747954797065_12(value: &inventory_core::record::Value) -> Result<aws_sdk_emr::types::IdentityType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_emr::types::IdentityType::from(value.as_str())), _ => Err(input_value_error("IdentityType")) } }
fn convert_xmlstringmaxlen256_586d6c537472696e674d61784c656e323536_18(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("XmlStringMaxLen256")) } }
pub(super) fn convert_create_studio_session_mapping() -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let fields = std::collections::BTreeMap::new();
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_studio_session_mapping();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[12355, 12359, 12394, 24631, 26519];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12355).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identity_id(Some(convert_xmlstringmaxlen256_586d6c537472696e674d61784c656e323536_18(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12359).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identity_name(Some(convert_xmlstringmaxlen256_586d6c537472696e674d61784c656e323536_18(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12394).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_identity_type(Some(convert_identitytype_4964656e7469747954797065_12(field_value)?)), None => return Err(input_value_error("missing required field IdentityType")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24631).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_session_policy_arn(Some(convert_xmlstringmaxlen256_586d6c537472696e674d61784c656e323536_18(field_value)?)), None => return Err(input_value_error("missing required field SessionPolicyArn")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26519).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_studio_id(Some(convert_xmlstringmaxlen256_586d6c537472696e674d61784c656e323536_18(field_value)?)), None => return Err(input_value_error("missing required field StudioId")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_studio_session_mapping();
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
