use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

fn input_value_error(message: impl Into<String>) -> inventory_sdk_runtime::SdkServiceError { inventory_sdk_runtime::SdkServiceError::invalid_input(message) }

fn convert_description_4465736372697074696f6e_11(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("Description")) } }
fn convert_functionname_46756e6374696f6e4e616d65_12(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("FunctionName")) } }
fn convert_functionversionlatestpublished_46756e6374696f6e56657273696f6e4c61746573745075626c6973686564_30(value: &inventory_core::record::Value) -> Result<aws_sdk_lambda::types::FunctionVersionLatestPublished, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(aws_sdk_lambda::types::FunctionVersionLatestPublished::from(value.as_str())), _ => Err(input_value_error("FunctionVersionLatestPublished")) } }
fn convert_string_537472696e67_6(value: &inventory_core::record::Value) -> Result<String, inventory_sdk_runtime::SdkServiceError> { match value { inventory_core::record::Value::Text(value) => Ok(String::from(value.as_str())), _ => Err(input_value_error("String")) } }
pub(super) fn convert_publish_version(output: &aws_sdk_lambda::operation::publish_version::PublishVersionOutput, exclusions: &inventory_core::record::MemberExclusions) -> Result<inventory_core::record::Record, inventory_sdk_runtime::SdkServiceError> {
    let excluded_fields: &[u32] = &[];
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(1618).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.architectures.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0010(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3644).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.capacity_provider_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0016(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4535).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.code_sha256.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4541).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &output.code_size;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0113(member, 0, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(4953).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.config_sha256.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7033).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.dead_letter_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0039(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.description.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8423).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.durable_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0045(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9332).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.environment.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0051(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.ephemeral_storage.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0055(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10550).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.file_system_configs.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0068(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11174).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.function_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11194).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.function_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11731).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.handler.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12458).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.image_config_response.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0085(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14091).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.kms_key_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14591).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.last_modified.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14703).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.last_update_status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0099(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14704).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.last_update_status_reason.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14705).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.last_update_status_reason_code.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0101(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14863).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.layers.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0107(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15384).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.logging_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0112(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15791).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.master_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16355).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.memory_size.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0119(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18723).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.package_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0127(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22785).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.revision_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22842).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.role.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23245).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.runtime.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0141(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23248).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.runtime_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0081(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23264).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.runtime_version_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0143(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25019).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.signing_job_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25025).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.signing_profile_version_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25230).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.snap_start.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0161(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0165(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26146).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.state_reason.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26147).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.state_reason_code.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0167(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27563).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.tenancy_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0177(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27907).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.timeout.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0179(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28274).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.tracing_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0183(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29780).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.version.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30062).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.vpc_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0189(member, 0, exclusions, excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(49072).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        if let Some(member) = output.accelerator_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::convert_shape_0000(member, 0, exclusions, excluded_fields)?)));
        }
    }
    inventory_core::record::Record::encode(&inventory_core::record::Value::Map(fields)).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)
}


pub(super) async fn invoke(context: &Context, input: Value) -> Result<Page, SdkServiceError> {
    let client = super::client(context)?;
    let builder = client.publish_version();
let fields = match &input { inventory_core::record::Value::Map(fields) => fields, _ => return Err(input_value_error("operation input must be a record map")), };
let allowed_field_ids: &[u32] = &[4535, 7534, 11194, 20599, 22785];
if fields.keys().any(|key| match key { inventory_core::record::Key::Field(id) => !allowed_field_ids.contains(&id.value()), inventory_core::record::Key::Name(_) => true, }) { return Err(input_value_error("operation input contains an unknown field")); }
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(4535).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_code_sha256(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field CodeSha256")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_description(Some(convert_description_4465736372697074696f6e_11(field_value)?)), None if false => return Err(input_value_error("missing required field Description")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(11194).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_function_name(Some(convert_functionname_46756e6374696f6e4e616d65_12(field_value)?)), None if true => return Err(input_value_error("missing required field FunctionName")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(20599).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_publish_to(Some(convert_functionversionlatestpublished_46756e6374696f6e56657273696f6e4c61746573745075626c6973686564_30(field_value)?)), None if false => return Err(input_value_error("missing required field PublishTo")), None => builder, };
let builder = match fields.get(&inventory_core::record::Key::Field(inventory_core::record::FieldId::new(22785).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?)) { Some(field_value) => builder.set_revision_id(Some(convert_string_537472696e67_6(field_value)?)), None if false => return Err(input_value_error("missing required field RevisionId")), None => builder, };
    let (capture, interceptor) = inventory_sdk_runtime::response_capture();
    let output = context.await_sdk(async {
        builder.customize().interceptor(interceptor).send().await
            .map_err(|error| inventory_sdk_runtime::map_sdk_error(&error))
    }).await?;
    let response = capture.take()?;
    let record = convert_publish_version(&output, &context.exclusions())?;
    Ok(Page::new(record, response.headers, response.http_version))
}
