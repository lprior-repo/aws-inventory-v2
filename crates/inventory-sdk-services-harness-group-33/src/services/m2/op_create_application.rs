use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_arn_41726e_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Arn")) } }
fn convert_clienttoken_436c69656e74546f6b656e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientToken")) } }
fn convert_definition_446566696e6974696f6e_10(value: &inventory_core::record::Value) -> Result<aws_sdk_m2::types::Definition, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("Definition"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 34311 => Ok(aws_sdk_m2::types::Definition::Content(convert_stringfree65000_537472696e67467265653635303030_15(value)?)),
inventory_core::record::Key::Field(field_id) if field_id.value() == 44844 => Ok(aws_sdk_m2::types::Definition::S3Location(convert_string2000_537472696e6732303030_10(value)?)), _ => Err(input_value_error("Definition")) } }, _ => Err(input_value_error("Definition")) } }
fn convert_enginetype_456e67696e6554797065_10(value: &inventory_core::record::Value) -> Result<aws_sdk_m2::types::EngineType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_m2::types::EngineType::from(value.as_str())), _ => Err(input_value_error("EngineType")) } }
fn convert_entitydescription_456e746974794465736372697074696f6e_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EntityDescription")) } }
fn convert_entityname_456e746974794e616d65_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EntityName")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_string2000_537472696e6732303030_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String2000")) } }
fn convert_stringfree65000_537472696e67467265653635303030_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StringFree65000")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
pub(super) fn convert_create_application(output: &aws_sdk_m2::operation::create_application::CreateApplicationOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(31712).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.application_arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(31727).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.application_id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(31752).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.application_version;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0002(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_application();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[33496, 35278, 35469, 36351, 39482, 41185, 44603, 46936];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33496).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_clienttoken_436c69656e74546f6b656e_11(field_value)?)), None if false => return Err(input_value_error("missing required field clientToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35278).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_definition(Some(convert_definition_446566696e6974696f6e_10(field_value)?)), None if true => return Err(input_value_error("missing required field definition")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_entitydescription_456e746974794465736372697074696f6e_17(field_value)?)), None if false => return Err(input_value_error("missing required field description")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36351).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_engine_type(Some(convert_enginetype_456e67696e6554797065_10(field_value)?)), None if true => return Err(input_value_error("missing required field engineType")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39482).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_kms_key_id(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field kmsKeyId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_entityname_456e746974794e616d65_10(field_value)?)), None if true => return Err(input_value_error("missing required field name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44603).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_role_arn(Some(convert_arn_41726e_3(field_value)?)), None if false => return Err(input_value_error("missing required field roleArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None if false => return Err(input_value_error("missing required field tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_application(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
