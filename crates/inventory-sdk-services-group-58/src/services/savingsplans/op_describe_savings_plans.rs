use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_paginationtoken_506167696e6174696f6e546f6b656e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PaginationToken")) } }
fn convert_savingsplanarnlist_536176696e6773506c616e41726e4c697374_18(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_savingsplanarn_536176696e6773506c616e41726e_14(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SavingsPlanArnList")) } }
fn convert_savingsplanarn_536176696e6773506c616e41726e_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SavingsPlanArn")) } }
fn convert_savingsplanfilterlist_536176696e6773506c616e46696c7465724c697374_21(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_savingsplans::types::SavingsPlanFilter>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_savingsplanfilter_536176696e6773506c616e46696c746572_17(value)).collect::<Result<Vec<aws_sdk_savingsplans::types::SavingsPlanFilter>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SavingsPlanFilterList")) } }
fn convert_savingsplanfilter_536176696e6773506c616e46696c746572_17(value: &inventory_core::record::Value) -> Result<aws_sdk_savingsplans::types::SavingsPlanFilter, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[41185, 48500]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_savingsplans::types::SavingsPlanFilter::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name(Some(convert_savingsplansfiltername_536176696e6773506c616e7346696c7465724e616d65_22(field_value)?)), None if false => return Err(input_value_error("missing required field name")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(48500).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_values(Some(convert_listofstrings_4c6973744f66537472696e6773_13(field_value)?)), None if false => return Err(input_value_error("missing required field values")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("SavingsPlanFilter")) } }
fn convert_listofstrings_4c6973744f66537472696e6773_13(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_string_537472696e67_6(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("ListOfStrings")) } }
fn convert_savingsplanidlist_536176696e6773506c616e49644c697374_17(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_savingsplanid_536176696e6773506c616e4964_13(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SavingsPlanIdList")) } }
fn convert_savingsplanid_536176696e6773506c616e4964_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SavingsPlanId")) } }
fn convert_savingsplanstatelist_536176696e6773506c616e53746174654c697374_20(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_savingsplans::types::SavingsPlanState>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_savingsplanstate_536176696e6773506c616e5374617465_16(value)).collect::<Result<Vec<aws_sdk_savingsplans::types::SavingsPlanState>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SavingsPlanStateList")) } }
fn convert_savingsplanstate_536176696e6773506c616e5374617465_16(value: &inventory_core::record::Value) -> Result<aws_sdk_savingsplans::types::SavingsPlanState, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_savingsplans::types::SavingsPlanState::from(value.as_str())), _ => Err(input_value_error("SavingsPlanState")) } }
fn convert_savingsplansfiltername_536176696e6773506c616e7346696c7465724e616d65_22(value: &inventory_core::record::Value) -> Result<aws_sdk_savingsplans::types::SavingsPlansFilterName, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_savingsplans::types::SavingsPlansFilterName::from(value.as_str())), _ => Err(input_value_error("SavingsPlansFilterName")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
pub(super) fn convert_describe_savings_plans(output: &aws_sdk_savingsplans::operation::describe_savings_plans::DescribeSavingsPlansOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(44965).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.savings_plans.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0008(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.describe_savings_plans();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[37288, 40582, 41342, 44956, 44958, 46342];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(37288).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_filters(Some(convert_savingsplanfilterlist_536176696e6773506c616e46696c7465724c697374_21(field_value)?)), None if false => return Err(input_value_error("missing required field filters")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None if false => return Err(input_value_error("missing required field maxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_paginationtoken_506167696e6174696f6e546f6b656e_15(field_value)?)), None if false => return Err(input_value_error("missing required field nextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44956).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_savings_plan_arns(Some(convert_savingsplanarnlist_536176696e6773506c616e41726e4c697374_18(field_value)?)), None if false => return Err(input_value_error("missing required field savingsPlanArns")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(44958).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_savings_plan_ids(Some(convert_savingsplanidlist_536176696e6773506c616e49644c697374_17(field_value)?)), None if false => return Err(input_value_error("missing required field savingsPlanIds")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_states(Some(convert_savingsplanstatelist_536176696e6773506c616e53746174654c697374_20(field_value)?)), None if false => return Err(input_value_error("missing required field states")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_describe_savings_plans(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
