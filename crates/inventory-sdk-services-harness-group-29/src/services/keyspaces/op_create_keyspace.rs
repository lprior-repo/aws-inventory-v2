use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_keyspacename_4b657973706163654e616d65_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("KeyspaceName")) } }
fn convert_replicationspecification_5265706c69636174696f6e53706563696669636174696f6e_24(value: &inventory_core::record::Value) -> Result<aws_sdk_keyspaces::types::ReplicationSpecification, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[43761, 44022]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_keyspaces::types::ReplicationSpecification::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43761).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_region_list(Some(convert_regionlist_526567696f6e4c697374_10(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44022).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_replication_strategy(Some(convert_rs_7273_2(field_value)?)), None => return Err(input_value_error("missing required field replicationStrategy")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("ReplicationSpecification")) } }
fn convert_regionlist_526567696f6e4c697374_10(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_region_726567696f6e_6).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("RegionList")) } }
fn convert_taglist_5461674c697374_7(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_keyspaces::types::Tag>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_tag_546167_3).collect::<Result<Vec<aws_sdk_keyspaces::types::Tag>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagList")) } }
fn convert_tag_546167_3(value: &inventory_core::record::Value) -> Result<aws_sdk_keyspaces::types::Tag, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[39430, 48484]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_keyspaces::types::Tag::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39430).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_tagkey_5461674b6579_6(field_value)?)), None => return Err(input_value_error("missing required field key")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_tagvalue_54616756616c7565_8(field_value)?)), None => return Err(input_value_error("missing required field value")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("Tag")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
fn convert_region_726567696f6e_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("region")) } }
fn convert_rs_7273_2(value: &inventory_core::record::Value) -> Result<aws_sdk_keyspaces::types::Rs, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_keyspaces::types::Rs::from(value.as_str())), _ => Err(input_value_error("rs")) } }
pub(super) fn convert_create_keyspace(output: &aws_sdk_keyspaces::operation::create_keyspace::CreateKeyspaceOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(44249).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.resource_arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_keyspace();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[39452, 44016, 46936];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39452).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_keyspace_name(Some(convert_keyspacename_4b657973706163654e616d65_12(field_value)?)), None => return Err(input_value_error("missing required field keyspaceName")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44016).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_replication_specification(Some(convert_replicationspecification_5265706c69636174696f6e53706563696669636174696f6e_24(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_taglist_5461674c697374_7(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_keyspace(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
