use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_compliancestringfilterlist_436f6d706c69616e6365537472696e6746696c7465724c697374_26(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_ssm::types::ComplianceStringFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_compliancestringfilter_436f6d706c69616e6365537472696e6746696c746572_22(value)).collect::<Result<Vec<aws_sdk_ssm::types::ComplianceStringFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ComplianceStringFilterList")) } }
fn convert_compliancestringfilter_436f6d706c69616e6365537472696e6746696c746572_22(value: &inventory_core::record::Value) -> Result<aws_sdk_ssm::types::ComplianceStringFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[14138, 28770, 29665]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_ssm::types::ComplianceStringFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_compliancestringfilterkey_436f6d706c69616e6365537472696e6746696c7465724b6579_25(field_value)?)), None if false => return Err(input_value_error("missing required field Key")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28770).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_type(Some(convert_compliancequeryoperatortype_436f6d706c69616e636551756572794f70657261746f7254797065_27(field_value)?)), None if false => return Err(input_value_error("missing required field Type")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_compliancestringfiltervaluelist_436f6d706c69616e6365537472696e6746696c74657256616c75654c697374_31(field_value)?)), None if false => return Err(input_value_error("missing required field Values")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("ComplianceStringFilter")) } }
fn convert_compliancequeryoperatortype_436f6d706c69616e636551756572794f70657261746f7254797065_27(value: &inventory_core::record::Value) -> Result<aws_sdk_ssm::types::ComplianceQueryOperatorType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_ssm::types::ComplianceQueryOperatorType::from(value.as_str())), _ => Err(input_value_error("ComplianceQueryOperatorType")) } }
fn convert_compliancestringfilterkey_436f6d706c69616e6365537472696e6746696c7465724b6579_25(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ComplianceStringFilterKey")) } }
fn convert_compliancestringfiltervaluelist_436f6d706c69616e6365537472696e6746696c74657256616c75654c697374_31(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_compliancefiltervalue_436f6d706c69616e636546696c74657256616c7565_21(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ComplianceStringFilterValueList")) } }
fn convert_compliancefiltervalue_436f6d706c69616e636546696c74657256616c7565_21(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ComplianceFilterValue")) } }
fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
pub(super) fn convert_list_resource_compliance_summaries(output: &aws_sdk_ssm::operation::list_resource_compliance_summaries::ListResourceComplianceSummariesOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22301).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.resource_compliance_summary_items.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0169(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_resource_compliance_summaries();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[10655, 16053, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(10655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_compliancestringfilterlist_436f6d706c69616e6365537472696e6746696c7465724c697374_26(field_value)?)), None if false => return Err(input_value_error("missing required field Filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_resource_compliance_summaries(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
