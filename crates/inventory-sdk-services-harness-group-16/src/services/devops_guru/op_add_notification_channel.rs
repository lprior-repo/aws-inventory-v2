use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_notificationchannelconfig_4e6f74696669636174696f6e4368616e6e656c436f6e666967_25(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsguru::types::NotificationChannelConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[10655, 25333]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_devopsguru::types::NotificationChannelConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_notificationfilterconfig_4e6f74696669636174696f6e46696c746572436f6e666967_24(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25333).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sns(Some(convert_snschannelconfig_536e734368616e6e656c436f6e666967_16(field_value)?)), None => return Err(input_value_error("missing required field Sns")), }; Ok(builder.build()) }, _ => Err(input_value_error("NotificationChannelConfig")) } }
fn convert_notificationfilterconfig_4e6f74696669636174696f6e46696c746572436f6e666967_24(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsguru::types::NotificationFilterConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[16414, 24675]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_devopsguru::types::NotificationFilterConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_message_types(Some(convert_notificationmessagetypes_4e6f74696669636174696f6e4d6573736167655479706573_24(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24675).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_severities(Some(convert_insightseverities_496e736967687453657665726974696573_17(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("NotificationFilterConfig")) } }
fn convert_insightseverities_496e736967687453657665726974696573_17(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_devopsguru::types::InsightSeverity>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_insightseverity_496e73696768745365766572697479_15).collect::<Result<Vec<aws_sdk_devopsguru::types::InsightSeverity>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("InsightSeverities")) } }
fn convert_insightseverity_496e73696768745365766572697479_15(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsguru::types::InsightSeverity, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_devopsguru::types::InsightSeverity::from(value.as_str())), _ => Err(input_value_error("InsightSeverity")) } }
fn convert_notificationmessagetypes_4e6f74696669636174696f6e4d6573736167655479706573_24(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_devopsguru::types::NotificationMessageType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_notificationmessagetype_4e6f74696669636174696f6e4d65737361676554797065_23).collect::<Result<Vec<aws_sdk_devopsguru::types::NotificationMessageType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("NotificationMessageTypes")) } }
fn convert_notificationmessagetype_4e6f74696669636174696f6e4d65737361676554797065_23(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsguru::types::NotificationMessageType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_devopsguru::types::NotificationMessageType::from(value.as_str())), _ => Err(input_value_error("NotificationMessageType")) } }
fn convert_snschannelconfig_536e734368616e6e656c436f6e666967_16(value: &inventory_core::record::Value) -> Result<aws_sdk_devopsguru::types::SnsChannelConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[28051]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_devopsguru::types::SnsChannelConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28051).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_topic_arn(Some(convert_topicarn_546f70696341726e_8(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("SnsChannelConfig")) } }
fn convert_topicarn_546f70696341726e_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TopicArn")) } }
pub(super) fn convert_add_notification_channel(output: &aws_sdk_devopsguru::operation::add_notification_channel::AddNotificationChannelOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.add_notification_channel();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4935];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4935).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_config(Some(convert_notificationchannelconfig_4e6f74696669636174696f6e4368616e6e656c436f6e666967_25(field_value)?)), None => return Err(input_value_error("missing required field Config")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_add_notification_channel(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
