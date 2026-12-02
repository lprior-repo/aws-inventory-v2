use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }
fn convert_document_value(value: &inventory_core::record::Value) -> Result<aws_smithy_types::Document, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Null => Ok(aws_smithy_types::Document::Null), inventory_core::record::Value::Bool(value) => Ok(aws_smithy_types::Document::from(*value)), inventory_core::record::Value::Int(value) => Ok(aws_smithy_types::Document::from(*value)), inventory_core::record::Value::Float(value) => Ok(aws_smithy_types::Document::from(value.to_f64())), inventory_core::record::Value::Text(value) => Ok(aws_smithy_types::Document::from(value.clone())), inventory_core::record::Value::List(values) => values.iter().map(convert_document_value).collect::<Result<Vec<_>, inventory_sdk_runtime::SdkServiceError>>().map(aws_smithy_types::Document::from), inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| match key { inventory_core::record::Key::Name(name) => Ok((name.clone(), convert_document_value(value)?)), inventory_core::record::Key::Field(_) => Err(input_value_error("document map keys must be names")), }).collect::<Result<std::collections::HashMap<_, _>, inventory_sdk_runtime::SdkServiceError>>().map(aws_smithy_types::Document::from), inventory_core::record::Value::Bytes(_) | inventory_core::record::Value::Time(_) => Err(input_value_error("document cannot contain bytes or time")), } }
fn convert_arn_41726e_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Arn")) } }
fn convert_baselineversion_426173656c696e6556657273696f6e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("BaselineVersion")) } }
fn convert_enabledbaselineparameters_456e61626c6564426173656c696e65506172616d6574657273_25(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_controltower::types::EnabledBaselineParameter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_enabledbaselineparameter_456e61626c6564426173656c696e65506172616d65746572_24).collect::<Result<Vec<aws_sdk_controltower::types::EnabledBaselineParameter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("EnabledBaselineParameters")) } }
fn convert_enabledbaselineparameter_456e61626c6564426173656c696e65506172616d65746572_24(value: &inventory_core::record::Value) -> Result<aws_sdk_controltower::types::EnabledBaselineParameter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[39430, 48484]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_controltower::types::EnabledBaselineParameter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39430).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_string_537472696e67_6(field_value)?)), None => return Err(input_value_error("missing required field key")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_enabledbaselineparameterdocument_456e61626c6564426173656c696e65506172616d65746572446f63756d656e74_32(field_value)?)), None => return Err(input_value_error("missing required field value")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("EnabledBaselineParameter")) } }
fn convert_enabledbaselineparameterdocument_456e61626c6564426173656c696e65506172616d65746572446f63756d656e74_32(value: &inventory_core::record::Value) -> Result<aws_smithy_types::Document, inventory_sdk_runtime::SdkServiceError> { convert_document_value(value) }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
pub(super) fn convert_enable_baseline(output: &aws_sdk_controltower::operation::enable_baseline::EnableBaselineOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(31832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(41812).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.operation_identifier;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.enable_baseline();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[32599, 32602, 42142, 46936, 47001];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32599).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_baseline_identifier(Some(convert_arn_41726e_3(field_value)?)), None => return Err(input_value_error("missing required field baselineIdentifier")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(32602).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_baseline_version(Some(convert_baselineversion_426173656c696e6556657273696f6e_15(field_value)?)), None => return Err(input_value_error("missing required field baselineVersion")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42142).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_parameters(Some(convert_enabledbaselineparameters_456e61626c6564426173656c696e65506172616d6574657273_25(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47001).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_target_identifier(Some(convert_arn_41726e_3(field_value)?)), None => return Err(input_value_error("missing required field targetIdentifier")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_enable_baseline(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
