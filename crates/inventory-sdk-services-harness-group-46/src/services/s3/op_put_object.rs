use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_accountid_4163636f756e744964_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("AccountId")) } }
fn convert_bucketkeyenabled_4275636b65744b6579456e61626c6564_16(value: &inventory_core::record::Value) -> Result<bool, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bool(value) => Ok(*value), _ => Err(input_value_error("BucketKeyEnabled")) } }
fn convert_bucketname_4275636b65744e616d65_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("BucketName")) } }
fn convert_cachecontrol_4361636865436f6e74726f6c_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("CacheControl")) } }
fn convert_checksumalgorithm_436865636b73756d416c676f726974686d_17(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::ChecksumAlgorithm, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::ChecksumAlgorithm::from(value.as_str())), _ => Err(input_value_error("ChecksumAlgorithm")) } }
fn convert_checksumcrc32_436865636b73756d4352433332_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumCRC32")) } }
fn convert_checksumcrc32c_436865636b73756d435243333243_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumCRC32C")) } }
fn convert_checksumcrc64nvme_436865636b73756d43524336344e564d45_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumCRC64NVME")) } }
fn convert_checksummd5_436865636b73756d4d4435_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumMD5")) } }
fn convert_checksumsha1_436865636b73756d53484131_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumSHA1")) } }
fn convert_checksumsha256_436865636b73756d534841323536_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumSHA256")) } }
fn convert_checksumsha512_436865636b73756d534841353132_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumSHA512")) } }
fn convert_checksumxxhash128_436865636b73756d585848415348313238_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumXXHASH128")) } }
fn convert_checksumxxhash3_436865636b73756d58584841534833_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumXXHASH3")) } }
fn convert_checksumxxhash64_436865636b73756d5858484153483634_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ChecksumXXHASH64")) } }
fn convert_contentdisposition_436f6e74656e74446973706f736974696f6e_18(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ContentDisposition")) } }
fn convert_contentencoding_436f6e74656e74456e636f64696e67_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ContentEncoding")) } }
fn convert_contentlanguage_436f6e74656e744c616e6775616765_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ContentLanguage")) } }
fn convert_contentlength_436f6e74656e744c656e677468_13(value: &inventory_core::record::Value) -> Result<i64, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i64>::try_from(*value).map_err(|_| input_value_error("ContentLength")), _ => Err(input_value_error("ContentLength")) } }
fn convert_contentmd5_436f6e74656e744d4435_10(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ContentMD5")) } }
fn convert_contenttype_436f6e74656e7454797065_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ContentType")) } }
fn convert_expires_45787069726573_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Expires")) } }
fn convert_grantfullcontrol_4772616e7446756c6c436f6e74726f6c_16(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("GrantFullControl")) } }
fn convert_grantread_4772616e7452656164_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("GrantRead")) } }
fn convert_grantreadacp_4772616e7452656164414350_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("GrantReadACP")) } }
fn convert_grantwriteacp_4772616e745772697465414350_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("GrantWriteACP")) } }
fn convert_ifmatch_49664d61746368_7(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IfMatch")) } }
fn convert_ifnonematch_49664e6f6e654d61746368_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("IfNoneMatch")) } }
fn convert_metadata_4d65746164617461_8(value: &inventory_core::record::Value) -> Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(values) => values.iter().map(|(key, value)| { let key_value = match key { inventory_core::record::Key::Name(name) => inventory_core::record::Value::Text(name.clone()), inventory_core::record::Key::Field(_) => return Err(input_value_error("Metadata")), }; Ok((convert_metadatakey_4d657461646174614b6579_11(&key_value)?, convert_metadatavalue_4d6574616461746156616c7565_13(value)?)) }).collect::<Result<std::collections::HashMap<String, String>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("Metadata")) } }
fn convert_metadatakey_4d657461646174614b6579_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("MetadataKey")) } }
fn convert_metadatavalue_4d6574616461746156616c7565_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("MetadataValue")) } }
fn convert_objectcannedacl_4f626a65637443616e6e656441434c_15(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::ObjectCannedAcl, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::ObjectCannedAcl::from(value.as_str())), _ => Err(input_value_error("ObjectCannedACL")) } }
fn convert_objectkey_4f626a6563744b6579_9(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("ObjectKey")) } }
fn convert_objectlockeventhold_4f626a6563744c6f636b4576656e74486f6c64_19(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::ObjectLockEventHold, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::ObjectLockEventHold::from(value.as_str())), _ => Err(input_value_error("ObjectLockEventHold")) } }
fn convert_objectlockeventholddurationdays_4f626a6563744c6f636b4576656e74486f6c644475726174696f6e44617973_31(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("ObjectLockEventHoldDurationDays")), _ => Err(input_value_error("ObjectLockEventHoldDurationDays")) } }
fn convert_objectlockeventholddurationyears_4f626a6563744c6f636b4576656e74486f6c644475726174696f6e5965617273_32(value: &inventory_core::record::Value) -> Result<i32, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i32>::try_from(*value).map_err(|_| input_value_error("ObjectLockEventHoldDurationYears")), _ => Err(input_value_error("ObjectLockEventHoldDurationYears")) } }
fn convert_objectlocklegalholdstatus_4f626a6563744c6f636b4c6567616c486f6c64537461747573_25(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::ObjectLockLegalHoldStatus, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::ObjectLockLegalHoldStatus::from(value.as_str())), _ => Err(input_value_error("ObjectLockLegalHoldStatus")) } }
fn convert_objectlockmode_4f626a6563744c6f636b4d6f6465_14(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::ObjectLockMode, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::ObjectLockMode::from(value.as_str())), _ => Err(input_value_error("ObjectLockMode")) } }
fn convert_objectlockretainuntildate_4f626a6563744c6f636b52657461696e556e74696c44617465_25(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::primitives::DateTime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Time(value) => Ok(aws_sdk_s3::primitives::DateTime::from_secs_and_nanos(value.seconds(), value.nanoseconds())), _ => Err(input_value_error("ObjectLockRetainUntilDate")) } }
fn convert_requestpayer_526571756573745061796572_12(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::RequestPayer, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::RequestPayer::from(value.as_str())), _ => Err(input_value_error("RequestPayer")) } }
fn convert_ssecustomeralgorithm_535345437573746f6d6572416c676f726974686d_20(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SSECustomerAlgorithm")) } }
fn convert_ssecustomerkey_535345437573746f6d65724b6579_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SSECustomerKey")) } }
fn convert_ssecustomerkeymd5_535345437573746f6d65724b65794d4435_17(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SSECustomerKeyMD5")) } }
fn convert_ssekmsencryptioncontext_5353454b4d53456e6372797074696f6e436f6e74657874_23(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SSEKMSEncryptionContext")) } }
fn convert_ssekmskeyid_5353454b4d534b65794964_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("SSEKMSKeyId")) } }
fn convert_serversideencryption_53657276657253696465456e6372797074696f6e_20(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::ServerSideEncryption, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::ServerSideEncryption::from(value.as_str())), _ => Err(input_value_error("ServerSideEncryption")) } }
fn convert_storageclass_53746f72616765436c617373_12(value: &inventory_core::record::Value) -> Result<aws_sdk_s3::types::StorageClass, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_s3::types::StorageClass::from(value.as_str())), _ => Err(input_value_error("StorageClass")) } }
fn convert_streamingblob_53747265616d696e67426c6f62_13(value: &inventory_core::record::Value) -> Result<aws_smithy_types::byte_stream::ByteStream, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bytes(value) => Ok(aws_smithy_types::byte_stream::ByteStream::from(value.clone())), _ => Err(input_value_error("StreamingBlob")) } }
fn convert_taggingheader_54616767696e67486561646572_13(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("TaggingHeader")) } }
fn convert_websiteredirectlocation_5765627369746552656469726563744c6f636174696f6e_23(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("WebsiteRedirectLocation")) } }
fn convert_writeoffsetbytes_57726974654f66667365744279746573_16(value: &inventory_core::record::Value) -> Result<i64, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Int(value) => <i64>::try_from(*value).map_err(|_| input_value_error("WriteOffsetBytes")), _ => Err(input_value_error("WriteOffsetBytes")) } }
pub(super) fn convert_put_object(output: &aws_sdk_s3::operation::put_object::PutObjectOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(3207).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.bucket_key_enabled.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0000(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4110).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_crc32.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4111).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_crc32_c.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4112).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_crc64_nvme.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4113).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_md5.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4115).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_sha1.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4116).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_sha256.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4117).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_sha512.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4118).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0008(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4119).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_xxhash128.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_xxhash3.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4121).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.checksum_xxhash64.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8548).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.e_tag.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9937).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.expiration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(21957).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.request_charged.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0016(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23519).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.sse_customer_algorithm.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23521).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.sse_customer_key_md5.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23524).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.ssekms_encryption_context.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23525).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.ssekms_key_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(24414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.server_side_encryption.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0022(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25098).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.size.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0023(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29792).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.version_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.put_object();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[1, 3065, 3198, 3207, 3425, 4109, 4110, 4111, 4112, 4113, 4115, 4116, 4117, 4119, 4120, 4121, 5424, 5425, 5432, 5433, 5436, 5459, 9896, 9954, 11532, 11538, 11539, 11547, 12419, 12424, 14138, 16423, 17929, 17931, 17932, 17933, 17934, 17935, 21982, 23519, 23520, 23521, 23524, 23525, 24414, 26338, 27118, 30313, 30560];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(1).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_acl(Some(convert_objectcannedacl_4f626a65637443616e6e656441434c_15(field_value)?)), None if false => return Err(input_value_error("missing required field ACL")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3065).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_body(Some(convert_streamingblob_53747265616d696e67426c6f62_13(field_value)?)), None if false => return Err(input_value_error("missing required field Body")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3198).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_bucket(Some(convert_bucketname_4275636b65744e616d65_10(field_value)?)), None if true => return Err(input_value_error("missing required field Bucket")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3207).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_bucket_key_enabled(Some(convert_bucketkeyenabled_4275636b65744b6579456e61626c6564_16(field_value)?)), None if false => return Err(input_value_error("missing required field BucketKeyEnabled")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(3425).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_cache_control(Some(convert_cachecontrol_4361636865436f6e74726f6c_12(field_value)?)), None if false => return Err(input_value_error("missing required field CacheControl")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4109).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_algorithm(Some(convert_checksumalgorithm_436865636b73756d416c676f726974686d_17(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumAlgorithm")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4110).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_crc32(Some(convert_checksumcrc32_436865636b73756d4352433332_13(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumCRC32")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4111).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_crc32_c(Some(convert_checksumcrc32c_436865636b73756d435243333243_14(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumCRC32C")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4112).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_crc64_nvme(Some(convert_checksumcrc64nvme_436865636b73756d43524336344e564d45_17(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumCRC64NVME")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4113).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_md5(Some(convert_checksummd5_436865636b73756d4d4435_11(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumMD5")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4115).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_sha1(Some(convert_checksumsha1_436865636b73756d53484131_12(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumSHA1")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4116).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_sha256(Some(convert_checksumsha256_436865636b73756d534841323536_14(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumSHA256")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4117).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_sha512(Some(convert_checksumsha512_436865636b73756d534841353132_14(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumSHA512")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4119).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_xxhash128(Some(convert_checksumxxhash128_436865636b73756d585848415348313238_17(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumXXHASH128")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_xxhash3(Some(convert_checksumxxhash3_436865636b73756d58584841534833_15(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumXXHASH3")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4121).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_checksum_xxhash64(Some(convert_checksumxxhash64_436865636b73756d5858484153483634_16(field_value)?)), None if false => return Err(input_value_error("missing required field ChecksumXXHASH64")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5424).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_content_disposition(Some(convert_contentdisposition_436f6e74656e74446973706f736974696f6e_18(field_value)?)), None if false => return Err(input_value_error("missing required field ContentDisposition")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5425).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_content_encoding(Some(convert_contentencoding_436f6e74656e74456e636f64696e67_15(field_value)?)), None if false => return Err(input_value_error("missing required field ContentEncoding")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5432).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_content_language(Some(convert_contentlanguage_436f6e74656e744c616e6775616765_15(field_value)?)), None if false => return Err(input_value_error("missing required field ContentLanguage")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5433).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_content_length(Some(convert_contentlength_436f6e74656e744c656e677468_13(field_value)?)), None if false => return Err(input_value_error("missing required field ContentLength")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5436).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_content_md5(Some(convert_contentmd5_436f6e74656e744d4435_10(field_value)?)), None if false => return Err(input_value_error("missing required field ContentMD5")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5459).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_content_type(Some(convert_contenttype_436f6e74656e7454797065_11(field_value)?)), None if false => return Err(input_value_error("missing required field ContentType")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9896).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_expected_bucket_owner(Some(convert_accountid_4163636f756e744964_9(field_value)?)), None if false => return Err(input_value_error("missing required field ExpectedBucketOwner")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(9954).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_expires(Some(match field_value { inventory_core::record::Value::Text(value) => aws_smithy_types::DateTime::from_str(value.as_str(), aws_smithy_types::date_time::Format::HttpDate).map_err(|error| input_value_error(error.to_string()))?, _ => return Err(input_value_error("Expires")), })), None if false => return Err(input_value_error("missing required field Expires")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11532).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_grant_full_control(Some(convert_grantfullcontrol_4772616e7446756c6c436f6e74726f6c_16(field_value)?)), None if false => return Err(input_value_error("missing required field GrantFullControl")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11538).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_grant_read(Some(convert_grantread_4772616e7452656164_9(field_value)?)), None if false => return Err(input_value_error("missing required field GrantRead")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11539).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_grant_read_acp(Some(convert_grantreadacp_4772616e7452656164414350_12(field_value)?)), None if false => return Err(input_value_error("missing required field GrantReadACP")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11547).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_grant_write_acp(Some(convert_grantwriteacp_4772616e745772697465414350_13(field_value)?)), None if false => return Err(input_value_error("missing required field GrantWriteACP")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12419).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_if_match(Some(convert_ifmatch_49664d61746368_7(field_value)?)), None if false => return Err(input_value_error("missing required field IfMatch")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(12424).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_if_none_match(Some(convert_ifnonematch_49664e6f6e654d61746368_11(field_value)?)), None if false => return Err(input_value_error("missing required field IfNoneMatch")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14138).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_key(Some(convert_objectkey_4f626a6563744b6579_9(field_value)?)), None if true => return Err(input_value_error("missing required field Key")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(16423).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_metadata(Some(convert_metadata_4d65746164617461_8(field_value)?)), None if false => return Err(input_value_error("missing required field Metadata")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17929).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_object_lock_event_hold(Some(convert_objectlockeventhold_4f626a6563744c6f636b4576656e74486f6c64_19(field_value)?)), None if false => return Err(input_value_error("missing required field ObjectLockEventHold")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17931).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_object_lock_event_hold_duration_days(Some(convert_objectlockeventholddurationdays_4f626a6563744c6f636b4576656e74486f6c644475726174696f6e44617973_31(field_value)?)), None if false => return Err(input_value_error("missing required field ObjectLockEventHoldDurationDays")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17932).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_object_lock_event_hold_duration_years(Some(convert_objectlockeventholddurationyears_4f626a6563744c6f636b4576656e74486f6c644475726174696f6e5965617273_32(field_value)?)), None if false => return Err(input_value_error("missing required field ObjectLockEventHoldDurationYears")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17933).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_object_lock_legal_hold_status(Some(convert_objectlocklegalholdstatus_4f626a6563744c6f636b4c6567616c486f6c64537461747573_25(field_value)?)), None if false => return Err(input_value_error("missing required field ObjectLockLegalHoldStatus")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17934).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_object_lock_mode(Some(convert_objectlockmode_4f626a6563744c6f636b4d6f6465_14(field_value)?)), None if false => return Err(input_value_error("missing required field ObjectLockMode")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(17935).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_object_lock_retain_until_date(Some(convert_objectlockretainuntildate_4f626a6563744c6f636b52657461696e556e74696c44617465_25(field_value)?)), None if false => return Err(input_value_error("missing required field ObjectLockRetainUntilDate")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(21982).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_request_payer(Some(convert_requestpayer_526571756573745061796572_12(field_value)?)), None if false => return Err(input_value_error("missing required field RequestPayer")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23519).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sse_customer_algorithm(Some(convert_ssecustomeralgorithm_535345437573746f6d6572416c676f726974686d_20(field_value)?)), None if false => return Err(input_value_error("missing required field SSECustomerAlgorithm")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23520).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sse_customer_key(Some(convert_ssecustomerkey_535345437573746f6d65724b6579_14(field_value)?)), None if false => return Err(input_value_error("missing required field SSECustomerKey")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23521).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_sse_customer_key_md5(Some(convert_ssecustomerkeymd5_535345437573746f6d65724b65794d4435_17(field_value)?)), None if false => return Err(input_value_error("missing required field SSECustomerKeyMD5")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23524).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_ssekms_encryption_context(Some(convert_ssekmsencryptioncontext_5353454b4d53456e6372797074696f6e436f6e74657874_23(field_value)?)), None if false => return Err(input_value_error("missing required field SSEKMSEncryptionContext")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23525).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_ssekms_key_id(Some(convert_ssekmskeyid_5353454b4d534b65794964_11(field_value)?)), None if false => return Err(input_value_error("missing required field SSEKMSKeyId")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(24414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_server_side_encryption(Some(convert_serversideencryption_53657276657253696465456e6372797074696f6e_20(field_value)?)), None if false => return Err(input_value_error("missing required field ServerSideEncryption")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(26338).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_storage_class(Some(convert_storageclass_53746f72616765436c617373_12(field_value)?)), None if false => return Err(input_value_error("missing required field StorageClass")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(27118).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_tagging(Some(convert_taggingheader_54616767696e67486561646572_13(field_value)?)), None if false => return Err(input_value_error("missing required field Tagging")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30313).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_website_redirect_location(Some(convert_websiteredirectlocation_5765627369746552656469726563744c6f636174696f6e_23(field_value)?)), None if false => return Err(input_value_error("missing required field WebsiteRedirectLocation")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30560).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_write_offset_bytes(Some(convert_writeoffsetbytes_57726974654f66667365744279746573_16(field_value)?)), None if false => return Err(input_value_error("missing required field WriteOffsetBytes")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_put_object(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
