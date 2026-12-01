use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_arn_41524e_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ARN")) } }
fn convert_instanceid_496e7374616e63654964_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("InstanceId")) } }
fn convert_largenexttoken_4c617267654e657874546f6b656e_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LargeNextToken")) } }
fn convert_maxresult1000_4d6178526573756c7431303030_13(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResult1000")), _ => Err(input_value_error("MaxResult1000")) } }
fn convert_phonenumbercountrycodes_50686f6e654e756d626572436f756e747279436f646573_23(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_connect::types::PhoneNumberCountryCode>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_phonenumbercountrycode_50686f6e654e756d626572436f756e747279436f6465_22(value)).collect::<Result<Vec<aws_sdk_connect::types::PhoneNumberCountryCode>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("PhoneNumberCountryCodes")) } }
fn convert_phonenumbercountrycode_50686f6e654e756d626572436f756e747279436f6465_22(value: &inventory_core::record::Value) -> Result<aws_sdk_connect::types::PhoneNumberCountryCode, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_connect::types::PhoneNumberCountryCode::from(value.as_str())), _ => Err(input_value_error("PhoneNumberCountryCode")) } }
fn convert_phonenumberprefix_50686f6e654e756d626572507265666978_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PhoneNumberPrefix")) } }
fn convert_phonenumbertypes_50686f6e654e756d6265725479706573_16(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_connect::types::PhoneNumberType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_phonenumbertype_50686f6e654e756d62657254797065_15(value)).collect::<Result<Vec<aws_sdk_connect::types::PhoneNumberType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("PhoneNumberTypes")) } }
fn convert_phonenumbertype_50686f6e654e756d62657254797065_15(value: &inventory_core::record::Value) -> Result<aws_sdk_connect::types::PhoneNumberType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_connect::types::PhoneNumberType::from(value.as_str())), _ => Err(input_value_error("PhoneNumberType")) } }
pub(super) fn convert_list_phone_numbers_v2(output: &aws_sdk_connect::operation::list_phone_numbers_v2::ListPhoneNumbersV2Output, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[19291];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(15145).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.list_phone_numbers_summary_list.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0045(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_phone_numbers_v2();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[13214, 16053, 17477, 19296, 19306, 19310, 27158];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13214).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_instance_id(Some(convert_instanceid_496e7374616e63654964_10(field_value)?)), None if false => return Err(input_value_error("missing required field InstanceId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresult1000_4d6178526573756c7431303030_13(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_largenexttoken_4c617267654e657874546f6b656e_14(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19296).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_phone_number_country_codes(Some(convert_phonenumbercountrycodes_50686f6e654e756d626572436f756e747279436f646573_23(field_value)?)), None if false => return Err(input_value_error("missing required field PhoneNumberCountryCodes")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19306).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_phone_number_prefix(Some(convert_phonenumberprefix_50686f6e654e756d626572507265666978_17(field_value)?)), None if false => return Err(input_value_error("missing required field PhoneNumberPrefix")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(19310).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_phone_number_types(Some(convert_phonenumbertypes_50686f6e654e756d6265725479706573_16(field_value)?)), None if false => return Err(input_value_error("missing required field PhoneNumberTypes")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27158).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_target_arn(Some(convert_arn_41524e_3(field_value)?)), None if false => return Err(input_value_error("missing required field TargetArn")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_phone_numbers_v2(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
