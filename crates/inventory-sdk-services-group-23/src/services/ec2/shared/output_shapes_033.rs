pub(crate) fn convert_shape_1113(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteInternetScope, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1114(value: &[aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRoute], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_032::convert_shape_1107(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1115(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteOrigin, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1116(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_1117(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteReachabilityScope, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1118(value: &[aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteReachabilityScope], depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_033::convert_shape_1117(item, next_depth)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1119(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteRibEntry, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(16210).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.med.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18392).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.origin.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1115(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26218).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.status.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1121(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27367).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.target_type.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1133(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(27391).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.targets.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1132(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49137).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.announcement_target.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_032::convert_shape_1108(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49149).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.as_path_length.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49195).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.border_scope.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_032::convert_shape_1109(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49381).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.filtered.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0095(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49382).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.filtered_reason.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_032::convert_shape_1112(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49453).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.internet_scope.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1113(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49457).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.ipv4_destination_cidr_block.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49461).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.ipv6_destination_cidr_block.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49503).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.local_pref.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49543).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.mtu.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49605).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.prepend_count.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49698).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.route_preference.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1116(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1120(value: &[aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteRibEntry], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_033::convert_shape_1119(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1121(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteStatus, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1122(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTable, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(698).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.address_type.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1123(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(2406).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zone.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(2414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zone_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(18674).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.owner_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1130(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26146).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state_reason.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49903).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.virtual_edge_network_gateway_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49906).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.virtual_edge_network_gateway_route_table_arn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49912).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.virtual_edge_network_gateway_route_table_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1123(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTableAddressType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1124(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTableAssociation, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(2406).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zone.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(2414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zone_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(2937).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.bgp_options.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1125(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18674).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.owner_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(24043).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.secondary_subnet_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1128(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26146).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state_reason.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49908).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.virtual_edge_network_gateway_route_table_association_arn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49909).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.virtual_edge_network_gateway_route_table_association_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49912).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.virtual_edge_network_gateway_route_table_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1125(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTableAssociationBgpOptions, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(49697).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.route_filter.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1127(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49699).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.route_propagation_enabled.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0095(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1126(value: &[aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTableAssociation], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_033::convert_shape_1124(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1127(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTableAssociationRouteFilter, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(49521).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.max_prefix_length.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1128(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTableAssociationState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1129(value: &[aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTable], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_033::convert_shape_1122(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1130(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTableState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1131(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTarget, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(13687).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.ipv4_address.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(13699).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.ipv6_address.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(24024).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.secondary_interface_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(24043).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.secondary_subnet_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(30325).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.weight.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1134(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1132(value: &[aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTarget], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_033::convert_shape_1131(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1133(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayRouteTargetType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1134(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_1135(value: &aws_sdk_ec2::types::VirtualEdgeNetworkGatewayState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1136(value: &aws_sdk_ec2::types::VirtualEdgeNetworkRouteServerPeer, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(1136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.amazon_side_asn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_017::convert_shape_0593(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(2406).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zone.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(2414).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.availability_zone_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(2937).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.bgp_options.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1138(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18674).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.owner_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(22986).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.route_server_endpoint.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1139(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(24043).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.secondary_subnet_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(26130).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1142(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(26146).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.state_reason.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(27120).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.tags.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_028::convert_shape_0957(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49459).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.ipv4_peer_address_range.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49463).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.ipv6_peer_address_range.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49918).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.virtual_edge_network_route_server_peer_arn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(49919).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.virtual_edge_network_route_server_peer_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1137(value: &aws_sdk_ec2::types::VirtualEdgeNetworkRouteServerPeerBfdConfiguration, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(8427).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.duration.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49548).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.multiplier.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0099(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1138(value: &aws_sdk_ec2::types::VirtualEdgeNetworkRouteServerPeerBgpOptions, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(19070).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.peer_asn.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_017::convert_shape_0593(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(19080).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.peer_liveness_detection.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1141(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49190).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.bfd_configuration.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_033::convert_shape_1137(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_1139(value: &aws_sdk_ec2::types::VirtualEdgeNetworkRouteServerPeerEndpoint, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1140(value: &[aws_sdk_ec2::types::VirtualEdgeNetworkRouteServerPeer], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_033::convert_shape_1136(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_1141(value: &aws_sdk_ec2::types::VirtualEdgeNetworkRouteServerPeerLivenessDetection, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1142(value: &aws_sdk_ec2::types::VirtualEdgeNetworkRouteServerPeerState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_1143(value: &aws_sdk_ec2::types::VirtualizationType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

