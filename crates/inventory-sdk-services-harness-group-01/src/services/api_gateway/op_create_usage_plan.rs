use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_listofapistage_4c6973744f664170695374616765_14(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_apigateway::types::ApiStage>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_apistage_4170695374616765_8(value)).collect::<Result<Vec<aws_sdk_apigateway::types::ApiStage>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ListOfApiStage")) } }
fn convert_apistage_4170695374616765_8(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::ApiStage, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[31620, 46190, 47441]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_apigateway::types::ApiStage::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31620).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_api_id(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field apiId")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46190).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_stage(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field stage")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47441).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_throttle(Some(convert_mapofapistagethrottlesettings_4d61704f6641706953746167655468726f74746c6553657474696e6773_29(field_value)?)), None if false => return Err(input_value_error("missing required field throttle")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ApiStage")) } }
fn convert_mapofapistagethrottlesettings_4d61704f6641706953746167655468726f74746c6553657474696e6773_29(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, aws_sdk_apigateway::types::ThrottleSettings>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("MapOfApiStageThrottleSettings")), }; Ok((convert_string_537472696e67_6(&key_value)?, convert_throttlesettings_5468726f74746c6553657474696e6773_16(value)?)) }).collect::<Result<std::collections::HashMap<String, aws_sdk_apigateway::types::ThrottleSettings>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("MapOfApiStageThrottleSettings")) } }
fn convert_mapofstringtostring_4d61704f66537472696e67546f537472696e67_19(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("MapOfStringToString")), }; Ok((convert_string_537472696e67_6(&key_value)?, convert_string_537472696e67_6(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("MapOfStringToString")) } }
fn convert_quotasettings_51756f746153657474696e6773_13(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::QuotaSettings, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[39966, 41715, 42417]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_apigateway::types::QuotaSettings::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39966).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_limit(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field limit")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41715).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_offset(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field offset")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(42417).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_period(Some(convert_quotaperiodtype_51756f7461506572696f6454797065_15(field_value)?)), None if false => return Err(input_value_error("missing required field period")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("QuotaSettings")) } }
fn convert_integer_496e7465676572_7(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("Integer")), _ => Err(input_value_error("Integer")) } }
fn convert_quotaperiodtype_51756f7461506572696f6454797065_15(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::QuotaPeriodType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_apigateway::types::QuotaPeriodType::from(value.as_str())), _ => Err(input_value_error("QuotaPeriodType")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_throttlesettings_5468726f74746c6553657474696e6773_16(value: &inventory_core::record::Value) -> Result<aws_sdk_apigateway::types::ThrottleSettings, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[33008, 43449]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_apigateway::types::ThrottleSettings::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(33008).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_burst_limit(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field burstLimit")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43449).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_rate_limit(Some(convert_double_446f75626c65_6(field_value)?)), None if false => return Err(input_value_error("missing required field rateLimit")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ThrottleSettings")) } }
fn convert_double_446f75626c65_6(value: &inventory_core::record::Value) -> Result<f64, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Float(value) => { let number = value.to_f64(); if number.is_finite() { Ok(number) } else { Err(input_value_error("Double")) } }, _ => Err(input_value_error("Double")) } }
pub(super) fn convert_create_usage_plan(output: &aws_sdk_apigateway::operation::create_usage_plan::CreateUsagePlanOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(31647).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.api_stages.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0024(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.description.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(42947).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.product_code.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(43408).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.quota.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0043(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0035(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(47441).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.throttle.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0049(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_usage_plan();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[31647, 35469, 41185, 43408, 46936, 47441];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31647).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_api_stages(Some(convert_listofapistage_4c6973744f664170695374616765_14(field_value)?)), None if false => return Err(input_value_error("missing required field apiStages")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field description")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_string_537472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field name")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(43408).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_quota(Some(convert_quotasettings_51756f746153657474696e6773_13(field_value)?)), None if false => return Err(input_value_error("missing required field quota")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46936).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tags(Some(convert_mapofstringtostring_4d61704f66537472696e67546f537472696e67_19(field_value)?)), None if false => return Err(input_value_error("missing required field tags")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47441).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_throttle(Some(convert_throttlesettings_5468726f74746c6553657474696e6773_16(field_value)?)), None if false => return Err(input_value_error("missing required field throttle")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_usage_plan(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
