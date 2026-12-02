use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_controloperationfilter_436f6e74726f6c4f7065726174696f6e46696c746572_22(value: &inventory_core::record::Value) -> Result<aws_sdk_controltower::types::ControlOperationFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[34404, 34412, 36222, 46390, 47002]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_controltower::types::ControlOperationFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34404).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_control_identifiers(Some(convert_controlidentifiers_436f6e74726f6c4964656e74696669657273_18(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34412).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_control_operation_types(Some(convert_controloperationtypes_436f6e74726f6c4f7065726174696f6e5479706573_21(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(36222).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_enabled_control_identifiers(Some(convert_enabledcontrolidentifiers_456e61626c6564436f6e74726f6c4964656e74696669657273_25(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46390).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_statuses(Some(convert_controloperationstatuses_436f6e74726f6c4f7065726174696f6e5374617475736573_24(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(47002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_target_identifiers(Some(convert_targetidentifiers_5461726765744964656e74696669657273_17(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ControlOperationFilter")) } }
fn convert_controlidentifiers_436f6e74726f6c4964656e74696669657273_18(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_controlidentifier_436f6e74726f6c4964656e746966696572_17).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ControlIdentifiers")) } }
fn convert_controlidentifier_436f6e74726f6c4964656e746966696572_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ControlIdentifier")) } }
fn convert_controloperationstatuses_436f6e74726f6c4f7065726174696f6e5374617475736573_24(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_controltower::types::ControlOperationStatus>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_controloperationstatus_436f6e74726f6c4f7065726174696f6e537461747573_22).collect::<Result<Vec<aws_sdk_controltower::types::ControlOperationStatus>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ControlOperationStatuses")) } }
fn convert_controloperationstatus_436f6e74726f6c4f7065726174696f6e537461747573_22(value: &inventory_core::record::Value) -> Result<aws_sdk_controltower::types::ControlOperationStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_controltower::types::ControlOperationStatus::from(value.as_str())), _ => Err(input_value_error("ControlOperationStatus")) } }
fn convert_controloperationtypes_436f6e74726f6c4f7065726174696f6e5479706573_21(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_controltower::types::ControlOperationType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_controloperationtype_436f6e74726f6c4f7065726174696f6e54797065_20).collect::<Result<Vec<aws_sdk_controltower::types::ControlOperationType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ControlOperationTypes")) } }
fn convert_controloperationtype_436f6e74726f6c4f7065726174696f6e54797065_20(value: &inventory_core::record::Value) -> Result<aws_sdk_controltower::types::ControlOperationType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_controltower::types::ControlOperationType::from(value.as_str())), _ => Err(input_value_error("ControlOperationType")) } }
fn convert_enabledcontrolidentifiers_456e61626c6564436f6e74726f6c4964656e74696669657273_25(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_arn_41726e_3).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("EnabledControlIdentifiers")) } }
fn convert_arn_41726e_3(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Arn")) } }
fn convert_listcontroloperationsmaxresults_4c697374436f6e74726f6c4f7065726174696f6e734d6178526573756c7473_31(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("ListControlOperationsMaxResults")), _ => Err(input_value_error("ListControlOperationsMaxResults")) } }
fn convert_listcontroloperationsnexttoken_4c697374436f6e74726f6c4f7065726174696f6e734e657874546f6b656e_30(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ListControlOperationsNextToken")) } }
fn convert_targetidentifiers_5461726765744964656e74696669657273_17(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_targetidentifier_5461726765744964656e746966696572_16).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("TargetIdentifiers")) } }
fn convert_targetidentifier_5461726765744964656e746966696572_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TargetIdentifier")) } }
pub(super) fn convert_list_control_operations(output: &aws_sdk_controltower::operation::list_control_operations::ListControlOperationsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(34413).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.control_operations;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0003(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_control_operations();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[37248, 40582, 41342];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37248).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter(Some(convert_controloperationfilter_436f6e74726f6c4f7065726174696f6e46696c746572_22(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_listcontroloperationsmaxresults_4c697374436f6e74726f6c4f7065726174696f6e734d6178526573756c7473_31(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_listcontroloperationsnexttoken_4c697374436f6e74726f6c4f7065726174696f6e734e657874546f6b656e_30(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_control_operations(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
