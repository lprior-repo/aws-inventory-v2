use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_actionsmap_416374696f6e734d6170_10(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<aws_sdk_appconfig::types::ActionPoint, Vec<aws_sdk_appconfig::types::Action>>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("ActionsMap")), }; Ok((convert_actionpoint_416374696f6e506f696e74_11(&key_value)?, convert_actionlist_416374696f6e4c697374_10(value)?)) }).collect::<Result<std::collections::HashMap<aws_sdk_appconfig::types::ActionPoint, Vec<aws_sdk_appconfig::types::Action>>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ActionsMap")) } }
fn convert_actionlist_416374696f6e4c697374_10(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_appconfig::types::Action>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_action_416374696f6e_6(value)).collect::<Result<Vec<aws_sdk_appconfig::types::Action>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ActionList")) } }
fn convert_action_416374696f6e_6(value: &inventory_core::record::Value) -> Result<aws_sdk_appconfig::types::Action, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[7534, 17136, 22845, 29155]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_appconfig::types::Action::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field Description")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_name_4e616d65_4(field_value)?)), None if false => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(22845).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_role_arn(Some(convert_arn_41726e_3(field_value)?)), None if false => return Err(input_value_error("missing required field RoleArn")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29155).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_uri(Some(convert_uri_557269_3(field_value)?)), None if false => return Err(input_value_error("missing required field Uri")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("Action")) } }
fn convert_actionpoint_416374696f6e506f696e74_11(value: &inventory_core::record::Value) -> Result<aws_sdk_appconfig::types::ActionPoint, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_appconfig::types::ActionPoint::from(value.as_str())), _ => Err(input_value_error("ActionPoint")) } }
fn convert_arn_41726e_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Arn")) } }
fn convert_description_4465736372697074696f6e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Description")) } }
fn convert_extensionorparametername_457874656e73696f6e4f72506172616d657465724e616d65_24(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ExtensionOrParameterName")) } }
fn convert_integer_496e7465676572_7(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("Integer")), _ => Err(input_value_error("Integer")) } }
fn convert_name_4e616d65_4(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Name")) } }
fn convert_parametermap_506172616d657465724d6170_12(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, aws_sdk_appconfig::types::Parameter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("ParameterMap")), }; Ok((convert_extensionorparametername_457874656e73696f6e4f72506172616d657465724e616d65_24(&key_value)?, convert_parameter_506172616d65746572_9(value)?)) }).collect::<Result<std::collections::HashMap<String, aws_sdk_appconfig::types::Parameter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ParameterMap")) } }
fn convert_parameter_506172616d65746572_9(value: &inventory_core::record::Value) -> Result<aws_sdk_appconfig::types::Parameter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[7534, 8456, 22072]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_appconfig::types::Parameter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field Description")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(8456).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_dynamic(Some(convert_boolean_426f6f6c65616e_7(field_value)?)), None if false => return Err(input_value_error("missing required field Dynamic")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(22072).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_required(Some(convert_boolean_426f6f6c65616e_7(field_value)?)), None if false => return Err(input_value_error("missing required field Required")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("Parameter")) } }
fn convert_boolean_426f6f6c65616e_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("Boolean")) } }
fn convert_tagmap_5461674d6170_6(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("TagMap")), }; Ok((convert_tagkey_5461674b6579_6(&key_value)?, convert_tagvalue_54616756616c7565_8(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TagMap")) } }
fn convert_tagkey_5461674b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagKey")) } }
fn convert_tagvalue_54616756616c7565_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TagValue")) } }
fn convert_uri_557269_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Uri")) } }
pub(super) fn convert_create_extension(output: &aws_sdk_appconfig::operation::create_extension::CreateExtensionOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(393).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.actions.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0003(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.description.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18827).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.parameters.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0029(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29801).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.version_number;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0020(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_extension();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[393, 7534, 14815, 17136, 18827, 27120];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(393).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_actions(Some(convert_actionsmap_416374696f6e734d6170_10(field_value)?)), None if true => return Err(input_value_error("missing required field Actions")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field Description")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14815).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_latest_version_number(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field LatestVersionNumber")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_extensionorparametername_457874656e73696f6e4f72506172616d657465724e616d65_24(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18827).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_parameters(Some(convert_parametermap_506172616d657465724d6170_12(field_value)?)), None if false => return Err(input_value_error("missing required field Parameters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_tagmap_5461674d6170_6(field_value)?)), None if false => return Err(input_value_error("missing required field Tags")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_extension(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
