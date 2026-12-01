use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_paginationmaxresults_506167696e6174696f6e4d6178526573756c7473_20(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("PaginationMaxResults")), _ => Err(input_value_error("PaginationMaxResults")) } }
fn convert_paginationtoken_506167696e6174696f6e546f6b656e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PaginationToken")) } }
fn convert_resourcemanagedstatus_5265736f757263654d616e61676564537461747573_21(value: &inventory_core::record::Value) -> Result<aws_sdk_networkfirewall::types::ResourceManagedStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_networkfirewall::types::ResourceManagedStatus::from(value.as_str())), _ => Err(input_value_error("ResourceManagedStatus")) } }
fn convert_resourcemanagedtype_5265736f757263654d616e6167656454797065_19(value: &inventory_core::record::Value) -> Result<aws_sdk_networkfirewall::types::ResourceManagedType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_networkfirewall::types::ResourceManagedType::from(value.as_str())), _ => Err(input_value_error("ResourceManagedType")) } }
fn convert_rulegrouptype_52756c6547726f757054797065_13(value: &inventory_core::record::Value) -> Result<aws_sdk_networkfirewall::types::RuleGroupType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_networkfirewall::types::RuleGroupType::from(value.as_str())), _ => Err(input_value_error("RuleGroupType")) } }
fn convert_subscriptionstatus_537562736372697074696f6e537461747573_18(value: &inventory_core::record::Value) -> Result<aws_sdk_networkfirewall::types::SubscriptionStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_networkfirewall::types::SubscriptionStatus::from(value.as_str())), _ => Err(input_value_error("SubscriptionStatus")) } }
pub(super) fn convert_list_rule_groups(output: &aws_sdk_networkfirewall::operation::list_rule_groups::ListRuleGroupsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23159).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.rule_groups.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0012(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_rule_groups();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[15665, 16053, 17477, 23879, 26669, 28770];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15665).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_managed_type(Some(convert_resourcemanagedtype_5265736f757263654d616e6167656454797065_19(field_value)?)), None if false => return Err(input_value_error("missing required field ManagedType")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_paginationmaxresults_506167696e6174696f6e4d6178526573756c7473_20(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_paginationtoken_506167696e6174696f6e546f6b656e_15(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23879).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_scope(Some(convert_resourcemanagedstatus_5265736f757263654d616e61676564537461747573_21(field_value)?)), None if false => return Err(input_value_error("missing required field Scope")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26669).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_subscription_status(Some(convert_subscriptionstatus_537562736372697074696f6e537461747573_18(field_value)?)), None if false => return Err(input_value_error("missing required field SubscriptionStatus")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28770).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_type(Some(convert_rulegrouptype_52756c6547726f757054797065_13(field_value)?)), None if false => return Err(input_value_error("missing required field Type")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_rule_groups(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
