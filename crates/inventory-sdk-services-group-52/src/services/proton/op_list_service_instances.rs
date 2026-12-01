use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_listserviceinstancesfilterlist_4c69737453657276696365496e7374616e63657346696c7465724c697374_30(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_proton::types::ListServiceInstancesFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_listserviceinstancesfilter_4c69737453657276696365496e7374616e63657346696c746572_26(value)).collect::<Result<Vec<aws_sdk_proton::types::ListServiceInstancesFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ListServiceInstancesFilterList")) } }
fn convert_listserviceinstancesfilter_4c69737453657276696365496e7374616e63657346696c746572_26(value: &inventory_core::record::Value) -> Result<aws_sdk_proton::types::ListServiceInstancesFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[39430, 48484]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_proton::types::ListServiceInstancesFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39430).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_listserviceinstancesfilterby_4c69737453657276696365496e7374616e63657346696c7465724279_28(field_value)?)), None if false => return Err(input_value_error("missing required field key")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_value(Some(convert_listserviceinstancesfiltervalue_4c69737453657276696365496e7374616e63657346696c74657256616c7565_31(field_value)?)), None if false => return Err(input_value_error("missing required field value")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ListServiceInstancesFilter")) } }
fn convert_listserviceinstancesfilterby_4c69737453657276696365496e7374616e63657346696c7465724279_28(value: &inventory_core::record::Value) -> Result<aws_sdk_proton::types::ListServiceInstancesFilterBy, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_proton::types::ListServiceInstancesFilterBy::from(value.as_str())), _ => Err(input_value_error("ListServiceInstancesFilterBy")) } }
fn convert_listserviceinstancesfiltervalue_4c69737453657276696365496e7374616e63657346696c74657256616c7565_31(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ListServiceInstancesFilterValue")) } }
fn convert_listserviceinstancessortby_4c69737453657276696365496e7374616e636573536f72744279_26(value: &inventory_core::record::Value) -> Result<aws_sdk_proton::types::ListServiceInstancesSortBy, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_proton::types::ListServiceInstancesSortBy::from(value.as_str())), _ => Err(input_value_error("ListServiceInstancesSortBy")) } }
fn convert_maxpageresults_4d617850616765526573756c7473_14(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxPageResults")), _ => Err(input_value_error("MaxPageResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_resourcename_5265736f757263654e616d65_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ResourceName")) } }
fn convert_sortorder_536f72744f72646572_9(value: &inventory_core::record::Value) -> Result<aws_sdk_proton::types::SortOrder, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_proton::types::SortOrder::from(value.as_str())), _ => Err(input_value_error("SortOrder")) } }
pub(super) fn convert_list_service_instances(output: &aws_sdk_proton::operation::list_service_instances::ListServiceInstancesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(45459).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.service_instances;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0035(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_service_instances();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[37288, 40582, 41342, 45470, 45883, 45892];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37288).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_listserviceinstancesfilterlist_4c69737453657276696365496e7374616e63657346696c7465724c697374_30(field_value)?)), None if false => return Err(input_value_error("missing required field filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxpageresults_4d617850616765526573756c7473_14(field_value)?)), None if false => return Err(input_value_error("missing required field maxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field nextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(45470).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_service_name(Some(convert_resourcename_5265736f757263654e616d65_12(field_value)?)), None if false => return Err(input_value_error("missing required field serviceName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(45883).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_by(Some(convert_listserviceinstancessortby_4c69737453657276696365496e7374616e636573536f72744279_26(field_value)?)), None if false => return Err(input_value_error("missing required field sortBy")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(45892).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_order(Some(convert_sortorder_536f72744f72646572_9(field_value)?)), None if false => return Err(input_value_error("missing required field sortOrder")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_service_instances(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
