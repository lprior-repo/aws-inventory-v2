pub(crate) fn convert_shape_0000(value: &[aws_sdk_iotsitewise::types::AccessPolicySummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0001(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0001(value: &aws_sdk_iotsitewise::types::AccessPolicySummary, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(34570).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.creation_date.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38169).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.identity.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0067(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(39754).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.last_update_date.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(42426).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.permission;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0077(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(44246).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.resource.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0093(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0002(value: &[aws_sdk_iotsitewise::types::ApplicationSummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0004(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0003(value: &aws_sdk_iotsitewise::types::ApplicationStatus, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0004(value: &aws_sdk_iotsitewise::types::ApplicationSummary, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(31832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(34552).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.created_at;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(46358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.status;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0003(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(49022).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.workspace_name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0005(value: &[aws_sdk_iotsitewise::types::AssetHierarchy], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0006(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0006(value: &aws_sdk_iotsitewise::types::AssetHierarchy, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(36992).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.external_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0007(value: &[aws_sdk_iotsitewise::types::AssetModelCompositeModelPathSegment], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0008(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0008(value: &aws_sdk_iotsitewise::types::AssetModelCompositeModelPathSegment, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0009(value: &[aws_sdk_iotsitewise::types::AssetModelCompositeModelSummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0010(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0010(value: &aws_sdk_iotsitewise::types::AssetModelCompositeModelSummary, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.description.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(36992).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.external_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(42275).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.path.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0007(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(48037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.r#type;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0011(value: &[aws_sdk_iotsitewise::types::AssetModelPropertyPathSegment], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0012(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0012(value: &aws_sdk_iotsitewise::types::AssetModelPropertyPathSegment, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0013(value: &[aws_sdk_iotsitewise::types::AssetModelPropertySummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0014(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0014(value: &aws_sdk_iotsitewise::types::AssetModelPropertySummary, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(31954).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.asset_model_composite_model_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(35015).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.data_type;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0089(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(35017).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.data_type_spec.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(36992).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.external_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38919).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.interface_summaries.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0068(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(42275).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.path.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0011(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(48037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.r#type.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0092(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(48094).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.unit.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0015(value: &aws_sdk_iotsitewise::types::AssetModelState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0016(value: &aws_sdk_iotsitewise::types::AssetModelStatus, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(36484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.error.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0052(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(46304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.state;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0015(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0017(value: &[aws_sdk_iotsitewise::types::AssetModelSummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0018(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0018(value: &aws_sdk_iotsitewise::types::AssetModelSummary, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(31832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(31975).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.asset_model_type.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0019(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(34570).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.creation_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.description;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(36992).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.external_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(39754).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.last_update_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(46358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.status.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0016(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(48580).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.version.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0019(value: &aws_sdk_iotsitewise::types::AssetModelType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0020(value: &[aws_sdk_iotsitewise::types::AssetPropertyPathSegment], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0021(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0021(value: &aws_sdk_iotsitewise::types::AssetPropertyPathSegment, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.name.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0022(value: &[aws_sdk_iotsitewise::types::AssetPropertySummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0023(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0023(value: &aws_sdk_iotsitewise::types::AssetPropertySummary, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(31373).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.alias.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(31928).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.asset_composite_model_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(36992).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.external_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(41454).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.notification.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0090(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(42275).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.path.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0020(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(48094).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.unit.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0024(value: &aws_sdk_iotsitewise::types::AssetState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0025(value: &aws_sdk_iotsitewise::types::AssetStatus, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(36484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.error.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0052(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(46304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.state;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0024(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0026(value: &[aws_sdk_iotsitewise::types::AssetSummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0027(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0027(value: &aws_sdk_iotsitewise::types::AssetSummary, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(31832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(31966).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.asset_model_id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(34570).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.creation_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.description.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(36992).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.external_id.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(37973).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.hierarchies;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0005(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(39754).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.last_update_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(46358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.status.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0025(member, next_depth, exclusions, excluded_fields)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0028(value: &aws_sdk_iotsitewise::types::Attribute, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let field_id = inventory_core::record::FieldId::new(35269).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.default_value.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0029(value: &aws_sdk_iotsitewise::types::CapabilitySyncStatus, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0030(value: &aws_sdk_iotsitewise::types::ComputationModelState, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0031(value: &aws_sdk_iotsitewise::types::ComputationModelStatus, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(36484).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.error.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_001::convert_shape_0052(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(46304).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.state;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0030(member, next_depth)?)));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0032(value: &[aws_sdk_iotsitewise::types::ComputationModelSummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_000::convert_shape_0033(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

pub(crate) fn convert_shape_0033(value: &aws_sdk_iotsitewise::types::ComputationModelSummary, depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let mut fields = std::collections::BTreeMap::new();
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    let field_id = inventory_core::record::FieldId::new(31832).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.arn;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(34570).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.creation_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(35469).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.description.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(38128).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.id;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(39754).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.last_update_date;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_002::convert_shape_0103(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(41185).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.name;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    let field_id = inventory_core::record::FieldId::new(46358).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if let Some(member) = value.status.as_ref().filter(|_| !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value())) {
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0031(member, next_depth, exclusions, excluded_fields)?)));
    }
    let field_id = inventory_core::record::FieldId::new(48037).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.r#type;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), super::output_shapes_000::convert_shape_0034(member, next_depth)?)));
    }
    let field_id = inventory_core::record::FieldId::new(48580).map_err(inventory_sdk_runtime::SdkServiceError::from_record_error)?;
    if !exclusions.contains(field_id) && !excluded_fields.contains(&field_id.value()) {
        let member = &value.version;
        fields.extend(std::iter::once((inventory_core::record::Key::Field(field_id), inventory_core::record::Value::Text(member.to_owned()))));
    }
    Ok(inventory_core::record::Value::Map(fields))
}

pub(crate) fn convert_shape_0034(value: &aws_sdk_iotsitewise::types::ComputationModelType, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0035(value: &aws_sdk_iotsitewise::types::ComputeLocation, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0036(value: &aws_sdk_iotsitewise::types::CoreDeviceOperatingSystem, depth: usize) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    Ok(inventory_core::record::Value::Text(value.as_str().to_owned()))
}

pub(crate) fn convert_shape_0037(value: &[aws_sdk_iotsitewise::types::DashboardSummary], depth: usize, exclusions: &inventory_core::record::MemberExclusions, excluded_fields: &[u32]) -> Result<inventory_core::record::Value, inventory_sdk_runtime::SdkServiceError> {
    if depth > inventory_core::record::MAX_DEPTH {
        return Err(inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting exceeds record depth limit"));
    }
    let next_depth = depth.checked_add(1).ok_or_else(|| inventory_sdk_runtime::SdkServiceError::invalid_input("output nesting depth overflow"))?;
    Ok(inventory_core::record::Value::List(value.iter().map(|item| super::output_shapes_001::convert_shape_0038(item, next_depth, exclusions, excluded_fields)).collect::<Result<Vec<_>, _>>()?))
}

