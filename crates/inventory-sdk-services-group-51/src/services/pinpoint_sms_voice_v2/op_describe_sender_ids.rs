use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_owner_4f776e6572_5(value: &inventory_core::record::Value) -> Result<aws_sdk_pinpointsmsvoicev2::types::Owner, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_pinpointsmsvoicev2::types::Owner::from(value.as_str())), _ => Err(input_value_error("Owner")) } }
fn convert_senderidfilterlist_53656e646572496446696c7465724c697374_18(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_pinpointsmsvoicev2::types::SenderIdFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_senderidfilter_53656e646572496446696c746572_14).collect::<Result<Vec<aws_sdk_pinpointsmsvoicev2::types::SenderIdFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SenderIdFilterList")) } }
fn convert_senderidfilter_53656e646572496446696c746572_14(value: &inventory_core::record::Value) -> Result<aws_sdk_pinpointsmsvoicev2::types::SenderIdFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 29665]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_pinpointsmsvoicev2::types::SenderIdFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_senderidfiltername_53656e646572496446696c7465724e616d65_18(field_value)?)), None => return Err(input_value_error("missing required field Name")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_filtervaluelist_46696c74657256616c75654c697374_15(field_value)?)), None => return Err(input_value_error("missing required field Values")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("SenderIdFilter")) } }
fn convert_filtervaluelist_46696c74657256616c75654c697374_15(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_filtervalue_46696c74657256616c7565_11).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("FilterValueList")) } }
fn convert_filtervalue_46696c74657256616c7565_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("FilterValue")) } }
fn convert_senderidfiltername_53656e646572496446696c7465724e616d65_18(value: &inventory_core::record::Value) -> Result<aws_sdk_pinpointsmsvoicev2::types::SenderIdFilterName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_pinpointsmsvoicev2::types::SenderIdFilterName::from(value.as_str())), _ => Err(input_value_error("SenderIdFilterName")) } }
fn convert_senderidlist_53656e64657249644c697374_12(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_pinpointsmsvoicev2::types::SenderIdAndCountry>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_senderidandcountry_53656e6465724964416e64436f756e747279_18).collect::<Result<Vec<aws_sdk_pinpointsmsvoicev2::types::SenderIdAndCountry>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SenderIdList")) } }
fn convert_senderidandcountry_53656e6465724964416e64436f756e747279_18(value: &inventory_core::record::Value) -> Result<aws_sdk_pinpointsmsvoicev2::types::SenderIdAndCountry, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[13854, 24325]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_pinpointsmsvoicev2::types::SenderIdAndCountry::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13854).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_iso_country_code(Some(convert_isocountrycode_49736f436f756e747279436f6465_14(field_value)?)), None => return Err(input_value_error("missing required field IsoCountryCode")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24325).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sender_id(Some(convert_senderidorarn_53656e64657249644f7241726e_13(field_value)?)), None => return Err(input_value_error("missing required field SenderId")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("SenderIdAndCountry")) } }
fn convert_isocountrycode_49736f436f756e747279436f6465_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IsoCountryCode")) } }
fn convert_senderidorarn_53656e64657249644f7241726e_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SenderIdOrArn")) } }
pub(super) fn convert_describe_sender_ids(output: &aws_sdk_pinpointsmsvoicev2::operation::describe_sender_ids::DescribeSenderIdsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(24327).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.sender_ids.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_001::convert_shape_0045(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.describe_sender_ids();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[10655, 16053, 17477, 18665, 24327];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_senderidfilterlist_53656e646572496446696c7465724c697374_18(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_owner(Some(convert_owner_4f776e6572_5(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24327).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sender_ids(Some(convert_senderidlist_53656e64657249644c697374_12(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_describe_sender_ids(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
