use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clienttoken_436c69656e74546f6b656e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientToken")) } }
fn convert_suitedefinitionconfiguration_5375697465446566696e6974696f6e436f6e66696775726174696f6e_28(value: &inventory_core::record::Value) -> Result<aws_sdk_iotdeviceadvisor::types::SuiteDefinitionConfiguration, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[35602, 35616, 38872, 39155, 43127, 44646, 46717]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_iotdeviceadvisor::types::SuiteDefinitionConfiguration::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35602).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_device_permission_role_arn(Some(convert_amazonresourcename_416d617a6f6e5265736f757263654e616d65_18(field_value)?)), None if true => return Err(input_value_error("missing required field devicePermissionRoleArn")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35616).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_devices(Some(convert_deviceundertestlist_446576696365556e646572546573744c697374_19(field_value)?)), None if false => return Err(input_value_error("missing required field devices")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38872).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_intended_for_qualification(Some(convert_intendedforqualificationboolean_496e74656e646564466f725175616c696669636174696f6e426f6f6c65616e_31(field_value)?)), None if false => return Err(input_value_error("missing required field intendedForQualification")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39155).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_is_long_duration_test(Some(convert_islongdurationtestboolean_49734c6f6e674475726174696f6e54657374426f6f6c65616e_25(field_value)?)), None if false => return Err(input_value_error("missing required field isLongDurationTest")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43127).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_protocol(Some(convert_protocol_50726f746f636f6c_8(field_value)?)), None if false => return Err(input_value_error("missing required field protocol")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44646).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_root_group(Some(convert_rootgroup_526f6f7447726f7570_9(field_value)?)), None if true => return Err(input_value_error("missing required field rootGroup")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46717).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_suite_definition_name(Some(convert_suitedefinitionname_5375697465446566696e6974696f6e4e616d65_19(field_value)?)), None if true => return Err(input_value_error("missing required field suiteDefinitionName")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("SuiteDefinitionConfiguration")) } }
fn convert_amazonresourcename_416d617a6f6e5265736f757263654e616d65_18(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AmazonResourceName")) } }
fn convert_deviceundertestlist_446576696365556e646572546573744c697374_19(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_iotdeviceadvisor::types::DeviceUnderTest>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_deviceundertest_446576696365556e64657254657374_15(value)).collect::<Result<Vec<aws_sdk_iotdeviceadvisor::types::DeviceUnderTest>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DeviceUnderTestList")) } }
fn convert_deviceundertest_446576696365556e64657254657374_15(value: &inventory_core::record::Value) -> Result<aws_sdk_iotdeviceadvisor::types::DeviceUnderTest, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[33256, 35608, 47380]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_iotdeviceadvisor::types::DeviceUnderTest::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33256).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_certificate_arn(Some(convert_amazonresourcename_416d617a6f6e5265736f757263654e616d65_18(field_value)?)), None if false => return Err(input_value_error("missing required field certificateArn")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35608).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_device_role_arn(Some(convert_amazonresourcename_416d617a6f6e5265736f757263654e616d65_18(field_value)?)), None if false => return Err(input_value_error("missing required field deviceRoleArn")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47380).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_thing_arn(Some(convert_amazonresourcename_416d617a6f6e5265736f757263654e616d65_18(field_value)?)), None if false => return Err(input_value_error("missing required field thingArn")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("DeviceUnderTest")) } }
fn convert_intendedforqualificationboolean_496e74656e646564466f725175616c696669636174696f6e426f6f6c65616e_31(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("IntendedForQualificationBoolean")) } }
fn convert_islongdurationtestboolean_49734c6f6e674475726174696f6e54657374426f6f6c65616e_25(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("IsLongDurationTestBoolean")) } }
fn convert_protocol_50726f746f636f6c_8(value: &inventory_core::record::Value) -> Result<aws_sdk_iotdeviceadvisor::types::Protocol, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_iotdeviceadvisor::types::Protocol::from(value.as_str())), _ => Err(input_value_error("Protocol")) } }
fn convert_rootgroup_526f6f7447726f7570_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("RootGroup")) } }
fn convert_suitedefinitionname_5375697465446566696e6974696f6e4e616d65_19(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SuiteDefinitionName")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_string128_537472696e67313238_9(&key_value)?, convert_string256_537472696e67323536_9(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_string128_537472696e67313238_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String128")) } }
fn convert_string256_537472696e67323536_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String256")) } }
pub(super) fn convert_create_suite_definition(output: &aws_sdk_iotdeviceadvisor::operation::create_suite_definition::CreateSuiteDefinitionOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(34552).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.created_at.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0002(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46713).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.suite_definition_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46715).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.suite_definition_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46717).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.suite_definition_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_suite_definition();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[33496, 46714, 46936];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33496).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_clienttoken_436c69656e74546f6b656e_11(field_value)?)), None if false => return Err(input_value_error("missing required field clientToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46714).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_suite_definition_configuration(Some(convert_suitedefinitionconfiguration_5375697465446566696e6974696f6e436f6e66696775726174696f6e_28(field_value)?)), None if true => return Err(input_value_error("missing required field suiteDefinitionConfiguration")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None if false => return Err(input_value_error("missing required field tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_suite_definition(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
