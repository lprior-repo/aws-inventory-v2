use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_accountid_4163636f756e744964_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AccountId")) } }
fn convert_bucketname_4275636b65744e616d65_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("BucketName")) } }
fn convert_checksumalgorithm_436865636b73756d416c676f726974686d_17(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::ChecksumAlgorithm, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::ChecksumAlgorithm::from(value.as_str())), _ => Err(input_value_error("ChecksumAlgorithm")) } }
fn convert_contentmd5_436f6e74656e744d4435_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ContentMD5")) } }
fn convert_publicaccessblockconfiguration_5075626c6963416363657373426c6f636b436f6e66696775726174696f6e_30(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::PublicAccessBlockConfiguration, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[3027, 3028, 12435, 22584]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_s3::types::PublicAccessBlockConfiguration::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3027).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_block_public_acls(Some(convert_setting_53657474696e67_7(field_value)?)), None if false => return Err(input_value_error("missing required field BlockPublicAcls")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3028).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_block_public_policy(Some(convert_setting_53657474696e67_7(field_value)?)), None if false => return Err(input_value_error("missing required field BlockPublicPolicy")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12435).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_ignore_public_acls(Some(convert_setting_53657474696e67_7(field_value)?)), None if false => return Err(input_value_error("missing required field IgnorePublicAcls")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(22584).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_restrict_public_buckets(Some(convert_setting_53657474696e67_7(field_value)?)), None if false => return Err(input_value_error("missing required field RestrictPublicBuckets")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("PublicAccessBlockConfiguration")) } }
fn convert_setting_53657474696e67_7(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("Setting")) } }
pub(super) fn convert_put_public_access_block(output: &aws_sdk_s3::operation::put_public_access_block::PutPublicAccessBlockOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.put_public_access_block();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[3198, 4109, 5436, 9896, 20533];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3198).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_bucket(Some(convert_bucketname_4275636b65744e616d65_10(field_value)?)), None if true => return Err(input_value_error("missing required field Bucket")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4109).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_algorithm(Some(convert_checksumalgorithm_436865636b73756d416c676f726974686d_17(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumAlgorithm")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5436).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_content_md5(Some(convert_contentmd5_436f6e74656e744d4435_10(field_value)?)), None if false => return Err(input_value_error("missing required field ContentMD5")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9896).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_expected_bucket_owner(Some(convert_accountid_4163636f756e744964_9(field_value)?)), None if false => return Err(input_value_error("missing required field ExpectedBucketOwner")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20533).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_public_access_block_configuration(Some(convert_publicaccessblockconfiguration_5075626c6963416363657373426c6f636b436f6e66696775726174696f6e_30(field_value)?)), None if true => return Err(input_value_error("missing required field PublicAccessBlockConfiguration")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_put_public_access_block(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
