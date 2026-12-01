use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_applicationname_4170706c69636174696f6e4e616d65_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ApplicationName")) } }
fn convert_listsnapshotslimit_4c697374536e617073686f74734c696d6974_18(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("ListSnapshotsLimit")), _ => Err(input_value_error("ListSnapshotsLimit")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_snapshotinitiator_536e617073686f74496e69746961746f72_17(value: &inventory_core::record::Value) -> Result<aws_sdk_kinesisanalyticsv2::types::SnapshotInitiator, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kinesisanalyticsv2::types::SnapshotInitiator::from(value.as_str())), _ => Err(input_value_error("SnapshotInitiator")) } }
fn convert_snapshotinitiatoroperation_536e617073686f74496e69746961746f724f7065726174696f6e_26(value: &inventory_core::record::Value) -> Result<aws_sdk_kinesisanalyticsv2::types::SnapshotInitiatorOperation, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kinesisanalyticsv2::types::SnapshotInitiatorOperation::from(value.as_str())), _ => Err(input_value_error("SnapshotInitiatorOperation")) } }
fn convert_snapshotstatus_536e617073686f74537461747573_14(value: &inventory_core::record::Value) -> Result<aws_sdk_kinesisanalyticsv2::types::SnapshotStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_kinesisanalyticsv2::types::SnapshotStatus::from(value.as_str())), _ => Err(input_value_error("SnapshotStatus")) } }
pub(super) fn convert_list_snapshots(output: &aws_sdk_kinesisanalyticsv2::operation::list_snapshots::ListSnapshotsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25269).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.snapshot_info_list;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0012(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_snapshots();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[15038, 17477, 25270, 25271, 25297, 25427];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15038).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_limit(Some(convert_listsnapshotslimit_4c697374536e617073686f74734c696d6974_18(field_value)?)), None if false => return Err(input_value_error("missing required field Limit")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25270).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_snapshot_initiator(Some(convert_snapshotinitiator_536e617073686f74496e69746961746f72_17(field_value)?)), None if false => return Err(input_value_error("missing required field SnapshotInitiator")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25271).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_snapshot_initiator_operation(Some(convert_snapshotinitiatoroperation_536e617073686f74496e69746961746f724f7065726174696f6e_26(field_value)?)), None if false => return Err(input_value_error("missing required field SnapshotInitiatorOperation")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25297).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_snapshot_status(Some(convert_snapshotstatus_536e617073686f74537461747573_14(field_value)?)), None if false => return Err(input_value_error("missing required field SnapshotStatus")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25427).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_source_application_name(Some(convert_applicationname_4170706c69636174696f6e4e616d65_15(field_value)?)), None if false => return Err(input_value_error("missing required field SourceApplicationName")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_snapshots(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
