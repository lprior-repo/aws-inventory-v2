pub(crate) fn convert_shape_0043(value: &[aws_sdk_autoscaling::types::DistributionSegment], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0042(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0044(value: &aws_sdk_autoscaling::types::EnabledMetric, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(11561).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.granularity.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(16467).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.metric.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0045(value: &[aws_sdk_autoscaling::types::EnabledMetric], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0044(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0046(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0047(value: &str, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.to_owned()))
}

pub(crate) fn convert_shape_0048(value: &[String], depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0047(item, next_depth)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0049(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0050(value: &aws_sdk_autoscaling::types::ImpairedZoneHealthCheckBehavior, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0051(value: &aws_sdk_autoscaling::types::Instance, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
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
    let field_id = inventory_core::record::FieldId::new(11834).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.health_status.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(12471).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.image_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(13214).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.instance_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(13296).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.instance_type.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(14820).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.launch_configuration_name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(14836).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.launch_template.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(15029).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.lifecycle_state.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0066(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(20381).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.protected_from_scale_in.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0056(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(30330).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.weighted_capacity.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0052(value: &aws_sdk_autoscaling::types::InstanceGeneration, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0053(value: &[aws_sdk_autoscaling::types::InstanceGeneration], depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0052(item, next_depth)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0054(value: &aws_sdk_autoscaling::types::InstanceLifecyclePolicy, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(22681).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.retention_triggers.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0122(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0055(value: &aws_sdk_autoscaling::types::InstanceMaintenancePolicy, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(15967).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.max_healthy_percentage.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0061(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16625).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.min_healthy_percentage.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0062(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0056(value: &bool, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Bool(*value))
}

pub(crate) fn convert_shape_0057(value: &aws_sdk_autoscaling::types::InstanceRequirements, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(108).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.accelerator_count.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0000(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(109).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.accelerator_manufacturers.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0002(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(110).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.accelerator_names.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0004(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(117).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.accelerator_total_memory_mib.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0005(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(119).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.accelerator_types.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0007(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(1068).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.allowed_instance_types.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0011(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(2773).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.bare_metal.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0023(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(2823).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.baseline_ebs_bandwidth_mbps.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0024(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(2832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.baseline_performance_factors.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0025(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(3291).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.burstable_performance.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0026(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(5745).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.cpu_manufacturers.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0036(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(9759).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.excluded_instance_types.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0048(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(13198).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.instance_generations.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0053(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(15255).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.local_storage.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0068(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(15256).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.local_storage_types.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0070(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16077).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.max_spot_price_as_percentage_of_optimal_on_demand_price.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0094(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16346).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.memory_gib_per_v_cpu.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0073(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16352).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.memory_mib.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0074(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(17243).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.network_bandwidth_gbps.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0088(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(17304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.network_interface_count.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0089(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18057).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.on_demand_max_price_percentage_over_lowest_price.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0094(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(22062).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.require_hibernate_support.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0092(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(25817).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.spot_max_price_percentage_over_lowest_price.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0094(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(28156).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.total_local_storage_gb.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0146(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(29530).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.v_cpu_count.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0149(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0058(value: &aws_sdk_autoscaling::types::InstanceReusePolicy, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(22743).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.reuse_on_scale_in.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0124(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0059(value: &[aws_sdk_autoscaling::types::Instance], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0051(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0060(value: &aws_sdk_autoscaling::types::InstancesDistribution, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(8091).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.distribution_segments.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0043(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18047).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.on_demand_allocation_strategy.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(18048).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.on_demand_base_capacity.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0095(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18061).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.on_demand_percentage_above_base_capacity.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0096(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(25803).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.spot_allocation_strategy.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(25810).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.spot_instance_pools.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_003::convert_shape_0130(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(25816).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.spot_max_price.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0061(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0062(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0063(value: &aws_sdk_autoscaling::types::LaunchTemplate, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(14844).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.launch_template_specification.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(18655).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.overrides.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0098(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0064(value: &aws_sdk_autoscaling::types::LaunchTemplateOverrides, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(12471).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.image_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(13268).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.instance_requirements.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0057(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(13296).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.instance_type.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(14844).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.launch_template_specification.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0065(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(30330).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.weighted_capacity.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0065(value: &aws_sdk_autoscaling::types::LaunchTemplateSpecification, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(14840).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.launch_template_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(14842).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.launch_template_name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(29780).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.version.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0066(value: &aws_sdk_autoscaling::types::LifecycleState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0067(value: &[String], depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_003::convert_shape_0156(item, next_depth)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0068(value: &aws_sdk_autoscaling::types::LocalStorage, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0069(value: &aws_sdk_autoscaling::types::LocalStorageType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0070(value: &[aws_sdk_autoscaling::types::LocalStorageType], depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0069(item, next_depth)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0071(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0072(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0073(value: &aws_sdk_autoscaling::types::MemoryGiBPerVCpuRequest, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(15870).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.max.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0093(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16598).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.min.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0093(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0074(value: &aws_sdk_autoscaling::types::MemoryMiBRequest, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(15870).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.max.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0094(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16598).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.min.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0094(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0075(value: &aws_sdk_autoscaling::types::Metric, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(7907).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.dimensions.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0079(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(16506).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.metric_name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(17159).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.namespace.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0076(value: &[aws_sdk_autoscaling::types::MetricDataQuery], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0077(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0077(value: &aws_sdk_autoscaling::types::MetricDataQuery, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(10080).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.expression.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(12307).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(14365).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.label.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(16528).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.metric_stat.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0082(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(22729).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.return_data.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0123(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0078(value: &aws_sdk_autoscaling::types::MetricDimension, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(17136).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(29631).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.value.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0079(value: &[aws_sdk_autoscaling::types::MetricDimension], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0078(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0080(value: &i32, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Int(i64::from(*value)))
}

pub(crate) fn convert_shape_0081(value: &f64, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Float(inventory_core::record::Float::new(*value)))
}

