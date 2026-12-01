use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_integer_496e7465676572_7(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("Integer")), _ => Err(input_value_error("Integer")) } }
fn convert_listdatasetsfilter_4c697374446174617365747346696c746572_18(value: &inventory_core::record::Value) -> Result<aws_sdk_bedrockagentcorecontrol::types::ListDatasetsFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[50291]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_bedrockagentcorecontrol::types::ListDatasetsFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(50291).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_example_count_by_field(Some(convert_examplecountbyfieldconditionlist_4578616d706c65436f756e7442794669656c64436f6e646974696f6e4c697374_32(field_value)?)), None if false => return Err(input_value_error("missing required field exampleCountByField")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ListDatasetsFilter")) } }
fn convert_examplecountbyfieldconditionlist_4578616d706c65436f756e7442794669656c64436f6e646974696f6e4c697374_32(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_bedrockagentcorecontrol::types::ExampleCountByFieldCondition>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_examplecountbyfieldcondition_4578616d706c65436f756e7442794669656c64436f6e646974696f6e_28(value)).collect::<Result<Vec<aws_sdk_bedrockagentcorecontrol::types::ExampleCountByFieldCondition>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ExampleCountByFieldConditionList")) } }
fn convert_examplecountbyfieldcondition_4578616d706c65436f756e7442794669656c64436f6e646974696f6e_28(value: &inventory_core::record::Value) -> Result<aws_sdk_bedrockagentcorecontrol::types::ExampleCountByFieldCondition, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[31602, 40478, 40911]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_bedrockagentcorecontrol::types::ExampleCountByFieldCondition::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(31602).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_any_of(Some(convert_examplefieldlist_4578616d706c654669656c644c697374_16(field_value)?)), None if false => return Err(input_value_error("missing required field anyOf")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40478).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max(Some(convert_long_4c6f6e67_4(field_value)?)), None if false => return Err(input_value_error("missing required field max")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40911).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_min(Some(convert_long_4c6f6e67_4(field_value)?)), None if false => return Err(input_value_error("missing required field min")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ExampleCountByFieldCondition")) } }
fn convert_examplefieldlist_4578616d706c654669656c644c697374_16(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_bedrockagentcorecontrol::types::ExampleField>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_examplefield_4578616d706c654669656c64_12(value)).collect::<Result<Vec<aws_sdk_bedrockagentcorecontrol::types::ExampleField>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ExampleFieldList")) } }
fn convert_examplefield_4578616d706c654669656c64_12(value: &inventory_core::record::Value) -> Result<aws_sdk_bedrockagentcorecontrol::types::ExampleField, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_bedrockagentcorecontrol::types::ExampleField::from(value.as_str())), _ => Err(input_value_error("ExampleField")) } }
fn convert_long_4c6f6e67_4(value: &inventory_core::record::Value) -> Result<i64, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i64>::try_from(*value).map_err(|_| input_value_error("Long")), _ => Err(input_value_error("Long")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
pub(super) fn convert_list_datasets(output: &aws_sdk_bedrockagentcorecontrol::operation::list_datasets::ListDatasetsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(35085).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.datasets;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0092(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_datasets();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[37248, 40582, 41342];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37248).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter(Some(convert_listdatasetsfilter_4c697374446174617365747346696c746572_18(field_value)?)), None if false => return Err(input_value_error("missing required field filter")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_integer_496e7465676572_7(field_value)?)), None if false => return Err(input_value_error("missing required field maxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field nextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_datasets(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
