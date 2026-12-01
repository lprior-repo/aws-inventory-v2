pub(crate) fn convert_shape_0140(value: &aws_sdk_mediaconnect::types::RistStandardDestinationEndpointConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(7592).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_address;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(7647).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_ingest_port;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0069(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0141(value: &aws_sdk_mediaconnect::types::RistStandardSourceEndpointConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(7647).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_ingest_port;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0069(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(21228).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.recovery_latency_milliseconds;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0085(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0142(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0143(value: &aws_sdk_mediaconnect::types::RouterContentQualityAnalysisConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::RouterContentQualityAnalysisConfiguration::ContentLevel(member) => {
            let field_id = inventory_core::record::FieldId::new(5434).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0017(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in RouterContentQualityAnalysisConfiguration")),
    }
}

pub(crate) fn convert_shape_0144(value: &aws_sdk_mediaconnect::types::RouterContentQualityAnalysisType, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0145(value: &i32, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0146(value: &aws_sdk_mediaconnect::types::RouterInput, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(1798).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.associated_destination_endpoint_arns.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0023(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(2406).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.availability_zone;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(4957).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0148(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5441).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.content_quality_analysis_configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0143(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5443).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.content_quality_analysis_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0144(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5964).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.created_at;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0244(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(13115).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.input_type;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0162(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(13557).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.ip_address.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15571).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.maintenance_configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0087(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15578).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.maintenance_schedule.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0089(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15579).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.maintenance_schedule_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0090(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(15588).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.maintenance_type;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0091(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16126).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.maximum_bitrate;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0085(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16171).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.maximum_routed_outputs.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0069(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(16415).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.messages;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0153(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(21415).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.region_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(23017).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.routed_outputs;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0069(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(23064).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.routing_scope;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0184(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.state;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0156(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.stream_details.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0157(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.tags;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0263(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27803).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.tier;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0158(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28500).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.transit_encryption.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0159(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(29092).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.updated_at;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0244(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0147(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0148(value: &aws_sdk_mediaconnect::types::RouterInputConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::RouterInputConfiguration::DestinationEndpoint(member) => {
            let field_id = inventory_core::record::FieldId::new(7628).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0033(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputConfiguration::Failover(member) => {
            let field_id = inventory_core::record::FieldId::new(10278).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0049(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputConfiguration::MediaConnectFlow(member) => {
            let field_id = inventory_core::record::FieldId::new(16220).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0093(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputConfiguration::MediaLiveChannel(member) => {
            let field_id = inventory_core::record::FieldId::new(16241).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0099(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputConfiguration::Merge(member) => {
            let field_id = inventory_core::record::FieldId::new(16362).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0108(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputConfiguration::Standard(member) => {
            let field_id = inventory_core::record::FieldId::new(25983).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0232(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in RouterInputConfiguration")),
    }
}

pub(crate) fn convert_shape_0149(value: &aws_sdk_mediaconnect::types::RouterInputDestinationEndpointAssociatedResourceDetails, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(16126).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.maximum_bitrate;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0085(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16415).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.messages;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0153(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.state;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0156(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0150(value: &aws_sdk_mediaconnect::types::RouterInputDestinationEndpointConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(23021).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.router_input_arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0151(value: &aws_sdk_mediaconnect::types::RouterInputDestinationEndpointConnectionDetails, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(25504).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.source_encryption_configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0037(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25507).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.source_encryption_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0040(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(25512).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.source_endpoint_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0214(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0152(value: &aws_sdk_mediaconnect::types::RouterInputMessage, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(4497).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.code;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(16371).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.message;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0153(value: &[aws_sdk_mediaconnect::types::RouterInputMessage], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_004::convert_shape_0152(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0154(value: &aws_sdk_mediaconnect::types::RouterInputProtocol, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0155(value: &aws_sdk_mediaconnect::types::RouterInputProtocolConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::RouterInputProtocolConfiguration::Rist(member) => {
            let field_id = inventory_core::record::FieldId::new(22836).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0138(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputProtocolConfiguration::RtmpPush(member) => {
            let field_id = inventory_core::record::FieldId::new(23120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0187(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputProtocolConfiguration::Rtp(member) => {
            let field_id = inventory_core::record::FieldId::new(23124).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0190(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputProtocolConfiguration::SrtCaller(member) => {
            let field_id = inventory_core::record::FieldId::new(25859).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0217(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputProtocolConfiguration::SrtListener(member) => {
            let field_id = inventory_core::record::FieldId::new(25863).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0223(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in RouterInputProtocolConfiguration")),
    }
}

pub(crate) fn convert_shape_0156(value: &aws_sdk_mediaconnect::types::RouterInputState, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0157(value: &aws_sdk_mediaconnect::types::RouterInputStreamDetails, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::RouterInputStreamDetails::DestinationEndpoint(member) => {
            let field_id = inventory_core::record::FieldId::new(7628).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0034(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputStreamDetails::Failover(member) => {
            let field_id = inventory_core::record::FieldId::new(10278).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0053(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputStreamDetails::MediaConnectFlow(member) => {
            let field_id = inventory_core::record::FieldId::new(16220).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0094(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputStreamDetails::MediaLiveChannel(member) => {
            let field_id = inventory_core::record::FieldId::new(16241).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0100(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputStreamDetails::Merge(member) => {
            let field_id = inventory_core::record::FieldId::new(16362).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0112(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputStreamDetails::Standard(member) => {
            let field_id = inventory_core::record::FieldId::new(25983).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0233(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in RouterInputStreamDetails")),
    }
}

pub(crate) fn convert_shape_0158(value: &aws_sdk_mediaconnect::types::RouterInputTier, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0159(value: &aws_sdk_mediaconnect::types::RouterInputTransitEncryption, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(9046).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.encryption_key_configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0160(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(9048).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.encryption_key_type.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0161(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0160(value: &aws_sdk_mediaconnect::types::RouterInputTransitEncryptionKeyConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::RouterInputTransitEncryptionKeyConfiguration::Automatic(member) => {
            let field_id = inventory_core::record::FieldId::new(2355).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0002(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterInputTransitEncryptionKeyConfiguration::SecretsManager(member) => {
            let field_id = inventory_core::record::FieldId::new(24078).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0195(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in RouterInputTransitEncryptionKeyConfiguration")),
    }
}

pub(crate) fn convert_shape_0161(value: &aws_sdk_mediaconnect::types::RouterInputTransitEncryptionKeyType, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0162(value: &aws_sdk_mediaconnect::types::RouterInputType, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0163(value: &aws_sdk_mediaconnect::types::RouterNetworkInterface, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(1663).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(1802).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.associated_input_count;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0069(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(1807).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.associated_output_count;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0069(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(4957).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.configuration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0165(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(5964).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.created_at;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0244(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(17317).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.network_interface_type;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0167(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(21415).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.region_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.state;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0166(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.tags;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0263(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(29092).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.updated_at;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0244(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0164(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0165(value: &aws_sdk_mediaconnect::types::RouterNetworkInterfaceConfiguration, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::RouterNetworkInterfaceConfiguration::Public(member) => {
            let field_id = inventory_core::record::FieldId::new(20530).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0129(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::RouterNetworkInterfaceConfiguration::Vpc(member) => {
            let field_id = inventory_core::record::FieldId::new(30054).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0251(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in RouterNetworkInterfaceConfiguration")),
    }
}

pub(crate) fn convert_shape_0166(value: &aws_sdk_mediaconnect::types::RouterNetworkInterfaceState, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0167(value: &aws_sdk_mediaconnect::types::RouterNetworkInterfaceType, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

