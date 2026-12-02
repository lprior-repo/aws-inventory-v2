use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_listscheduledqueriesmaxresults_4c6973745363686564756c6564517565726965734d6178526573756c7473_30(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("ListScheduledQueriesMaxResults")), _ => Err(input_value_error("ListScheduledQueriesMaxResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_scheduletype_5363686564756c6554797065_12(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudwatchlogs::types::ScheduleType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_cloudwatchlogs::types::ScheduleType::from(value.as_str())), _ => Err(input_value_error("ScheduleType")) } }
fn convert_scheduledquerystate_5363686564756c656451756572795374617465_19(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudwatchlogs::types::ScheduledQueryState, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_cloudwatchlogs::types::ScheduledQueryState::from(value.as_str())), _ => Err(input_value_error("ScheduledQueryState")) } }
pub(super) fn convert_list_scheduled_queries(output: &aws_sdk_cloudwatchlogs::operation::list_scheduled_queries::ListScheduledQueriesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(45077).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.scheduled_queries.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_002::convert_shape_0080(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_scheduled_queries();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[40582, 41342, 45060, 46304];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_listscheduledqueriesmaxresults_4c6973745363686564756c6564517565726965734d6178526573756c7473_30(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(45060).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_schedule_type(Some(convert_scheduletype_5363686564756c6554797065_12(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_state(Some(convert_scheduledquerystate_5363686564756c656451756572795374617465_19(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_scheduled_queries(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
