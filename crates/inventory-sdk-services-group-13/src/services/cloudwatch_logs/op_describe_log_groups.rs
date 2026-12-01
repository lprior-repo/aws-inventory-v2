use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_accountids_4163636f756e74496473_10(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_accountid_4163636f756e744964_9(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("AccountIds")) } }
fn convert_accountid_4163636f756e744964_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AccountId")) } }
fn convert_describelimit_44657363726962654c696d6974_13(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("DescribeLimit")), _ => Err(input_value_error("DescribeLimit")) } }
fn convert_describeloggroupsloggroupidentifiers_44657363726962654c6f6747726f7570734c6f6747726f75704964656e74696669657273_36(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_loggroupidentifier_4c6f6747726f75704964656e746966696572_18(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("DescribeLogGroupsLogGroupIdentifiers")) } }
fn convert_includelinkedaccounts_496e636c7564654c696e6b65644163636f756e7473_21(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("IncludeLinkedAccounts")) } }
fn convert_loggroupclass_4c6f6747726f7570436c617373_13(value: &inventory_core::record::Value) -> Result<aws_sdk_cloudwatchlogs::types::LogGroupClass, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_cloudwatchlogs::types::LogGroupClass::from(value.as_str())), _ => Err(input_value_error("LogGroupClass")) } }
fn convert_loggroupidentifier_4c6f6747726f75704964656e746966696572_18(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LogGroupIdentifier")) } }
fn convert_loggroupname_4c6f6747726f75704e616d65_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LogGroupName")) } }
fn convert_loggroupnamepattern_4c6f6747726f75704e616d655061747465726e_19(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LogGroupNamePattern")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
pub(super) fn convert_describe_log_groups(output: &aws_sdk_cloudwatchlogs::operation::describe_log_groups::DescribeLogGroupsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(40174).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.log_groups.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0085(member, 0, exclusions, excluded_fields)?)));
        }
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
    let builder = client.describe_log_groups();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[30809, 38463, 39966, 40163, 40167, 40169, 40170, 41342];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30809).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_account_identifiers(Some(convert_accountids_4163636f756e74496473_10(field_value)?)), None if false => return Err(input_value_error("missing required field accountIdentifiers")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(38463).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_include_linked_accounts(Some(convert_includelinkedaccounts_496e636c7564654c696e6b65644163636f756e7473_21(field_value)?)), None if false => return Err(input_value_error("missing required field includeLinkedAccounts")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(39966).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_limit(Some(convert_describelimit_44657363726962654c696d6974_13(field_value)?)), None if false => return Err(input_value_error("missing required field limit")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40163).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_log_group_class(Some(convert_loggroupclass_4c6f6747726f7570436c617373_13(field_value)?)), None if false => return Err(input_value_error("missing required field logGroupClass")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40167).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_log_group_identifiers(Some(convert_describeloggroupsloggroupidentifiers_44657363726962654c6f6747726f7570734c6f6747726f75704964656e74696669657273_36(field_value)?)), None if false => return Err(input_value_error("missing required field logGroupIdentifiers")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40169).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_log_group_name_pattern(Some(convert_loggroupnamepattern_4c6f6747726f75704e616d655061747465726e_19(field_value)?)), None if false => return Err(input_value_error("missing required field logGroupNamePattern")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40170).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_log_group_name_prefix(Some(convert_loggroupname_4c6f6747726f75704e616d65_12(field_value)?)), None if false => return Err(input_value_error("missing required field logGroupNamePrefix")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field nextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_log_groups(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
