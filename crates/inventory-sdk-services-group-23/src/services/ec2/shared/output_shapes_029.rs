pub(crate) fn convert_shape_0990(value: &aws_sdk_ec2::types::TransitGatewayAttachmentBgpConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2938).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.bgp_status.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0090(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(19069).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.peer_address.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(19070).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.peer_asn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_017::convert_shape_0593(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28505).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_address.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28508).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_asn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_017::convert_shape_0593(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0991(value: &[aws_sdk_ec2::types::TransitGatewayAttachmentBgpConfiguration], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_0990(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0992(value: &[aws_sdk_ec2::types::TransitGatewayAttachment], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_028::convert_shape_0988(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0993(value: &aws_sdk_ec2::types::TransitGatewayAttachmentNatGatewaySupportState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0994(value: &aws_sdk_ec2::types::TransitGatewayAttachmentNatSystemRouteSupportValue, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0995(value: &aws_sdk_ec2::types::TransitGatewayAttachmentPropagation, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_030::convert_shape_1035(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28567).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_route_table_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0996(value: &[aws_sdk_ec2::types::TransitGatewayAttachmentPropagation], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_0995(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0997(value: &aws_sdk_ec2::types::TransitGatewayAttachmentResourceType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0998(value: &aws_sdk_ec2::types::TransitGatewayAttachmentState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0999(value: &aws_sdk_ec2::types::TransitGatewayConfigurationDescribeEndpointStructure, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2416).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zone_ids.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0176(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(2423).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zones.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_004::convert_shape_0177(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28511).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_attachment_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28530).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1000(value: &aws_sdk_ec2::types::TransitGatewayConnect, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(6002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.creation_time.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0214(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18282).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.options.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1002(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_0998(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28511).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_attachment_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28530).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28601).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transport_transit_gateway_attachment_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1001(value: &[aws_sdk_ec2::types::TransitGatewayConnect], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_1000(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1002(value: &aws_sdk_ec2::types::TransitGatewayConnectOptions, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(20405).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.protocol.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_021::convert_shape_0751(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1003(value: &aws_sdk_ec2::types::TransitGatewayConnectPeer, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(5082).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.connect_peer_configuration.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1004(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(6002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.creation_time.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0214(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1006(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28511).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_attachment_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28526).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_connect_peer_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1004(value: &aws_sdk_ec2::types::TransitGatewayConnectPeerConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2933).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.bgp_configurations.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_0991(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(13124).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.inside_cidr_blocks.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_011::convert_shape_0384(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(19069).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.peer_address.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(20405).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.protocol.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_021::convert_shape_0751(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28505).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_address.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1005(value: &[aws_sdk_ec2::types::TransitGatewayConnectPeer], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_1003(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1006(value: &aws_sdk_ec2::types::TransitGatewayConnectPeerState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1007(value: &[aws_sdk_ec2::types::TransitGateway], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_028::convert_shape_0986(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1008(value: &aws_sdk_ec2::types::TransitGatewayMeteringPolicy, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(16572).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.middlebox_attachment_ids.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_031::convert_shape_1064(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1010(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28530).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28536).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_metering_policy_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(29020).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.update_effective_at.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_017::convert_shape_0614(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1009(value: &[aws_sdk_ec2::types::TransitGatewayMeteringPolicy], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_1008(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1010(value: &aws_sdk_ec2::types::TransitGatewayMeteringPolicyState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1011(value: &aws_sdk_ec2::types::TransitGatewayMulticastDomain, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(6002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.creation_time.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0214(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18282).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.options.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1013(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18674).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.owner_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1014(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28530).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28539).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_multicast_domain_arn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28540).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_multicast_domain_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1012(value: &[aws_sdk_ec2::types::TransitGatewayMulticastDomain], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_1011(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1013(value: &aws_sdk_ec2::types::TransitGatewayMulticastDomainOptions, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2230).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.auto_accept_shared_associations.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0077(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(12427).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.igmpv2_support.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_010::convert_shape_0359(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26196).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.static_sources_support.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_027::convert_shape_0928(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1014(value: &aws_sdk_ec2::types::TransitGatewayMulticastDomainState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1015(value: &aws_sdk_ec2::types::TransitGatewayNatRule, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(15842).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.match_source_cidr.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(17171).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.nat_cidr.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(23172).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.rule_number.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_013::convert_shape_0461(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_1017(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1016(value: &[aws_sdk_ec2::types::TransitGatewayNatRule], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_1015(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1017(value: &aws_sdk_ec2::types::TransitGatewayNatRuleState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1018(value: &aws_sdk_ec2::types::TransitGatewayNetworkFunctionAttachment, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2416).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zone_ids.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_031::convert_shape_1064(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(2423).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zones.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_031::convert_shape_1064(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(6002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.creation_time.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_017::convert_shape_0614(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(22341).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.resource_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(22378).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.resource_owner_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_0998(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28511).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_attachment_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28530).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(28544).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_owner_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1019(value: &[aws_sdk_ec2::types::TransitGatewayNetworkFunctionAttachment], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_1018(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1020(value: &aws_sdk_ec2::types::TransitGatewayOptions, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(1136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.amazon_side_asn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_017::convert_shape_0593(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(1841).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.association_default_route_table_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(2231).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.auto_accept_shared_attachments.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0078(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(7209).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.default_route_table_association.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0219(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(7210).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.default_route_table_propagation.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0220(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(8158).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.dns_support.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_006::convert_shape_0243(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(9065).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.encryption_support.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_007::convert_shape_0268(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(17086).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.multicast_support.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_018::convert_shape_0623(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(20336).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.propagation_default_route_table_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(24133).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.security_group_referencing_support.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_026::convert_shape_0891(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28517).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_cidr_blocks.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_031::convert_shape_1064(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(30174).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.vpn_ecmp_support.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_036::convert_shape_1216(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1021(value: &aws_sdk_ec2::types::TransitGatewayPeeringAttachment, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(147).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.accepter_tgw_info.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_020::convert_shape_0700(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(148).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.accepter_transit_gateway_attachment_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(6002).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.creation_time.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_005::convert_shape_0214(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18282).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.options.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_030::convert_shape_1025(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(22046).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.requester_tgw_info.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_020::convert_shape_0700(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_029::convert_shape_0998(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.status.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_020::convert_shape_0699(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28511).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.transit_gateway_attachment_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1022(value: &[aws_sdk_ec2::types::TransitGatewayPeeringAttachment], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_029::convert_shape_1021(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1023(value: &aws_sdk_ec2::types::TransitGatewayPeeringAttachmentMultipathResilienceMode, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

