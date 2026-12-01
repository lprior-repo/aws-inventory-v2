pub(crate) fn convert_shape_0529(value: &aws_sdk_sagemaker::types::TrialSummary, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(6002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creation_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0481(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8069).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.display_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14601).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.last_modified_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0481(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28634).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.trial_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28641).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.trial_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28642).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.trial_source.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_010::convert_shape_0526(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0530(value: &i32, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0531(value: &aws_sdk_sagemaker::types::UltraServerInfo, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28770).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.r#type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0532(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0533(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0534(value: &aws_sdk_sagemaker::types::UserContext, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(8283).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.domain_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12262).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.iam_identity.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0250(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29471).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.user_profile_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29472).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.user_profile_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0535(value: &aws_sdk_sagemaker::types::UserProfileDetails, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(6002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creation_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0141(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8283).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.domain_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14601).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.last_modified_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0304(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0538(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29472).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.user_profile_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0536(value: &[aws_sdk_sagemaker::types::UserProfileDetails], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_011::convert_shape_0535(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0537(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0538(value: &aws_sdk_sagemaker::types::UserProfileStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0539(value: &f32, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Float(inventory_core::record::Float::new(f64::from(*value))))
}

pub(crate) fn convert_shape_0540(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0541(value: &aws_sdk_sagemaker::types::WarmPoolResourceStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0542(value: &aws_sdk_sagemaker::types::WarmPoolStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(22405).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.resource_retained_billable_time_in_seconds.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0430(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22744).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.reused_by_job.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0541(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0543(value: &aws_sdk_sagemaker::types::WorkerAccessConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(23418).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.s3_presign.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0435(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0544(value: &aws_sdk_sagemaker::types::Workforce, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(4557).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.cognito_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0116(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5890).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.create_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0481(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.failure_reason.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13561).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.ip_address_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0547(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14715).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.last_updated_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0481(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18027).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.oidc_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0374(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25560).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.source_ip_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0449(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0551(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26542).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.sub_domain.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30468).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.workforce_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.workforce_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30470).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.workforce_vpc_config.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0554(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0545(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0546(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0547(value: &aws_sdk_sagemaker::types::WorkforceIpAddressType, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0548(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0549(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0550(value: &[String], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_011::convert_shape_0549(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0551(value: &aws_sdk_sagemaker::types::WorkforceStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0552(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0553(value: &[String], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_011::convert_shape_0552(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0554(value: &aws_sdk_sagemaker::types::WorkforceVpcConfigResponse, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(24131).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.security_group_ids.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0550(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26628).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.subnets.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0553(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30096).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.vpc_endpoint_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30111).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.vpc_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0555(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0556(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0557(value: &[aws_sdk_sagemaker::types::Workforce], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_011::convert_shape_0544(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0558(value: &aws_sdk_sagemaker::types::Workteam, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(5890).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.create_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0481(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7534).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.description.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14715).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.last_updated_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0481(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16324).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.member_definitions.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0311(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17674).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.notification_configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0367(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20179).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.product_listing_ids.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_008::convert_shape_0404(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26542).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.sub_domain.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30444).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.worker_access_configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0543(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30468).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.workforce_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30525).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.workteam_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30526).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.workteam_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0559(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0560(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0561(value: &[aws_sdk_sagemaker::types::Workteam], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_011::convert_shape_0558(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

