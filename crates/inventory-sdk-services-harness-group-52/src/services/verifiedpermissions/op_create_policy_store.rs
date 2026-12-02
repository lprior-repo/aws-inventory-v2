use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_deletionprotection_44656c6574696f6e50726f74656374696f6e_18(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::DeletionProtection, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_verifiedpermissions::types::DeletionProtection::from(value.as_str())), _ => Err(input_value_error("DeletionProtection")) } }
fn convert_encryptionsettings_456e6372797074696f6e53657474696e6773_18(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::EncryptionSettings, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) if members.len() == 1 => { let (key, value) = members.iter().next().ok_or_else(|| input_value_error("EncryptionSettings"))?; match key { inventory_core::record::Key::Field(field_id) if field_id.value() == 35198 => match value { inventory_core::record::Value::Null => Ok(aws_sdk_verifiedpermissions::types::EncryptionSettings::Default), _ => Err(input_value_error("unit union variant must be null")), },
inventory_core::record::Key::Field(field_id) if field_id.value() == 39477 => Ok(aws_sdk_verifiedpermissions::types::EncryptionSettings::KmsEncryptionSettings(convert_kmsencryptionsettings_4b6d73456e6372797074696f6e53657474696e6773_21(value)?)), _ => Err(input_value_error("EncryptionSettings")) } }, _ => Err(input_value_error("EncryptionSettings")) } }
fn convert_idempotencytoken_4964656d706f74656e6379546f6b656e_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IdempotencyToken")) } }
fn convert_kmsencryptionsettings_4b6d73456e6372797074696f6e53657474696e6773_21(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::KmsEncryptionSettings, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[36246, 39430]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_verifiedpermissions::types::KmsEncryptionSettings::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36246).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_encryption_context(Some(convert_encryptioncontext_456e6372797074696f6e436f6e74657874_17(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39430).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_kmskey_4b6d734b6579_6(field_value)?)), None => return Err(input_value_error("missing required field key")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("KmsEncryptionSettings")) } }
fn convert_encryptioncontext_456e6372797074696f6e436f6e74657874_17(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("EncryptionContext")), }; Ok((convert_encryptioncontextkey_456e6372797074696f6e436f6e746578744b6579_20(&key_value)?, convert_encryptioncontextvalue_456e6372797074696f6e436f6e7465787456616c7565_22(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("EncryptionContext")) } }
fn convert_encryptioncontextkey_456e6372797074696f6e436f6e746578744b6579_20(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EncryptionContextKey")) } }
fn convert_encryptioncontextvalue_456e6372797074696f6e436f6e7465787456616c7565_22(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EncryptionContextValue")) } }
fn convert_kmskey_4b6d734b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("KmsKey")) } }
fn convert_policystoredescription_506f6c69637953746f72654465736372697074696f6e_22(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PolicyStoreDescription")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
fn convert_validationsettings_56616c69646174696f6e53657474696e6773_18(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::ValidationSettings, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[41017]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_verifiedpermissions::types::ValidationSettings::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41017).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_mode(Some(convert_validationmode_56616c69646174696f6e4d6f6465_14(field_value)?)), None => return Err(input_value_error("missing required field mode")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("ValidationSettings")) } }
fn convert_validationmode_56616c69646174696f6e4d6f6465_14(value: &inventory_core::record::Value) -> Result<aws_sdk_verifiedpermissions::types::ValidationMode, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_verifiedpermissions::types::ValidationMode::from(value.as_str())), _ => Err(input_value_error("ValidationMode")) } }
pub(super) fn convert_create_policy_store(output: &aws_sdk_verifiedpermissions::operation::create_policy_store::CreatePolicyStoreOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(31832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(34562).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.created_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0005(member, 0)?)));
    }
    let field_id = inventory_core::record::FieldId::new(39766).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.last_updated_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0005(member, 0)?)));
    }
    let field_id = inventory_core::record::FieldId::new(42633).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.policy_store_id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_policy_store();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[33496, 35347, 35469, 36259, 46936, 48476];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33496).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_idempotencytoken_4964656d706f74656e6379546f6b656e_16(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35347).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_deletion_protection(Some(convert_deletionprotection_44656c6574696f6e50726f74656374696f6e_18(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_policystoredescription_506f6c69637953746f72654465736372697074696f6e_22(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36259).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_encryption_settings(Some(convert_encryptionsettings_456e6372797074696f6e53657474696e6773_18(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48476).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_validation_settings(Some(convert_validationsettings_56616c69646174696f6e53657474696e6773_18(field_value)?)), None => return Err(input_value_error("missing required field validationSettings")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_create_policy_store(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
