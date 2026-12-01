use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_channeladconfigurationarn_4368616e6e656c4164436f6e66696775726174696f6e41726e_25(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChannelAdConfigurationArn")) } }
fn convert_channelfailoverslateconfigurationarn_4368616e6e656c4661696c6f766572536c617465436f6e66696775726174696f6e41726e_36(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChannelFailoverSlateConfigurationArn")) } }
fn convert_channelname_4368616e6e656c4e616d65_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChannelName")) } }
fn convert_channelplaybackrestrictionpolicyarn_4368616e6e656c506c61796261636b5265737472696374696f6e506f6c69637941726e_35(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChannelPlaybackRestrictionPolicyArn")) } }
fn convert_channelrecordingconfigurationarn_4368616e6e656c5265636f7264696e67436f6e66696775726174696f6e41726e_32(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChannelRecordingConfigurationArn")) } }
fn convert_maxchannelresults_4d61784368616e6e656c526573756c7473_17(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxChannelResults")), _ => Err(input_value_error("MaxChannelResults")) } }
fn convert_paginationtoken_506167696e6174696f6e546f6b656e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PaginationToken")) } }
pub(super) fn convert_list_channels(output: &aws_sdk_ivs::operation::list_channels::ListChannelsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(33334).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.channels;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0010(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_channels();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[37252, 37258, 37259, 37260, 37262, 40582, 41342];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37252).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter_by_ad_configuration_arn(Some(convert_channeladconfigurationarn_4368616e6e656c4164436f6e66696775726174696f6e41726e_25(field_value)?)), None if false => return Err(input_value_error("missing required field filterByAdConfigurationArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37258).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter_by_failover_slate_configuration_arn(Some(convert_channelfailoverslateconfigurationarn_4368616e6e656c4661696c6f766572536c617465436f6e66696775726174696f6e41726e_36(field_value)?)), None if false => return Err(input_value_error("missing required field filterByFailoverSlateConfigurationArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37259).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter_by_name(Some(convert_channelname_4368616e6e656c4e616d65_11(field_value)?)), None if false => return Err(input_value_error("missing required field filterByName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37260).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter_by_playback_restriction_policy_arn(Some(convert_channelplaybackrestrictionpolicyarn_4368616e6e656c506c61796261636b5265737472696374696f6e506f6c69637941726e_35(field_value)?)), None if false => return Err(input_value_error("missing required field filterByPlaybackRestrictionPolicyArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37262).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter_by_recording_configuration_arn(Some(convert_channelrecordingconfigurationarn_4368616e6e656c5265636f7264696e67436f6e66696775726174696f6e41726e_32(field_value)?)), None if false => return Err(input_value_error("missing required field filterByRecordingConfigurationArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxchannelresults_4d61784368616e6e656c526573756c7473_17(field_value)?)), None if false => return Err(input_value_error("missing required field maxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_paginationtoken_506167696e6174696f6e546f6b656e_15(field_value)?)), None if false => return Err(input_value_error("missing required field nextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_channels(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
