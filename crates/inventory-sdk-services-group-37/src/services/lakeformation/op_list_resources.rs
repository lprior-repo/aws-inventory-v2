use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_filterconditionlist_46696c746572436f6e646974696f6e4c697374_19(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_lakeformation::types::FilterCondition>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_filtercondition_46696c746572436f6e646974696f6e_15(value)).collect::<Result<Vec<aws_sdk_lakeformation::types::FilterCondition>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("FilterConditionList")) } }
fn convert_filtercondition_46696c746572436f6e646974696f6e_15(value: &inventory_core::record::Value) -> Result<aws_sdk_lakeformation::types::FilterCondition, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[4732, 10437, 26508]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lakeformation::types::FilterCondition::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4732).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_comparison_operator(Some(convert_comparisonoperator_436f6d70617269736f6e4f70657261746f72_18(field_value)?)), None if false => return Err(input_value_error("missing required field ComparisonOperator")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10437).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_field(Some(convert_fieldnamestring_4669656c644e616d65537472696e67_15(field_value)?)), None if false => return Err(input_value_error("missing required field Field")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26508).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_string_value_list(Some(convert_stringvaluelist_537472696e6756616c75654c697374_15(field_value)?)), None if false => return Err(input_value_error("missing required field StringValueList")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("FilterCondition")) } }
fn convert_comparisonoperator_436f6d70617269736f6e4f70657261746f72_18(value: &inventory_core::record::Value) -> Result<aws_sdk_lakeformation::types::ComparisonOperator, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lakeformation::types::ComparisonOperator::from(value.as_str())), _ => Err(input_value_error("ComparisonOperator")) } }
fn convert_fieldnamestring_4669656c644e616d65537472696e67_15(value: &inventory_core::record::Value) -> Result<aws_sdk_lakeformation::types::FieldNameString, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lakeformation::types::FieldNameString::from(value.as_str())), _ => Err(input_value_error("FieldNameString")) } }
fn convert_pagesize_5061676553697a65_8(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("PageSize")), _ => Err(input_value_error("PageSize")) } }
fn convert_stringvaluelist_537472696e6756616c75654c697374_15(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_stringvalue_537472696e6756616c7565_11(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("StringValueList")) } }
fn convert_stringvalue_537472696e6756616c7565_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StringValue")) } }
fn convert_token_546f6b656e_5(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Token")) } }
pub(super) fn convert_list_resources(output: &aws_sdk_lakeformation::operation::list_resources::ListResourcesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22354).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.resource_info_list.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0017(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_resources();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[10607, 16053, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10607).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filter_condition_list(Some(convert_filterconditionlist_46696c746572436f6e646974696f6e4c697374_19(field_value)?)), None if false => return Err(input_value_error("missing required field FilterConditionList")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_pagesize_5061676553697a65_8(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_token_546f6b656e_5(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_resources(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
