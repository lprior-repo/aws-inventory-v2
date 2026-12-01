pub(crate) fn convert_shape_0000(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0001(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0002(value: &std::collections::HashMap<String, String>, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::Map(value.iter().map(|(key, item)| Ok((inventory_core::record::Key::Name(key.clone()), super::output_shapes_000::convert_shape_0004(item, next_depth, _exclusions, _excluded_fields)?))).collect::<Result<std::collections::BTreeMap<_, _>, inventory_sdk_runtime::SdkServiceError>>()?))
}

pub(crate) fn convert_shape_0003(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0004(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0005(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0006(value: &aws_sdk_backup::types::AccessPointStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0007(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0008(value: &aws_sdk_backup::types::AdvancedBackupSetting, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2700).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_options.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0017(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22460).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.resource_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0009(value: &[aws_sdk_backup::types::AdvancedBackupSetting], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0008(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0010(value: &aws_sdk_backup::types::AggregatedScanResult, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(10264).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.failed_scan.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0029(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10710).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.findings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0097(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14520).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.last_computed.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0011(value: &[aws_sdk_backup::types::ListAccessPointsMember], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0059(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0012(value: &aws_sdk_backup::types::BackupJob, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(271).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.account_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2696).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_job_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2700).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_options.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0017(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2731).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_size_in_bytes.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0060(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2738).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2740).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_vault_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2743).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_vault_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3372).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.bytes_transferred.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0060(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4782).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.completion_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5969).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.created_by.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0071(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5994).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creation_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9044).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.encryption_key_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9897).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.expected_completion_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12273).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.iam_role_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12999).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.initiation_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13760).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.is_encrypted;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0030(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(13803).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.is_parent;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0030(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16378).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.message_category.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18856).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.parent_job_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(19146).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.percent_done.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(21235).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.recovery_point_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(21238).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.recovery_point_lifecycle.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0057(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22269).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.resource_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22371).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.resource_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22460).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.resource_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.start_by.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0013(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26242).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.status_message.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29683).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.vault_lock_state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29687).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.vault_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0013(value: &aws_sdk_backup::types::BackupJobState, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0014(value: &[aws_sdk_backup::types::BackupJob], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0012(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0015(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0016(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0017(value: &std::collections::HashMap<String, String>, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::Map(value.iter().map(|(key, item)| Ok((inventory_core::record::Key::Name(key.clone()), super::output_shapes_000::convert_shape_0016(item, next_depth, _exclusions, _excluded_fields)?))).collect::<Result<std::collections::BTreeMap<_, _>, inventory_sdk_runtime::SdkServiceError>>()?))
}

pub(crate) fn convert_shape_0018(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0019(value: &[aws_sdk_backup::types::BackupPlansListMember], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0020(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0020(value: &aws_sdk_backup::types::BackupPlansListMember, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(743).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.advanced_backup_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0009(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2702).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_plan_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2704).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_plan_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2705).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_plan_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5994).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creation_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(6011).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creator_request_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7369).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.deletion_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14559).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.last_execution_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29792).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.version_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0021(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0022(value: &[aws_sdk_backup::types::BackupSelectionsListMember], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0023(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0023(value: &aws_sdk_backup::types::BackupSelectionsListMember, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2704).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_plan_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5994).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creation_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(6011).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creator_request_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(12273).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.iam_role_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(24251).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.selection_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(24252).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.selection_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0024(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0025(value: &[aws_sdk_backup::types::BackupVaultListMember], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0026(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0026(value: &aws_sdk_backup::types::BackupVaultListMember, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(1406).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.appliance_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2740).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_vault_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2743).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.backup_vault_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5994).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creation_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(6011).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.creator_request_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9044).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.encryption_key_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9048).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.encryption_key_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0041(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15292).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.lock_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15301).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.locked.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0029(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16054).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.max_retention_days.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0060(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16653).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.min_retention_days.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0060(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17824).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.number_of_recovery_points;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0061(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(29686).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.vault_state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0111(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29687).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.vault_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0112(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0027(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0028(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0029(value: &bool, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Bool(*value))
}

pub(crate) fn convert_shape_0030(value: &bool, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Bool(*value))
}

pub(crate) fn convert_shape_0031(value: &aws_sdk_backup::types::CalculatedLifecycle, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(7310).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.delete_at.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17005).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.move_to_cold_storage_at.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0117(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0032(value: &[String], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0114(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0033(value: &aws_sdk_backup::types::ControlInputParameter, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(18813).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.parameter_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18822).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.parameter_value.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0034(value: &[aws_sdk_backup::types::ControlInputParameter], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0033(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0035(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0036(value: &aws_sdk_backup::types::ControlScope, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(4803).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.compliance_resource_ids.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0032(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4805).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.compliance_resource_types.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0085(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0116(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

