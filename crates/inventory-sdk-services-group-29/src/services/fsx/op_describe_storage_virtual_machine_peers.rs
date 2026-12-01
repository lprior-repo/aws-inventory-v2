use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_storagevirtualmachinepeerfilters_53746f726167655669727475616c4d616368696e655065657246696c74657273_32(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_fsx::types::StorageVirtualMachinePeerFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_storagevirtualmachinepeerfilter_53746f726167655669727475616c4d616368696e655065657246696c746572_31(value)).collect::<Result<Vec<aws_sdk_fsx::types::StorageVirtualMachinePeerFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("StorageVirtualMachinePeerFilters")) } }
fn convert_storagevirtualmachinepeerfilter_53746f726167655669727475616c4d616368696e655065657246696c746572_31(value: &inventory_core::record::Value) -> Result<aws_sdk_fsx::types::StorageVirtualMachinePeerFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 29665]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_fsx::types::StorageVirtualMachinePeerFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_storagevirtualmachinepeerfiltername_53746f726167655669727475616c4d616368696e655065657246696c7465724e616d65_35(field_value)?)), None if false => return Err(input_value_error("missing required field Name")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_storagevirtualmachinepeerfiltervalues_53746f726167655669727475616c4d616368696e655065657246696c74657256616c756573_37(field_value)?)), None if false => return Err(input_value_error("missing required field Values")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("StorageVirtualMachinePeerFilter")) } }
fn convert_storagevirtualmachinepeerfiltername_53746f726167655669727475616c4d616368696e655065657246696c7465724e616d65_35(value: &inventory_core::record::Value) -> Result<aws_sdk_fsx::types::StorageVirtualMachinePeerFilterName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_fsx::types::StorageVirtualMachinePeerFilterName::from(value.as_str())), _ => Err(input_value_error("StorageVirtualMachinePeerFilterName")) } }
fn convert_storagevirtualmachinepeerfiltervalues_53746f726167655669727475616c4d616368696e655065657246696c74657256616c756573_37(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_storagevirtualmachinepeerfiltervalue_53746f726167655669727475616c4d616368696e655065657246696c74657256616c7565_36(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("StorageVirtualMachinePeerFilterValues")) } }
fn convert_storagevirtualmachinepeerfiltervalue_53746f726167655669727475616c4d616368696e655065657246696c74657256616c7565_36(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StorageVirtualMachinePeerFilterValue")) } }
fn convert_storagevirtualmachinepeerids_53746f726167655669727475616c4d616368696e6550656572496473_28(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_storagevirtualmachinepeerid_53746f726167655669727475616c4d616368696e65506565724964_27(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("StorageVirtualMachinePeerIds")) } }
fn convert_storagevirtualmachinepeerid_53746f726167655669727475616c4d616368696e65506565724964_27(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StorageVirtualMachinePeerId")) } }
pub(super) fn convert_describe_storage_virtual_machine_peers(output: &aws_sdk_fsx::operation::describe_storage_virtual_machine_peers::DescribeStorageVirtualMachinePeersOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(49817).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.storage_virtual_machine_peers.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0283(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.describe_storage_virtual_machine_peers();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[10655, 16053, 17477, 49816];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_storagevirtualmachinepeerfilters_53746f726167655669727475616c4d616368696e655065657246696c74657273_32(field_value)?)), None if false => return Err(input_value_error("missing required field Filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(49816).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_storage_virtual_machine_peer_ids(Some(convert_storagevirtualmachinepeerids_53746f726167655669727475616c4d616368696e6550656572496473_28(field_value)?)), None if false => return Err(input_value_error("missing required field StorageVirtualMachinePeerIds")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_storage_virtual_machine_peers(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
