use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_accountid_4163636f756e744944_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AccountID")) } }
fn convert_describesourceserversrequestfilters_4465736372696265536f75726365536572766572735265717565737446696c74657273_35(value: &inventory_core::record::Value) -> Result<aws_sdk_mgn::types::DescribeSourceServersRequestFilters, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[31726, 39083, 39935, 44024, 46038]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_mgn::types::DescribeSourceServersRequestFilters::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31726).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_application_ids(Some(convert_describesourceserversrequestapplicationids_4465736372696265536f7572636553657276657273526571756573744170706c69636174696f6e494473_42(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39083).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_is_archived(Some(convert_boolean_426f6f6c65616e_7(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39935).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_life_cycle_states(Some(convert_lifecyclestates_4c6966654379636c65537461746573_15(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44024).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_replication_types(Some(convert_replicationtypes_5265706c69636174696f6e5479706573_16(field_value)?)), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46038).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_source_server_ids(Some(convert_describesourceserversrequestfiltersids_4465736372696265536f75726365536572766572735265717565737446696c74657273494473_38(field_value)?)), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("DescribeSourceServersRequestFilters")) } }
fn convert_boolean_426f6f6c65616e_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("Boolean")) } }
fn convert_describesourceserversrequestapplicationids_4465736372696265536f7572636553657276657273526571756573744170706c69636174696f6e494473_42(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_applicationid_4170706c69636174696f6e4944_13).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DescribeSourceServersRequestApplicationIDs")) } }
fn convert_applicationid_4170706c69636174696f6e4944_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ApplicationID")) } }
fn convert_describesourceserversrequestfiltersids_4465736372696265536f75726365536572766572735265717565737446696c74657273494473_38(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_sourceserverid_536f757263655365727665724944_14).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DescribeSourceServersRequestFiltersIDs")) } }
fn convert_lifecyclestates_4c6966654379636c65537461746573_15(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_mgn::types::LifeCycleState>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_lifecyclestate_4c6966654379636c655374617465_14).collect::<Result<Vec<aws_sdk_mgn::types::LifeCycleState>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("LifeCycleStates")) } }
fn convert_lifecyclestate_4c6966654379636c655374617465_14(value: &inventory_core::record::Value) -> Result<aws_sdk_mgn::types::LifeCycleState, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_mgn::types::LifeCycleState::from(value.as_str())), _ => Err(input_value_error("LifeCycleState")) } }
fn convert_maxresultstype_4d6178526573756c747354797065_14(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResultsType")), _ => Err(input_value_error("MaxResultsType")) } }
fn convert_paginationtoken_506167696e6174696f6e546f6b656e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PaginationToken")) } }
fn convert_replicationtypes_5265706c69636174696f6e5479706573_16(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_mgn::types::ReplicationType>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_replicationtype_5265706c69636174696f6e54797065_15).collect::<Result<Vec<aws_sdk_mgn::types::ReplicationType>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ReplicationTypes")) } }
fn convert_replicationtype_5265706c69636174696f6e54797065_15(value: &inventory_core::record::Value) -> Result<aws_sdk_mgn::types::ReplicationType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_mgn::types::ReplicationType::from(value.as_str())), _ => Err(input_value_error("ReplicationType")) } }
fn convert_sourceserverid_536f757263655365727665724944_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SourceServerID")) } }
pub(super) fn convert_describe_source_servers(output: &aws_sdk_mgn::operation::describe_source_servers::DescribeSourceServersOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(39287).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.items.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_002::convert_shape_0072(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_token.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.describe_source_servers();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[30805, 37288, 40582, 41342];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30805).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_account_id(Some(convert_accountid_4163636f756e744944_9(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37288).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_describesourceserversrequestfilters_4465736372696265536f75726365536572766572735265717565737446696c74657273_35(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresultstype_4d6178526573756c747354797065_14(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_paginationtoken_506167696e6174696f6e546f6b656e_15(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_describe_source_servers(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
