use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clienttoken_436c69656e74546f6b656e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientToken")) } }
fn convert_horovod_486f726f766f64_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("Horovod")) } }
fn convert_imagebaseimage_496d61676542617365496d616765_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ImageBaseImage")) } }
fn convert_imagename_496d6167654e616d65_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ImageName")) } }
fn convert_jobtype_4a6f6254797065_7(value: &inventory_core::record::Value) -> Result<aws_sdk_sagemaker::types::JobType, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_sagemaker::types::JobType::from(value.as_str())), _ => Err(input_value_error("JobType")) } }
fn convert_mlframework_4d4c4672616d65776f726b_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("MLFramework")) } }
fn convert_processor_50726f636573736f72_9(value: &inventory_core::record::Value) -> Result<aws_sdk_sagemaker::types::Processor, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_sagemaker::types::Processor::from(value.as_str())), _ => Err(input_value_error("Processor")) } }
fn convert_programminglang_50726f6772616d6d696e674c616e67_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ProgrammingLang")) } }
fn convert_releasenotes_52656c656173654e6f746573_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ReleaseNotes")) } }
fn convert_sagemakerimageversionaliases_536167654d616b6572496d61676556657273696f6e416c6961736573_28(value: &inventory_core::record::Value) -> Result<Vec<String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_sagemakerimageversionalias_536167654d616b6572496d61676556657273696f6e416c696173_26(value)).collect::<Result<Vec<String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("SageMakerImageVersionAliases")) } }
fn convert_sagemakerimageversionalias_536167654d616b6572496d61676556657273696f6e416c696173_26(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SageMakerImageVersionAlias")) } }
fn convert_vendorguidance_56656e646f7247756964616e6365_14(value: &inventory_core::record::Value) -> Result<aws_sdk_sagemaker::types::VendorGuidance, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_sagemaker::types::VendorGuidance::from(value.as_str())), _ => Err(input_value_error("VendorGuidance")) } }
pub(super) fn convert_create_image_version(output: &aws_sdk_sagemaker::operation::create_image_version::CreateImageVersionOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(12516).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.image_version_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.create_image_version();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[948, 2784, 4299, 11992, 12482, 14028, 15505, 20141, 20265, 21564, 29716];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(948).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_aliases(Some(convert_sagemakerimageversionaliases_536167654d616b6572496d61676556657273696f6e416c6961736573_28(field_value)?)), None if false => return Err(input_value_error("missing required field Aliases")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(2784).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_base_image(Some(convert_imagebaseimage_496d61676542617365496d616765_14(field_value)?)), None if true => return Err(input_value_error("missing required field BaseImage")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_token(Some(convert_clienttoken_436c69656e74546f6b656e_11(field_value)?)), None if true => return Err(input_value_error("missing required field ClientToken")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11992).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_horovod(Some(convert_horovod_486f726f766f64_7(field_value)?)), None if false => return Err(input_value_error("missing required field Horovod")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12482).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_image_name(Some(convert_imagename_496d6167654e616d65_9(field_value)?)), None if true => return Err(input_value_error("missing required field ImageName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14028).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_job_type(Some(convert_jobtype_4a6f6254797065_7(field_value)?)), None if false => return Err(input_value_error("missing required field JobType")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(15505).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_ml_framework(Some(convert_mlframework_4d4c4672616d65776f726b_11(field_value)?)), None if false => return Err(input_value_error("missing required field MLFramework")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20141).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_processor(Some(convert_processor_50726f636573736f72_9(field_value)?)), None if false => return Err(input_value_error("missing required field Processor")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20265).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_programming_lang(Some(convert_programminglang_50726f6772616d6d696e674c616e67_15(field_value)?)), None if false => return Err(input_value_error("missing required field ProgrammingLang")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21564).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_release_notes(Some(convert_releasenotes_52656c656173654e6f746573_12(field_value)?)), None if false => return Err(input_value_error("missing required field ReleaseNotes")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(29716).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_vendor_guidance(Some(convert_vendorguidance_56656e646f7247756964616e6365_14(field_value)?)), None if false => return Err(input_value_error("missing required field VendorGuidance")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_create_image_version(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
