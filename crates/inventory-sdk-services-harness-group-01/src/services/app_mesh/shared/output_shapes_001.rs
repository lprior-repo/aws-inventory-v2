pub(crate) fn convert_shape_0045(value: &aws_sdk_appmesh::types::ListenerTlsSdsCertificate, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(45218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.secret_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0046(value: &aws_sdk_appmesh::types::ListenerTlsValidationContext, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(46598).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.subject_alternative_names.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0076(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(47998).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.trust.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0047(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0047(value: &aws_sdk_appmesh::types::ListenerTlsValidationContextTrust, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_appmesh::types::ListenerTlsValidationContextTrust::File(member) => {
            let field_id = inventory_core::record::FieldId::new(37190).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0082(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_appmesh::types::ListenerTlsValidationContextTrust::Sds(member) => {
            let field_id = inventory_core::record::FieldId::new(45170).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0083(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in ListenerTlsValidationContextTrust")),
    }
}

pub(crate) fn convert_shape_0048(value: &[aws_sdk_appmesh::types::Listener], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0038(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0049(value: &aws_sdk_appmesh::types::Logging, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(30747).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.access_log.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0000(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0050(value: &aws_sdk_appmesh::types::LoggingFormat, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_appmesh::types::LoggingFormat::Json(member) => {
            let field_id = inventory_core::record::FieldId::new(39395).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0034(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_appmesh::types::LoggingFormat::Text(member) => {
            let field_id = inventory_core::record::FieldId::new(47344).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0078(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in LoggingFormat")),
    }
}

pub(crate) fn convert_shape_0051(value: &i64, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(*value))
}

pub(crate) fn convert_shape_0052(value: &i32, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0053(value: &i32, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0054(value: &i32, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0055(value: &aws_sdk_appmesh::types::MeshData, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(40766).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.mesh_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(40810).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.metadata.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0067(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46100).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.spec.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0057(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0058(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0056(value: &aws_sdk_appmesh::types::MeshServiceDiscovery, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(39059).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.ip_preference.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0033(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0057(value: &aws_sdk_appmesh::types::MeshSpec, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(36075).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.egress_filter.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0022(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(45435).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.service_discovery.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0056(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0058(value: &aws_sdk_appmesh::types::MeshStatus, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(46358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0059(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0059(value: &aws_sdk_appmesh::types::MeshStatusCode, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0060(value: &aws_sdk_appmesh::types::OutlierDetection, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(32581).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.base_ejection_duration.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0019(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(38951).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.interval.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0019(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(40523).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.max_ejection_percent;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0061(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(40592).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.max_server_errors;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0062(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0061(value: &i32, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0062(value: &i64, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(*value))
}

pub(crate) fn convert_shape_0063(value: &aws_sdk_appmesh::types::PortMapping, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(42655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.port;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0064(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(43127).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.protocol;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0064(value: &i32, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0065(value: &aws_sdk_appmesh::types::PortProtocol, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0066(value: &[i32], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0064(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0067(value: &aws_sdk_appmesh::types::ResourceMetadata, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(31832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(34552).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.created_at;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0079(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(39763).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.last_updated_at;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0079(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(40767).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.mesh_owner;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(44308).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.resource_owner;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(48056).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.uid;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(48580).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.version;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0051(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0068(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0069(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0070(value: &aws_sdk_appmesh::types::ServiceDiscovery, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_appmesh::types::ServiceDiscovery::AwsCloudMap(member) => {
            let field_id = inventory_core::record::FieldId::new(32483).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0008(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_appmesh::types::ServiceDiscovery::Dns(member) => {
            let field_id = inventory_core::record::FieldId::new(35771).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0018(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in ServiceDiscovery")),
    }
}

pub(crate) fn convert_shape_0071(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0072(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0073(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0074(value: &[String], depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0073(item, next_depth, _exclusions, _excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0075(value: &aws_sdk_appmesh::types::SubjectAlternativeNameMatchers, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(36718).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.exact;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0074(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0076(value: &aws_sdk_appmesh::types::SubjectAlternativeNames, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(40440).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.r#match.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0075(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0077(value: &aws_sdk_appmesh::types::TcpTimeout, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(38201).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.idle.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0019(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0078(value: &String, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0079(value: &aws_sdk_appmesh::primitives::DateTime, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Time(inventory_core::record::Time::new(value.secs(), value.subsec_nanos()).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?))
}

pub(crate) fn convert_shape_0080(value: &aws_sdk_appmesh::types::TlsValidationContext, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(46598).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.subject_alternative_names.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0076(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(47998).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.trust.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0084(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0081(value: &aws_sdk_appmesh::types::TlsValidationContextAcmTrust, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(33260).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.certificate_authority_arns;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0013(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0082(value: &aws_sdk_appmesh::types::TlsValidationContextFileTrust, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(33264).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.certificate_chain;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0083(value: &aws_sdk_appmesh::types::TlsValidationContextSdsTrust, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(45218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.secret_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0084(value: &aws_sdk_appmesh::types::TlsValidationContextTrust, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_appmesh::types::TlsValidationContextTrust::Acm(member) => {
            let field_id = inventory_core::record::FieldId::new(30852).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0081(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_appmesh::types::TlsValidationContextTrust::File(member) => {
            let field_id = inventory_core::record::FieldId::new(37190).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0082(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_appmesh::types::TlsValidationContextTrust::Sds(member) => {
            let field_id = inventory_core::record::FieldId::new(45170).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0083(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in TlsValidationContextTrust")),
    }
}

pub(crate) fn convert_shape_0085(value: &aws_sdk_appmesh::types::VirtualNodeConnectionPool, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    match value {
        aws_sdk_appmesh::types::VirtualNodeConnectionPool::Grpc(member) => {
            let field_id = inventory_core::record::FieldId::new(37845).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0087(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_appmesh::types::VirtualNodeConnectionPool::Http(member) => {
            let field_id = inventory_core::record::FieldId::new(38055).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0089(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_appmesh::types::VirtualNodeConnectionPool::Http2(member) => {
            let field_id = inventory_core::record::FieldId::new(38056).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0088(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        aws_sdk_appmesh::types::VirtualNodeConnectionPool::Tcp(member) => {
            let field_id = inventory_core::record::FieldId::new(47165).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
            if _exclusions.contains(field_id) || _excluded_fields.contains(&field_id.value()) {
                Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::new()))
            } else {
                         Ok(inventory_core::record::Value::Map(std::collections::BTreeMap::from([(inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0093(member, next_depth, _exclusions, _excluded_fields)?)])))
            }
        },
        _ => Err(inventory_sdk_runtime::SdkServiceError::invalid_input("unknown union variant in VirtualNodeConnectionPool")),
    }
}

pub(crate) fn convert_shape_0086(value: &aws_sdk_appmesh::types::VirtualNodeData, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(40766).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.mesh_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(40810).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.metadata.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0067(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46100).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.spec.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0090(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(46358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        if let Some(member) = value.status.as_ref() {
            fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0091(member, next_depth, _exclusions, _excluded_fields)?)));
        }
    }
    let field_id = inventory_core::record::FieldId::new(48666).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.virtual_node_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0087(value: &aws_sdk_appmesh::types::VirtualNodeGrpcConnectionPool, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(40579).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.max_requests;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0054(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0088(value: &aws_sdk_appmesh::types::VirtualNodeHttp2ConnectionPool, depth: usize, _exclusions: &inventory_core::record::MemberExclusions, _excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(40579).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !_exclusions.contains(field_id) && !_excluded_fields.contains(&field_id.value()) {
        let member = &value.max_requests;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0054(member, next_depth, _exclusions, _excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

