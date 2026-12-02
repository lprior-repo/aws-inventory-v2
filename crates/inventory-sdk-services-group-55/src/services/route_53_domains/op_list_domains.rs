use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_filterconditions_46696c746572436f6e646974696f6e73_16(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_route53domains::types::FilterCondition>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_filtercondition_46696c746572436f6e646974696f6e_15).collect::<Result<Vec<aws_sdk_route53domains::types::FilterCondition>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("FilterConditions")) } }
fn convert_filtercondition_46696c746572436f6e646974696f6e_15(value: &inventory_core::record::Value) -> Result<aws_sdk_route53domains::types::FilterCondition, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 18193, 29665]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_route53domains::types::FilterCondition::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_listdomainsattributename_4c697374446f6d61696e734174747269627574654e616d65_24(field_value)?)), None => return Err(input_value_error("missing required field Name")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18193).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_operator(Some(convert_operator_4f70657261746f72_8(field_value)?)), None => return Err(input_value_error("missing required field Operator")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_values_56616c756573_6(field_value)?)), None => return Err(input_value_error("missing required field Values")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("FilterCondition")) } }
fn convert_listdomainsattributename_4c697374446f6d61696e734174747269627574654e616d65_24(value: &inventory_core::record::Value) -> Result<aws_sdk_route53domains::types::ListDomainsAttributeName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_route53domains::types::ListDomainsAttributeName::from(value.as_str())), _ => Err(input_value_error("ListDomainsAttributeName")) } }
fn convert_operator_4f70657261746f72_8(value: &inventory_core::record::Value) -> Result<aws_sdk_route53domains::types::Operator, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_route53domains::types::Operator::from(value.as_str())), _ => Err(input_value_error("Operator")) } }
fn convert_pagemarker_506167654d61726b6572_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PageMarker")) } }
fn convert_pagemaxitems_506167654d61784974656d73_12(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("PageMaxItems")), _ => Err(input_value_error("PageMaxItems")) } }
fn convert_sortcondition_536f7274436f6e646974696f6e_13(value: &inventory_core::record::Value) -> Result<aws_sdk_route53domains::types::SortCondition, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[17136, 25401]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_route53domains::types::SortCondition::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_listdomainsattributename_4c697374446f6d61696e734174747269627574654e616d65_24(field_value)?)), None => return Err(input_value_error("missing required field Name")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25401).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_order(Some(convert_sortorder_536f72744f72646572_9(field_value)?)), None => return Err(input_value_error("missing required field SortOrder")), }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("SortCondition")) } }
fn convert_sortorder_536f72744f72646572_9(value: &inventory_core::record::Value) -> Result<aws_sdk_route53domains::types::SortOrder, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_route53domains::types::SortOrder::from(value.as_str())), _ => Err(input_value_error("SortOrder")) } }
fn convert_values_56616c756573_6(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(convert_value_56616c7565_5).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("Values")) } }
fn convert_value_56616c7565_5(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Value")) } }
pub(super) fn convert_list_domains(output: &aws_sdk_route53domains::operation::list_domains::ListDomainsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(8326).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.domains.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::shared::output_shapes_000::convert_shape_0002(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(17454).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.next_page_marker.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_domains();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[10608, 15756, 15984, 25393];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10608).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter_conditions(Some(convert_filterconditions_46696c746572436f6e646974696f6e73_16(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15756).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_marker(Some(convert_pagemarker_506167654d61726b6572_10(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15984).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_items(Some(convert_pagemaxitems_506167654d61784974656d73_12(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25393).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_condition(Some(convert_sortcondition_536f7274436f6e646974696f6e_13(field_value)?)), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_list_domains(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
