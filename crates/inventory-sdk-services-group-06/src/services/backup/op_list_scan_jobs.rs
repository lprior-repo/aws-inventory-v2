use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_listscanjobsinputmaxresultsinteger_4c6973745363616e4a6f6273496e7075744d6178526573756c7473496e7465676572_34(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("ListScanJobsInputMaxResultsInteger")), _ => Err(input_value_error("ListScanJobsInputMaxResultsInteger")) } }
fn convert_malwarescanner_4d616c776172655363616e6e6572_14(value: &inventory_core::record::Value) -> Result<aws_sdk_backup::types::MalwareScanner, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_backup::types::MalwareScanner::from(value.as_str())), _ => Err(input_value_error("MalwareScanner")) } }
fn convert_scanresourcetype_5363616e5265736f7572636554797065_16(value: &inventory_core::record::Value) -> Result<aws_sdk_backup::types::ScanResourceType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_backup::types::ScanResourceType::from(value.as_str())), _ => Err(input_value_error("ScanResourceType")) } }
fn convert_scanresultstatus_5363616e526573756c74537461747573_16(value: &inventory_core::record::Value) -> Result<aws_sdk_backup::types::ScanResultStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_backup::types::ScanResultStatus::from(value.as_str())), _ => Err(input_value_error("ScanResultStatus")) } }
fn convert_scanstate_5363616e5374617465_9(value: &inventory_core::record::Value) -> Result<aws_sdk_backup::types::ScanState, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_backup::types::ScanState::from(value.as_str())), _ => Err(input_value_error("ScanState")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
fn convert_timestamp_54696d657374616d70_9(value: &inventory_core::record::Value) -> Result<aws_sdk_backup::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_backup::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("Timestamp")) } }
pub(super) fn convert_list_scan_jobs(output: &aws_sdk_backup::operation::list_scan_jobs::ListScanJobsOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.next_token.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23727).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.scan_jobs;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0100(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.list_scan_jobs();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[3309, 3311, 3312, 3313, 3319, 3325, 3329, 3330, 3332, 3335, 16053, 17477];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3309).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_account_id(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field ByAccountId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3311).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_backup_vault_name(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field ByBackupVaultName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3312).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_complete_after(Some(convert_timestamp_54696d657374616d70_9(field_value)?)), None if false => return Err(input_value_error("missing required field ByCompleteAfter")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3313).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_complete_before(Some(convert_timestamp_54696d657374616d70_9(field_value)?)), None if false => return Err(input_value_error("missing required field ByCompleteBefore")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3319).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_malware_scanner(Some(convert_malwarescanner_4d616c776172655363616e6e6572_14(field_value)?)), None if false => return Err(input_value_error("missing required field ByMalwareScanner")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3325).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_recovery_point_arn(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field ByRecoveryPointArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3329).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_resource_arn(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field ByResourceArn")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3330).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_resource_type(Some(convert_scanresourcetype_5363616e5265736f7572636554797065_16(field_value)?)), None if false => return Err(input_value_error("missing required field ByResourceType")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3332).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_scan_result_status(Some(convert_scanresultstatus_5363616e526573756c74537461747573_16(field_value)?)), None if false => return Err(input_value_error("missing required field ByScanResultStatus")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3335).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_by_state(Some(convert_scanstate_5363616e5374617465_9(field_value)?)), None if false => return Err(input_value_error("missing required field ByState")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16053).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_max_results(Some(convert_listscanjobsinputmaxresultsinteger_4c6973745363616e4a6f6273496e7075744d6178526573756c7473496e7465676572_34(field_value)?)), None if false => return Err(input_value_error("missing required field MaxResults")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17477).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_next_token(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field NextToken")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_list_scan_jobs(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
