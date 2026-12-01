use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_compatiblearchitectures_436f6d70617469626c6541726368697465637475726573_23(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_lambda::types::Architecture>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_architecture_417263686974656374757265_12(value)).collect::<Result<Vec<aws_sdk_lambda::types::Architecture>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("CompatibleArchitectures")) } }
fn convert_architecture_417263686974656374757265_12(value: &inventory_core::record::Value) -> Result<aws_sdk_lambda::types::Architecture, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambda::types::Architecture::from(value.as_str())), _ => Err(input_value_error("Architecture")) } }
fn convert_compatibleruntimes_436f6d70617469626c6552756e74696d6573_18(value: &inventory_core::record::Value) -> Result<Vec<aws_sdk_lambda::types::Runtime>, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::List(values) => values.iter().map(|value| convert_runtime_52756e74696d65_7(value)).collect::<Result<Vec<aws_sdk_lambda::types::Runtime>, inventory_sdk_runtime::SdkServiceError>>(), _ => Err(input_value_error("CompatibleRuntimes")) } }
fn convert_description_4465736372697074696f6e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Description")) } }
fn convert_layernameorarn_4c617965724e616d654f7241726e_14(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LayerNameOrArn")) } }
fn convert_layerversioncontentinput_4c6179657256657273696f6e436f6e74656e74496e707574_24(value: &inventory_core::record::Value) -> Result<aws_sdk_lambda::types::LayerVersionContentInput, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Map(members) => { let allowed_ids: &[u32] = &[23293, 23373, 23393, 23397, 30650]; if members.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("structure contains an unknown member")); } let builder = aws_sdk_lambda::types::LayerVersionContentInput::builder(); let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23293).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_s3_bucket(Some(convert_s3bucket_53334275636b6574_8(field_value)?)), None if false => return Err(input_value_error("missing required field S3Bucket")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23373).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_s3_key(Some(convert_s3key_53334b6579_5(field_value)?)), None if false => return Err(input_value_error("missing required field S3Key")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23393).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_s3_object_storage_mode(Some(convert_s3objectstoragemode_53334f626a65637453746f726167654d6f6465_19(field_value)?)), None if false => return Err(input_value_error("missing required field S3ObjectStorageMode")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(23397).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_s3_object_version(Some(convert_s3objectversion_53334f626a65637456657273696f6e_15(field_value)?)), None if false => return Err(input_value_error("missing required field S3ObjectVersion")), None => builder, };
let builder = match members.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(30650).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_zip_file(Some(convert_blob_426c6f62_4(field_value)?)), None if false => return Err(input_value_error("missing required field ZipFile")), None => builder, }; Ok(builder.build()) }, _ => Err(input_value_error("LayerVersionContentInput")) } }
fn convert_blob_426c6f62_4(value: &inventory_core::record::Value) -> Result<aws_sdk_lambda::primitives::Blob, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Bytes(value) => Ok(aws_sdk_lambda::primitives::Blob::new(value.clone())), _ => Err(input_value_error("Blob")) } }
fn convert_licenseinfo_4c6963656e7365496e666f_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("LicenseInfo")) } }
fn convert_runtime_52756e74696d65_7(value: &inventory_core::record::Value) -> Result<aws_sdk_lambda::types::Runtime, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambda::types::Runtime::from(value.as_str())), _ => Err(input_value_error("Runtime")) } }
fn convert_s3bucket_53334275636b6574_8(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("S3Bucket")) } }
fn convert_s3key_53334b6579_5(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("S3Key")) } }
fn convert_s3objectstoragemode_53334f626a65637453746f726167654d6f6465_19(value: &inventory_core::record::Value) -> Result<aws_sdk_lambda::types::S3ObjectStorageMode, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambda::types::S3ObjectStorageMode::from(value.as_str())), _ => Err(input_value_error("S3ObjectStorageMode")) } }
fn convert_s3objectversion_53334f626a65637456657273696f6e_15(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("S3ObjectVersion")) } }
pub(super) fn convert_publish_layer_version(output: &aws_sdk_lambda::operation::publish_layer_version::PublishLayerVersionOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(4740).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.compatible_architectures.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0035(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4748).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.compatible_runtimes.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0036(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5416).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.content.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0105(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5977).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.created_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.description.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14855).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.layer_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14861).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.layer_version_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14981).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.license_info.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29780).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.version;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0106(member, 0, exclusions, excluded_fields)?)));
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.publish_layer_version();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4740, 4748, 5416, 7534, 14859, 14981];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4740).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_compatible_architectures(Some(convert_compatiblearchitectures_436f6d70617469626c6541726368697465637475726573_23(field_value)?)), None if false => return Err(input_value_error("missing required field CompatibleArchitectures")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4748).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_compatible_runtimes(Some(convert_compatibleruntimes_436f6d70617469626c6552756e74696d6573_18(field_value)?)), None if false => return Err(input_value_error("missing required field CompatibleRuntimes")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(5416).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_content(Some(convert_layerversioncontentinput_4c6179657256657273696f6e436f6e74656e74496e707574_24(field_value)?)), None if true => return Err(input_value_error("missing required field Content")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field Description")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14859).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_layer_name(Some(convert_layernameorarn_4c617965724e616d654f7241726e_14(field_value)?)), None if true => return Err(input_value_error("missing required field LayerName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(14981).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_license_info(Some(convert_licenseinfo_4c6963656e7365496e666f_11(field_value)?)), None if false => return Err(input_value_error("missing required field LicenseInfo")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_publish_layer_version(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
