use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_booleanoptional_426f6f6c65616e4f7074696f6e616c_15(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("BooleanOptional")) } }
fn convert_integeroptional_496e74656765724f7074696f6e616c_15(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("IntegerOptional")), _ => Err(input_value_error("IntegerOptional")) } }
fn convert_scheduledactionfilterlist_5363686564756c6564416374696f6e46696c7465724c697374_25(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_redshift::types::ScheduledActionFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_scheduledactionfilter_5363686564756c6564416374696f6e46696c746572_21(value)).collect::<Result<Vec<aws_sdk_redshift::types::ScheduledActionFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ScheduledActionFilterList")) } }
fn convert_scheduledactionfilter_5363686564756c6564416374696f6e46696c746572_21(value: &inventory_core::record::Value) -> Result<aws_sdk_redshift::types::ScheduledActionFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 29665]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_redshift::types::ScheduledActionFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_scheduledactionfiltername_5363686564756c6564416374696f6e46696c7465724e616d65_25(field_value)?)), None if true => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_valuestringlist_56616c7565537472696e674c697374_15(field_value)?)), None if true => return Err(input_value_error("missing required field Values")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ScheduledActionFilter")) } }
fn convert_scheduledactionfiltername_5363686564756c6564416374696f6e46696c7465724e616d65_25(value: &inventory_core::record::Value) -> Result<aws_sdk_redshift::types::ScheduledActionFilterName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_redshift::types::ScheduledActionFilterName::from(value.as_str())), _ => Err(input_value_error("ScheduledActionFilterName")) } }
fn convert_scheduledactiontypevalues_5363686564756c6564416374696f6e5479706556616c756573_25(value: &inventory_core::record::Value) -> Result<aws_sdk_redshift::types::ScheduledActionTypeValues, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_redshift::types::ScheduledActionTypeValues::from(value.as_str())), _ => Err(input_value_error("ScheduledActionTypeValues")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_tstamp_545374616d70_6(value: &inventory_core::record::Value) -> Result<aws_sdk_redshift::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_redshift::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("TStamp")) } }
fn convert_valuestringlist_56616c7565537472696e674c697374_15(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_string_537472696e67_6(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ValueStringList")) } }
pub(super) fn convert_describe_scheduled_actions(output: &aws_sdk_redshift::operation::describe_scheduled_actions::DescribeScheduledActionsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(15756).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.marker.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23798).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.scheduled_actions.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0100(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.describe_scheduled_actions();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[417, 9102, 10655, 15756, 16047, 23796, 26077, 27151];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(417).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_active(Some(convert_booleanoptional_426f6f6c65616e4f7074696f6e616c_15(field_value)?)), None if false => return Err(input_value_error("missing required field Active")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9102).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_end_time(Some(convert_tstamp_545374616d70_6(field_value)?)), None if false => return Err(input_value_error("missing required field EndTime")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_scheduledactionfilterlist_5363686564756c6564416374696f6e46696c7465724c697374_25(field_value)?)), None if false => return Err(input_value_error("missing required field Filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15756).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_marker(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field Marker")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16047).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_records(Some(convert_integeroptional_496e74656765724f7074696f6e616c_15(field_value)?)), None if false => return Err(input_value_error("missing required field MaxRecords")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23796).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_scheduled_action_name(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field ScheduledActionName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26077).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_start_time(Some(convert_tstamp_545374616d70_6(field_value)?)), None if false => return Err(input_value_error("missing required field StartTime")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27151).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_target_action_type(Some(convert_scheduledactiontypevalues_5363686564756c6564416374696f6e5479706556616c756573_25(field_value)?)), None if false => return Err(input_value_error("missing required field TargetActionType")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_scheduled_actions(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
