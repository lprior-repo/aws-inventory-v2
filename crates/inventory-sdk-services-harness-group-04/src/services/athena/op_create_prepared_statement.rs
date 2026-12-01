use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_descriptionstring_4465736372697074696f6e537472696e67_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("DescriptionString")) } }
fn convert_querystring_5175657279537472696e67_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("QueryString")) } }
fn convert_statementname_53746174656d656e744e616d65_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("StatementName")) } }
fn convert_workgroupname_576f726b47726f75704e616d65_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("WorkGroupName")) } }
pub(super) fn convert_create_prepared_statement(output: &aws_sdk_athena::operation::create_prepared_statement::CreatePreparedStatementOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_prepared_statement();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[7534, 20751, 26171, 30431];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_descriptionstring_4465736372697074696f6e537472696e67_17(field_value)?)), None if false => return Err(input_value_error("missing required field Description")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20751).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_query_statement(Some(convert_querystring_5175657279537472696e67_11(field_value)?)), None if true => return Err(input_value_error("missing required field QueryStatement")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26171).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_statement_name(Some(convert_statementname_53746174656d656e744e616d65_13(field_value)?)), None if true => return Err(input_value_error("missing required field StatementName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30431).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_work_group(Some(convert_workgroupname_576f726b47726f75704e616d65_13(field_value)?)), None if true => return Err(input_value_error("missing required field WorkGroup")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_prepared_statement(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
