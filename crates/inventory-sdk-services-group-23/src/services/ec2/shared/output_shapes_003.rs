pub(crate) fn convert_shape_0126(value: &aws_sdk_ec2::types::CapacityBlockStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(3622).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_block_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3680).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_reservation_statuses.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0161(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13396).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.interconnect_status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0123(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28102).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.total_available_capacity.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0496(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28112).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.total_capacity.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0496(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28247).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.total_unavailable_capacity.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0496(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0127(value: &[aws_sdk_ec2::types::CapacityBlockStatus], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0126(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0128(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0129(value: &aws_sdk_ec2::types::CapacityManagerDataExportResponse, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(3634).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_manager_data_export_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5951).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.create_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14747).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.latest_delivery_s3_location_uri.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14748).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.latest_delivery_status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0131(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14749).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.latest_delivery_status_message.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14750).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.latest_delivery_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18561).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.output_format.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_021::convert_shape_0751(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23299).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.s3_bucket_name.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.s3_bucket_prefix.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23764).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.schedule.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_026::convert_shape_0917(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1046(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0130(value: &[aws_sdk_ec2::types::CapacityManagerDataExportResponse], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0129(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0131(value: &aws_sdk_ec2::types::CapacityManagerDataExportStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0132(value: &aws_sdk_ec2::types::CapacityReservation, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(706).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.adjustment_details.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0133(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(707).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.adjustment_status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0134(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2406).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.availability_zone.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.availability_zone_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2434).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.available_instance_count.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0496(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3607).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_allocations.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0120(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3622).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_block_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3654).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_reservation_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3662).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_reservation_fleet_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3666).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_reservation_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4704).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.commitment_info.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0139(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5890).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.create_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0229(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7413).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.delivery_preference.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0141(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8577).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.ebs_optimized.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9075).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.end_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0229(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9078).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.end_date_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0287(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.ephemeral_storage.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13232).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.instance_match_criteria.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_013::convert_shape_0459(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13248).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.instance_platform.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0150(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13296).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.instance_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13434).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.interruptible.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0101(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13435).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.interruptible_capacity_allocation.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0506(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13438).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.interruption_info.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0508(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14835).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.launch_status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0151(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18443).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.original_start_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18521).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.outpost_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18674).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.owner_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(19432).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.placement_group_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22124).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.reservation_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0166(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26044).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.start_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0159(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1046(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27562).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tenancy.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0163(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28151).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.total_instance_count.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0496(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28987).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.unused_reservation_billing_owner_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(30647).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.zero_size_preference.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_039::convert_shape_1333(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0133(value: &aws_sdk_ec2::types::CapacityReservationAdjustmentDetails, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(4702).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.commitment_duration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0104(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4703).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.commitment_end_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9075).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.end_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9078).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.end_date_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26044).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.start_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0134(value: &aws_sdk_ec2::types::CapacityReservationAdjustmentStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0135(value: &aws_sdk_ec2::types::CapacityReservationCancellationQuote, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(3560).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.cancellation_terms.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0116(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3657).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_reservation_cancellation_quote_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3666).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_reservation_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5951).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.create_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(6122).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.current_configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0140(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9944).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.expiration_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20851).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.quote_state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0138(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1046(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0136(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0137(value: &[aws_sdk_ec2::types::CapacityReservationCancellationQuote], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0135(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0138(value: &aws_sdk_ec2::types::CapacityReservationCancellationQuoteState, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0139(value: &aws_sdk_ec2::types::CapacityReservationCommitmentInfo, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(4702).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.commitment_duration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0104(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4703).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.commitment_end_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4707).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.committed_instance_count.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0496(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0140(value: &aws_sdk_ec2::types::CapacityReservationConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(13174).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.instance_count.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0496(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(22123).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.reservation_state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0141(value: &aws_sdk_ec2::types::CapacityReservationDeliveryPreference, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0142(value: &aws_sdk_ec2::types::CapacityReservationFleet, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(990).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.allocation_strategy.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2406).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.availability_zone.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.availability_zone_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3661).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_reservation_fleet_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3662).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.capacity_reservation_fleet_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5951).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.create_time.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9075).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.end_date.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_019::convert_shape_0670(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13232).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.instance_match_criteria.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0319(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13268).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.instance_requirements.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0473(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(13303).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.instance_type_specifications.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0317(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.state.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0145(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tags.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1046(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27562).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tenancy.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_009::convert_shape_0318(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28141).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.total_fulfilled_capacity.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0261(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28242).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.total_target_capacity.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0496(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0143(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0144(value: &[aws_sdk_ec2::types::CapacityReservationFleet], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0142(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0145(value: &aws_sdk_ec2::types::CapacityReservationFleetState, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0146(value: &aws_sdk_ec2::types::CapacityReservationGroup, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(11589).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.group_arn.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18674).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.owner_id.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0147(value: &[aws_sdk_ec2::types::CapacityReservationGroup], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0146(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0148(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0149(value: &[String], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0148(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0150(value: &aws_sdk_ec2::types::CapacityReservationInstancePlatform, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0151(value: &aws_sdk_ec2::types::CapacityReservationLaunchStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

