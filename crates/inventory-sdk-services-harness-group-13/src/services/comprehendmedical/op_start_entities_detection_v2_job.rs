use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use std::time::Instant;

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_clientrequesttokenstring_436c69656e7452657175657374546f6b656e537472696e67_24(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ClientRequestTokenString")) } }
fn convert_iamrolearn_49616d526f6c6541726e_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IamRoleArn")) } }
fn convert_inputdataconfig_496e70757444617461436f6e666967_15(value: &inventory_core::record::Value) -> Result<aws_sdk_comprehendmedical::types::InputDataConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[23293, 23373]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_comprehendmedical::types::InputDataConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23293).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_s3_bucket(Some(convert_s3bucket_53334275636b6574_8(field_value)?)), None => return Err(input_value_error("missing required field S3Bucket")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23373).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_s3_key(Some(convert_s3key_53334b6579_5(field_value)?)), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("InputDataConfig")) } }
fn convert_jobname_4a6f624e616d65_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("JobName")) } }
fn convert_kmskey_4b4d534b6579_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("KMSKey")) } }
fn convert_languagecode_4c616e6775616765436f6465_12(value: &inventory_core::record::Value) -> Result<aws_sdk_comprehendmedical::types::LanguageCode, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_comprehendmedical::types::LanguageCode::from(value.as_str())), _ => Err(input_value_error("LanguageCode")) } }
fn convert_outputdataconfig_4f757470757444617461436f6e666967_16(value: &inventory_core::record::Value) -> Result<aws_sdk_comprehendmedical::types::OutputDataConfig, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[23293, 23373]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_comprehendmedical::types::OutputDataConfig::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23293).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_s3_bucket(Some(convert_s3bucket_53334275636b6574_8(field_value)?)), None => return Err(input_value_error("missing required field S3Bucket")), };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23373).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_s3_key(Some(convert_s3key_53334b6579_5(field_value)?)), None => builder, }; builder.build().map_err(|error| input_value_error(error.to_string())) }, _ => Err(input_value_error("OutputDataConfig")) } }
fn convert_s3bucket_53334275636b6574_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("S3Bucket")) } }
fn convert_s3key_53334b6579_5(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("S3Key")) } }
pub(super) fn convert_start_entities_detection_v2_job(output: &aws_sdk_comprehendmedical::operation::start_entities_detection_v2_job::StartEntitiesDetectionV2JobOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(13986).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = output.job_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.start_entities_detection_v2_job();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4283, 6572, 13040, 13993, 14090, 14461, 18552];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4283).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_client_request_token(Some(convert_clientrequesttokenstring_436c69656e7452657175657374546f6b656e537472696e67_24(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(6572).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_data_access_role_arn(Some(convert_iamrolearn_49616d526f6c6541726e_10(field_value)?)), None => return Err(input_value_error("missing required field DataAccessRoleArn")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13040).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_input_data_config(Some(convert_inputdataconfig_496e70757444617461436f6e666967_15(field_value)?)), None => return Err(input_value_error("missing required field InputDataConfig")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(13993).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_job_name(Some(convert_jobname_4a6f624e616d65_7(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14090).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_kms_key(Some(convert_kmskey_4b4d534b6579_6(field_value)?)), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14461).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_language_code(Some(convert_languagecode_4c616e6775616765436f6465_12(field_value)?)), None => return Err(input_value_error("missing required field LanguageCode")), };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(18552).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_output_data_config(Some(convert_outputdataconfig_4f757470757444617461436f6e666967_16(field_value)?)), None => return Err(input_value_error("missing required field OutputDataConfig")), };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await.map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let response = capture.take().map_err(|error| error.with_decode_ns(capture.decode_ns()))?;
    let conversion_started = Instant::now();
    let record_result = convert_start_entities_detection_v2_job(&output, &context.exclusions());
    let conversion_ns = u64::try_from(conversion_started.elapsed().as_nanos()).map_or(u64::MAX, |value| value);
    let decode_ns = capture.decode_ns().map(|sdk_ns| sdk_ns.saturating_add(conversion_ns));
    let record = record_result.map_err(|error| error.with_decode_ns(decode_ns))?;
    Ok(Page::new(record, response.headers, response.http_version).with_decode_ns(decode_ns))
}
