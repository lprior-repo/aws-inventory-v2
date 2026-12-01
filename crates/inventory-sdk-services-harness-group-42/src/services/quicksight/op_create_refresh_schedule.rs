use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_awsaccountid_4177734163636f756e744964_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AwsAccountId")) } }
fn convert_refreshschedule_526566726573685363686564756c65_15(value: &inventory_core::record::Value) -> Result<aws_sdk_quicksight::types::RefreshSchedule, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[1663, 21389, 23781, 23784, 26031]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_quicksight::types::RefreshSchedule::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_arn(Some(convert_arn_41726e_3(field_value)?)), None if false => return Err(input_value_error("missing required field Arn")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21389).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_refresh_type(Some(convert_ingestiontype_496e67657374696f6e54797065_13(field_value)?)), None if true => return Err(input_value_error("missing required field RefreshType")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23781).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_schedule_frequency(Some(convert_refreshfrequency_526566726573684672657175656e6379_16(field_value)?)), None if true => return Err(input_value_error("missing required field ScheduleFrequency")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23784).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_schedule_id(Some(convert_string_537472696e67_6(field_value)?)), None if true => return Err(input_value_error("missing required field ScheduleId")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26031).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_start_after_date_time(Some(convert_timestamp_54696d657374616d70_9(field_value)?)), None if false => return Err(input_value_error("missing required field StartAfterDateTime")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("RefreshSchedule")) } }
fn convert_arn_41726e_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Arn")) } }
fn convert_ingestiontype_496e67657374696f6e54797065_13(value: &inventory_core::record::Value) -> Result<aws_sdk_quicksight::types::IngestionType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_quicksight::types::IngestionType::from(value.as_str())), _ => Err(input_value_error("IngestionType")) } }
fn convert_refreshfrequency_526566726573684672657175656e6379_16(value: &inventory_core::record::Value) -> Result<aws_sdk_quicksight::types::RefreshFrequency, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[13442, 21377, 27848, 27944]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_quicksight::types::RefreshFrequency::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13442).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_interval(Some(convert_refreshinterval_52656672657368496e74657276616c_15(field_value)?)), None if true => return Err(input_value_error("missing required field Interval")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21377).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_refresh_on_day(Some(convert_schedulerefreshonentity_5363686564756c65526566726573684f6e456e74697479_23(field_value)?)), None if false => return Err(input_value_error("missing required field RefreshOnDay")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27848).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_time_of_the_day(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field TimeOfTheDay")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27944).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_timezone(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field Timezone")), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("RefreshFrequency")) } }
fn convert_refreshinterval_52656672657368496e74657276616c_15(value: &inventory_core::record::Value) -> Result<aws_sdk_quicksight::types::RefreshInterval, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_quicksight::types::RefreshInterval::from(value.as_str())), _ => Err(input_value_error("RefreshInterval")) } }
fn convert_resourceid_5265736f757263654964_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceId")) } }
fn convert_schedulerefreshonentity_5363686564756c65526566726573684f6e456e74697479_23(value: &inventory_core::record::Value) -> Result<aws_sdk_quicksight::types::ScheduleRefreshOnEntity, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[6981, 6983]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_quicksight::types::ScheduleRefreshOnEntity::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(6981).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_day_of_month(Some(convert_dayofmonth_4461794f664d6f6e7468_10(field_value)?)), None if false => return Err(input_value_error("missing required field DayOfMonth")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(6983).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_day_of_week(Some(convert_dayofweek_4461794f665765656b_9(field_value)?)), None if false => return Err(input_value_error("missing required field DayOfWeek")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ScheduleRefreshOnEntity")) } }
fn convert_dayofmonth_4461794f664d6f6e7468_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DayOfMonth")) } }
fn convert_dayofweek_4461794f665765656b_9(value: &inventory_core::record::Value) -> Result<aws_sdk_quicksight::types::DayOfWeek, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_quicksight::types::DayOfWeek::from(value.as_str())), _ => Err(input_value_error("DayOfWeek")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_timestamp_54696d657374616d70_9(value: &inventory_core::record::Value) -> Result<aws_sdk_quicksight::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_quicksight::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("Timestamp")) } }
pub(super) fn convert_create_refresh_schedule(output: &aws_sdk_quicksight::operation::create_refresh_schedule::CreateRefreshScheduleOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(21966).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.request_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23784).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.schedule_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.status;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0006(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_refresh_schedule();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[2485, 6749, 23764];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(2485).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_aws_account_id(Some(convert_awsaccountid_4177734163636f756e744964_12(field_value)?)), None if true => return Err(input_value_error("missing required field AwsAccountId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(6749).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_data_set_id(Some(convert_resourceid_5265736f757263654964_10(field_value)?)), None if true => return Err(input_value_error("missing required field DataSetId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23764).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_schedule(Some(convert_refreshschedule_526566726573685363686564756c65_15(field_value)?)), None if true => return Err(input_value_error("missing required field Schedule")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_refresh_schedule(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
