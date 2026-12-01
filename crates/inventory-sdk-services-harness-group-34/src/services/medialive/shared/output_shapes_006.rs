pub(crate) fn convert_shape_0228(value: &aws_sdk_medialive::types::H264Settings, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(532).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.adaptive_quantization.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0209(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(761).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.afd_signaling.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0020(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(1015).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.allow_explicit_weighted_prediction.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0210(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2993).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.bitrate.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0603(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3240).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.buf_fill_pct.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0579(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3241).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.buf_size.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0577(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4610).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.color_metadata.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0211(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4620).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.color_space_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0212(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9318).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.entropy_encoding.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0213(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10642).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.filter_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0214(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10809).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.fixed_afd.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0193(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10850).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.flicker_aq.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0215(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10967).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.force_field_pictures.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0216(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11080).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.framerate_control.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0217(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11082).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.framerate_denominator.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0601(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11083).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.framerate_numerator.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0601(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11510).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_b_reference.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0218(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11511).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_closed_cadence.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0577(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11512).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_num_b_frames.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0597(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11513).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_size.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0564(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11514).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_size_units.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0219(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14923).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.level.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0220(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15449).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.look_ahead_rate_control.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0221(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15896).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.max_bitrate.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0603(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16607).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.min_bitrate.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0577(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16626).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.min_i_interval.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0589(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16649).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.min_qp.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0620(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17738).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.num_ref_frames.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0622(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18778).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.par_control.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0222(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18779).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.par_denominator.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0601(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18780).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.par_numerator.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0601(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20209).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.profile.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0223(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20684).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.quality_level.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0224(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20856).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.qvbr_quality_level.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0608(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20935).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.rate_control_mode.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0225(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23742).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.scan_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0226(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23762).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.scene_change_detect.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0227(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25173).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.slices.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0616(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25354).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.softness.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0584(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25752).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.spatial_aq.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0229(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26569).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.subgop_length.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0230(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26961).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.syntax.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0231(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27554).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.temporal_aq.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0232(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27887).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.timecode_burnin_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0535(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27889).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.timecode_insertion.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0233(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0229(value: &aws_sdk_medialive::types::H264SpatialAq, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0230(value: &aws_sdk_medialive::types::H264SubGopLength, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0231(value: &aws_sdk_medialive::types::H264Syntax, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0232(value: &aws_sdk_medialive::types::H264TemporalAq, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0233(value: &aws_sdk_medialive::types::H264TimecodeInsertionBehavior, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0234(value: &aws_sdk_medialive::types::H265AdaptiveQuantization, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0235(value: &aws_sdk_medialive::types::H265AlternativeTransferFunction, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0236(value: &aws_sdk_medialive::types::H265ColorMetadata, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0237(value: &aws_sdk_medialive::types::H265ColorSpaceSettings, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(4619).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.color_space_passthrough_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0122(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(8251).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.dolby_vision81_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0133(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11777).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.hdr10_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0257(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11921).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.hlg2020_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0258(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(21062).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.rec601_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_012::convert_shape_0460(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(21063).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.rec709_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_012::convert_shape_0461(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0238(value: &aws_sdk_medialive::types::H265Deblocking, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0239(value: &aws_sdk_medialive::types::H265FilterSettings, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2267).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.auto_filter_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0058(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2763).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.bandwidth_reduction_filter_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0076(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17602).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.none_filter_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_012::convert_shape_0443(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(19166).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.perceptual_filter_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_012::convert_shape_0454(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27555).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.temporal_filter_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0528(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0240(value: &aws_sdk_medialive::types::H265FlickerAq, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0241(value: &aws_sdk_medialive::types::H265GopBReference, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0242(value: &aws_sdk_medialive::types::H265GopSizeUnits, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0243(value: &aws_sdk_medialive::types::H265Level, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0244(value: &aws_sdk_medialive::types::H265LookAheadRateControl, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0245(value: &aws_sdk_medialive::types::H265MvOverPictureBoundaries, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0246(value: &aws_sdk_medialive::types::H265MvTemporalPredictor, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0247(value: &aws_sdk_medialive::types::H265Profile, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0248(value: &aws_sdk_medialive::types::H265RateControlMode, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0249(value: &aws_sdk_medialive::types::H265ScanType, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0250(value: &aws_sdk_medialive::types::H265SceneChangeDetect, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0251(value: &aws_sdk_medialive::types::H265Settings, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(532).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.adaptive_quantization.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0234(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(761).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.afd_signaling.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0020(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(1112).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.alternative_transfer_function.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0235(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2993).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.bitrate.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0605(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(3241).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.buf_size.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0606(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4610).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.color_metadata.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0236(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(4620).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.color_space_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0237(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(7040).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.deblocking.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0238(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10642).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.filter_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0239(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10809).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.fixed_afd.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0193(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(10850).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.flicker_aq.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0240(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11082).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.framerate_denominator.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0614(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11083).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.framerate_numerator.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0601(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11510).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_b_reference.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0241(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11511).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_closed_cadence.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0577(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11512).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_num_b_frames.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0588(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11513).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_size.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0564(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(11514).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.gop_size_units.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0242(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(14923).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.level.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0243(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15449).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.look_ahead_rate_control.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0244(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15896).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.max_bitrate.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0605(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16607).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.min_bitrate.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0592(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16626).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.min_i_interval.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0589(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16649).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.min_qp.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0620(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17117).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.mv_over_picture_boundaries.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0245(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(17118).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.mv_temporal_predictor.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0246(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18779).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.par_denominator.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0601(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(18780).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.par_numerator.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0601(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20209).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.profile.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0247(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20856).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.qvbr_quality_level.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0608(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(20935).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.rate_control_mode.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0248(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23742).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.scan_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0249(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(23762).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.scene_change_detect.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0250(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25173).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.slices.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0612(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(26569).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.subgop_length.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0252(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27803).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tier.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0253(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27820).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tile_height.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_016::convert_shape_0638(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27823).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tile_padding.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0254(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27825).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.tile_width.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_015::convert_shape_0627(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27887).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.timecode_burnin_settings.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_014::convert_shape_0535(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27889).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.timecode_insertion.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0255(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(28625).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.treeblock_size.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0256(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0252(value: &aws_sdk_medialive::types::H265SubGopLength, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

