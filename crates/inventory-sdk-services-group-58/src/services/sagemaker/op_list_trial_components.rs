use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_experimententityname_4578706572696d656e74456e746974794e616d65_20(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ExperimentEntityName")) } }
fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_nexttoken_4e657874546f6b656e_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("NextToken")) } }
fn convert_sortorder_536f72744f72646572_9(value: &inventory_core::record::Value) -> Result<aws_sdk_sagemaker::types::SortOrder, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_sagemaker::types::SortOrder::from(value.as_str())), _ => Err(input_value_error("SortOrder")) } }
fn convert_sorttrialcomponentsby_536f7274547269616c436f6d706f6e656e74734279_21(value: &inventory_core::record::Value) -> Result<aws_sdk_sagemaker::types::SortTrialComponentsBy, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_sagemaker::types::SortTrialComponentsBy::from(value.as_str())), _ => Err(input_value_error("SortTrialComponentsBy")) } }
fn convert_string256_537472696e67323536_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String256")) } }
fn convert_timestamp_54696d657374616d70_9(value: &inventory_core::record::Value) -> Result<aws_sdk_sagemaker::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_sagemaker::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("Timestamp")) } }
pub(super) fn convert_list_trial_components(output: &aws_sdk_sagemaker::operation::list_trial_components::ListTrialComponentsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28640).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.trial_component_summaries.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0524(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_trial_components();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[5960, 5967, 9934, 16053, 17477, 25389, 25401, 25429, 28641];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5960).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_created_after(Some(convert_timestamp_54696d657374616d70_9(field_value)?)), None if false => return Err(input_value_error("missing required field CreatedAfter")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5967).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_created_before(Some(convert_timestamp_54696d657374616d70_9(field_value)?)), None if false => return Err(input_value_error("missing required field CreatedBefore")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9934).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_experiment_name(Some(convert_experimententityname_4578706572696d656e74456e746974794e616d65_20(field_value)?)), None if false => return Err(input_value_error("missing required field ExperimentName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_nexttoken_4e657874546f6b656e_9(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25389).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_by(Some(convert_sorttrialcomponentsby_536f7274547269616c436f6d706f6e656e74734279_21(field_value)?)), None if false => return Err(input_value_error("missing required field SortBy")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25401).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_order(Some(convert_sortorder_536f72744f72646572_9(field_value)?)), None if false => return Err(input_value_error("missing required field SortOrder")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(25429).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_source_arn(Some(convert_string256_537472696e67323536_9(field_value)?)), None if false => return Err(input_value_error("missing required field SourceArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(28641).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_trial_name(Some(convert_experimententityname_4578706572696d656e74456e746974794e616d65_20(field_value)?)), None if false => return Err(input_value_error("missing required field TrialName")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_trial_components(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
