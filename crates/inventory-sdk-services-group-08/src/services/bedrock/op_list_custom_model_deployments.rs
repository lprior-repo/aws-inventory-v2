use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_custommodelarn_437573746f6d4d6f64656c41726e_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("CustomModelArn")) } }
fn convert_custommodeldeploymentstatus_437573746f6d4d6f64656c4465706c6f796d656e74537461747573_27(value: &inventory_core::record::Value) -> Result<aws_sdk_bedrock::types::CustomModelDeploymentStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_bedrock::types::CustomModelDeploymentStatus::from(value.as_str())), _ => Err(input_value_error("CustomModelDeploymentStatus")) } }
fn convert_maxresults_4d6178526573756c7473_10(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("MaxResults")), _ => Err(input_value_error("MaxResults")) } }
fn convert_modeldeploymentname_4d6f64656c4465706c6f796d656e744e616d65_19(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ModelDeploymentName")) } }
fn convert_paginationtoken_506167696e6174696f6e546f6b656e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("PaginationToken")) } }
fn convert_sortmodelsby_536f72744d6f64656c734279_12(value: &inventory_core::record::Value) -> Result<aws_sdk_bedrock::types::SortModelsBy, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_bedrock::types::SortModelsBy::from(value.as_str())), _ => Err(input_value_error("SortModelsBy")) } }
fn convert_sortorder_536f72744f72646572_9(value: &inventory_core::record::Value) -> Result<aws_sdk_bedrock::types::SortOrder, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_bedrock::types::SortOrder::from(value.as_str())), _ => Err(input_value_error("SortOrder")) } }
fn convert_timestamp_54696d657374616d70_9(value: &inventory_core::record::Value) -> Result<aws_sdk_bedrock::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_bedrock::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("Timestamp")) } }
pub(super) fn convert_list_custom_model_deployments(output: &aws_sdk_bedrock::operation::list_custom_model_deployments::ListCustomModelDeploymentsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(41031).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.model_deployment_summaries.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0021(member, 0, exclusions, excluded_fields)?)));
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
    let builder = client.list_custom_model_deployments();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[34551, 34556, 40582, 41022, 41186, 41342, 45883, 45892, 46369];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34551).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_created_after(Some(convert_timestamp_54696d657374616d70_9(field_value)?)), None if false => return Err(input_value_error("missing required field createdAfter")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(34556).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_created_before(Some(convert_timestamp_54696d657374616d70_9(field_value)?)), None if false => return Err(input_value_error("missing required field createdBefore")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(40582).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_maxresults_4d6178526573756c7473_10(field_value)?)), None if false => return Err(input_value_error("missing required field maxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41022).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_model_arn_equals(Some(convert_custommodelarn_437573746f6d4d6f64656c41726e_14(field_value)?)), None if false => return Err(input_value_error("missing required field modelArnEquals")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41186).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_name_contains(Some(convert_modeldeploymentname_4d6f64656c4465706c6f796d656e744e616d65_19(field_value)?)), None if false => return Err(input_value_error("missing required field nameContains")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(41342).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_paginationtoken_506167696e6174696f6e546f6b656e_15(field_value)?)), None if false => return Err(input_value_error("missing required field nextToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(45883).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_by(Some(convert_sortmodelsby_536f72744d6f64656c734279_12(field_value)?)), None if false => return Err(input_value_error("missing required field sortBy")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(45892).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sort_order(Some(convert_sortorder_536f72744f72646572_9(field_value)?)), None if false => return Err(input_value_error("missing required field sortOrder")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(46369).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_status_equals(Some(convert_custommodeldeploymentstatus_437573746f6d4d6f64656c4465706c6f796d656e74537461747573_27(field_value)?)), None if false => return Err(input_value_error("missing required field statusEquals")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_custom_model_deployments(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
