use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_listresourceevaluationspageitemlimit_4c6973745265736f757263654576616c756174696f6e73506167654974656d4c696d6974_36(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("ListResourceEvaluationsPageItemLimit")), _ => Err(input_value_error("ListResourceEvaluationsPageItemLimit")) } }
fn convert_resourceevaluationfilters_5265736f757263654576616c756174696f6e46696c74657273_25(value: &inventory_core::record::Value) -> Result<aws_sdk_config::types::ResourceEvaluationFilters, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[9488, 9509, 27882]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_config::types::ResourceEvaluationFilters::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9488).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_evaluation_context_identifier(Some(convert_evaluationcontextidentifier_4576616c756174696f6e436f6e746578744964656e746966696572_27(field_value)?)), None if false => return Err(input_value_error("missing required field EvaluationContextIdentifier")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9509).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_evaluation_mode(Some(convert_evaluationmode_4576616c756174696f6e4d6f6465_14(field_value)?)), None if false => return Err(input_value_error("missing required field EvaluationMode")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27882).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_time_window(Some(convert_timewindow_54696d6557696e646f77_10(field_value)?)), None if false => return Err(input_value_error("missing required field TimeWindow")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ResourceEvaluationFilters")) } }
fn convert_evaluationcontextidentifier_4576616c756174696f6e436f6e746578744964656e746966696572_27(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("EvaluationContextIdentifier")) } }
fn convert_evaluationmode_4576616c756174696f6e4d6f6465_14(value: &inventory_core::record::Value) -> Result<aws_sdk_config::types::EvaluationMode, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_config::types::EvaluationMode::from(value.as_str())), _ => Err(input_value_error("EvaluationMode")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_timewindow_54696d6557696e646f77_10(value: &inventory_core::record::Value) -> Result<aws_sdk_config::types::TimeWindow, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[9102, 26077]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_config::types::TimeWindow::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9102).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_end_time(Some(convert_date_44617465_4(field_value)?)), None if false => return Err(input_value_error("missing required field EndTime")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26077).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_start_time(Some(convert_date_44617465_4(field_value)?)), None if false => return Err(input_value_error("missing required field StartTime")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("TimeWindow")) } }
fn convert_date_44617465_4(value: &inventory_core::record::Value) -> Result<aws_sdk_config::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_config::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("Date")) } }
pub(super) fn convert_list_resource_evaluations(output: &aws_sdk_config::operation::list_resource_evaluations::ListResourceEvaluationsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22334).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.resource_evaluations.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0113(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_resource_evaluations();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[10655, 15038, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_resourceevaluationfilters_5265736f757263654576616c756174696f6e46696c74657273_25(field_value)?)), None if false => return Err(input_value_error("missing required field Filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15038).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_limit(Some(convert_listresourceevaluationspageitemlimit_4c6973745265736f757263654576616c756174696f6e73506167654974656d4c696d6974_36(field_value)?)), None if false => return Err(input_value_error("missing required field Limit")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_resource_evaluations(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
