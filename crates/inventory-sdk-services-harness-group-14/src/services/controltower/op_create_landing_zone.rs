use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }
fn convert_document_value(value: &inventory_core::record::Value) -> Result<aws_smithy_types::Document, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Null => Ok(aws_smithy_types::Document::Null), inventory_core::record::Value::Bool(value) => Ok(aws_smithy_types::Document::from(*value)), inventory_core::record::Value::Int(value) => Ok(aws_smithy_types::Document::from(*value)), inventory_core::record::Value::Float(value) => Ok(aws_smithy_types::Document::from(value.to_f64())), inventory_core::record::Value::Text(value) => Ok(aws_smithy_types::Document::from(value.clone())), inventory_core::record::Value::List(values) => values.iter().map(convert_document_value).collect::<Result<Vec<_>, inventory_sdk_runtime::SdkServiceError>>().map(aws_smithy_types::Document::from), inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| match key { inventory_core::record::Key::Name(name) => Ok((name.clone(), convert_document_value(value)?)), inventory_core::record::Key::Field(_) => Err(input_value_error("document map keys must be names")), }).collect::<Result<std::collections::HashMap<_, _>, inventory_sdk_runtime::SdkServiceError>>().map(aws_smithy_types::Document::from), inventory_core::record::Value::Bytes(_) | inventory_core::record::Value::Time(_) => Err(input_value_error("document cannot contain bytes or time")), } }
fn convert_landingzoneversion_4c616e64696e675a6f6e6556657273696f6e_18(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LandingZoneVersion")) } }
fn convert_manifest_4d616e6966657374_8(value: &inventory_core::record::Value) -> Result<aws_smithy_types::Document, inventory_sdk_runtime::SdkServiceError> { convert_document_value(value) }
fn convert_remediationtypes_52656d6564696174696f6e5479706573_16(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_controltower::types::RemediationType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_remediationtype_52656d6564696174696f6e54797065_15).collect::<Result<Vec<aws_sdk_controltower::types::RemediationType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("RemediationTypes")) } }
fn convert_remediationtype_52656d6564696174696f6e54797065_15(value: &inventory_core::record::Value) -> Result<aws_sdk_controltower::types::RemediationType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_controltower::types::RemediationType::from(value.as_str())), _ => Err(input_value_error("RemediationType")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
pub(super) fn convert_create_landing_zone(output: &aws_sdk_controltower::operation::create_landing_zone::CreateLandingZoneOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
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
    let builder = client.create_landing_zone();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[40383, 43896, 46936, 48580];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40383).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_manifest(Some(convert_manifest_4d616e6966657374_8(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43896).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_remediation_types(Some(convert_remediationtypes_52656d6564696174696f6e5479706573_16(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48580).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_version(Some(convert_landingzoneversion_4c616e64696e675a6f6e6556657273696f6e_18(field_value)?)), None => return Err(input_value_error("missing required field version")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_landing_zone(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
