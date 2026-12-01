pub(crate) fn convert_shape_0099(value: &aws_sdk_mediaconnect::types::MediaLiveTransitEncryption, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(9046).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.encryption_key_configuration.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0100(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(9048).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.encryption_key_type.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0101(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0100(value: &aws_sdk_mediaconnect::types::MediaLiveTransitEncryptionKeyConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::MediaLiveTransitEncryptionKeyConfiguration::Automatic(member) => {
            let field_id = inventory_core::record::FieldId::new(2355).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0001(member, next_depth)?)])))
            }
        },
        aws_sdk_mediaconnect::types::MediaLiveTransitEncryptionKeyConfiguration::SecretsManager(member) => {
            let field_id = inventory_core::record::FieldId::new(24078).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0184(member, next_depth, exclusions, excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in MediaLiveTransitEncryptionKeyConfiguration")),
    }
}

pub(crate) fn convert_shape_0101(value: &aws_sdk_mediaconnect::types::MediaLiveTransitEncryptionKeyType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0102(value: &aws_sdk_mediaconnect::types::MergeRouterInputConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(16366).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.merge_recovery_window_milliseconds;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0081(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(17301).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.network_interface_arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(20407).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.protocol_configurations;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0105(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0103(value: &aws_sdk_mediaconnect::types::MergeRouterInputIndexedStreamDetails, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(25554).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.source_index;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(25559).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.source_ip_address.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0104(value: &aws_sdk_mediaconnect::types::MergeRouterInputProtocolConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::MergeRouterInputProtocolConfiguration::Rist(member) => {
            let field_id = inventory_core::record::FieldId::new(22836).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0132(member, next_depth, exclusions, excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::MergeRouterInputProtocolConfiguration::Rtp(member) => {
            let field_id = inventory_core::record::FieldId::new(23124).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0180(member, next_depth, exclusions, excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::MergeRouterInputProtocolConfiguration::SrtCaller(member) => {
            let field_id = inventory_core::record::FieldId::new(25859).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0206(member, next_depth, exclusions, excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::MergeRouterInputProtocolConfiguration::SrtListener(member) => {
            let field_id = inventory_core::record::FieldId::new(25863).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0212(member, next_depth, exclusions, excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in MergeRouterInputProtocolConfiguration")),
    }
}

pub(crate) fn convert_shape_0105(value: &[aws_sdk_mediaconnect::types::MergeRouterInputProtocolConfiguration], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0104(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0106(value: &aws_sdk_mediaconnect::types::MergeRouterInputStreamDetails, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(25555).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.source_index_one_stream_details.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0103(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(25556).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.source_index_zero_stream_details.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0103(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0107(value: &aws_sdk_mediaconnect::types::MessageDetail, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(4497).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.code.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(16371).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.message.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(22371).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.resource_name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0108(value: &aws_sdk_mediaconnect::types::MulticastSourceSettings, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17084).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.multicast_source_ip.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0109(value: &[aws_sdk_mediaconnect::types::PublicRouterNetworkInterfaceRule], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0124(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0110(value: &aws_sdk_mediaconnect::types::OwnedResourceShareDetails, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(24869).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.share_state;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0131(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0111(value: &aws_sdk_mediaconnect::types::Passthrough, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    drop(value);
    let fields = std::collections::BTreeMap::new();
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0112(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0113(value: &aws_sdk_mediaconnect::types::PidMapRule, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(350).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.action;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(15827).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.match_expression;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0114(value: &[aws_sdk_mediaconnect::types::PidMapRule], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0113(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0115(value: &aws_sdk_mediaconnect::types::PreferredDayTimeMaintenanceConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(6980).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.day;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0018(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27828).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.time;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0116(value: &aws_sdk_mediaconnect::types::ProgramClockReferencePidConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::ProgramClockReferencePidConfiguration::Passthrough(member) => {
            let field_id = inventory_core::record::FieldId::new(18969).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0111(member, next_depth)?)])))
            }
        },
        aws_sdk_mediaconnect::types::ProgramClockReferencePidConfiguration::Set(member) => {
            let field_id = inventory_core::record::FieldId::new(24651).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0112(member, next_depth)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in ProgramClockReferencePidConfiguration")),
    }
}

pub(crate) fn convert_shape_0117(value: &aws_sdk_mediaconnect::types::ProgramMapTablePidConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::ProgramMapTablePidConfiguration::Passthrough(member) => {
            let field_id = inventory_core::record::FieldId::new(18969).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0111(member, next_depth)?)])))
            }
        },
        aws_sdk_mediaconnect::types::ProgramMapTablePidConfiguration::Set(member) => {
            let field_id = inventory_core::record::FieldId::new(24651).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0112(member, next_depth)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in ProgramMapTablePidConfiguration")),
    }
}

pub(crate) fn convert_shape_0118(value: &aws_sdk_mediaconnect::types::ProgramNumberConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::ProgramNumberConfiguration::Passthrough(member) => {
            let field_id = inventory_core::record::FieldId::new(18969).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0111(member, next_depth)?)])))
            }
        },
        aws_sdk_mediaconnect::types::ProgramNumberConfiguration::Set(member) => {
            let field_id = inventory_core::record::FieldId::new(24651).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in ProgramNumberConfiguration")),
    }
}

pub(crate) fn convert_shape_0119(value: &aws_sdk_mediaconnect::types::Protocol, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0120(value: &aws_sdk_mediaconnect::types::PublicDestinationEndpointNetworkingConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(7594).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_allow_rules;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0122(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0121(value: &aws_sdk_mediaconnect::types::PublicDestinationEndpointNetworkingConfigurationAllowRule, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(4151).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.cidr;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0122(value: &[aws_sdk_mediaconnect::types::PublicDestinationEndpointNetworkingConfigurationAllowRule], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0121(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0123(value: &aws_sdk_mediaconnect::types::PublicRouterNetworkInterfaceConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(1037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.allow_rules;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0109(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0124(value: &aws_sdk_mediaconnect::types::PublicRouterNetworkInterfaceRule, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(4151).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.cidr;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0125(value: &aws_sdk_mediaconnect::types::PublicSourceEndpointNetworkingConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(25422).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.source_allow_rules;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0127(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0126(value: &aws_sdk_mediaconnect::types::PublicSourceEndpointNetworkingConfigurationAllowRule, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(4151).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.cidr;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0127(value: &[aws_sdk_mediaconnect::types::PublicSourceEndpointNetworkingConfigurationAllowRule], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0126(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0128(value: &aws_sdk_mediaconnect::types::PublicTlsEncryptionConfiguration, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    drop(value);
    let fields = std::collections::BTreeMap::new();
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0129(value: &aws_sdk_mediaconnect::types::ResourceShareDetails, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::ResourceShareDetails::Consumed(member) => {
            let field_id = inventory_core::record::FieldId::new(5255).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0015(member, next_depth, exclusions, excluded_fields)?)])))
            }
        },
        aws_sdk_mediaconnect::types::ResourceShareDetails::Owned(member) => {
            let field_id = inventory_core::record::FieldId::new(18664).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0110(member, next_depth, exclusions, excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in ResourceShareDetails")),
    }
}

pub(crate) fn convert_shape_0130(value: &aws_sdk_mediaconnect::types::ResourceShareOwnership, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0131(value: &aws_sdk_mediaconnect::types::ResourceShareState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0132(value: &aws_sdk_mediaconnect::types::RistRouterInputConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(19641).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.port;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(21228).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.recovery_latency_milliseconds;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0081(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0133(value: &aws_sdk_mediaconnect::types::RistRouterOutputConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(7592).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_address;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(7677).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_port;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0134(value: &aws_sdk_mediaconnect::types::RistStandardDestinationEndpointConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(7592).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_address;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(7647).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_ingest_port;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0135(value: &aws_sdk_mediaconnect::types::RistStandardSourceEndpointConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(7647).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.destination_ingest_port;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(21228).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.recovery_latency_milliseconds;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0081(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0136(value: &aws_sdk_mediaconnect::types::RouterContentQualityAnalysisConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_mediaconnect::types::RouterContentQualityAnalysisConfiguration::ContentLevel(member) => {
            let field_id = inventory_core::record::FieldId::new(5434).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if exclusions.contains(field_id) || excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0016(member, next_depth, exclusions, excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in RouterContentQualityAnalysisConfiguration")),
    }
}

pub(crate) fn convert_shape_0137(value: &aws_sdk_mediaconnect::types::RouterContentQualityAnalysisType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0138(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

