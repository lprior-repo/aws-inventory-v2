use super::*;

fn replacements() -> Result<Vec<Value>, RecordError> {
    Ok(vec![
        Value::Null,
        Value::Bool(false),
        Value::Bool(true),
        Value::Int(-1),
        Value::Int(0),
        Value::Int(1),
        Value::Int(i64::MIN),
        Value::Int(i64::MAX),
        Value::Text("value".into()),
        Value::Text("date-time".into()),
        Value::Bytes(vec![0, 0, 0, 1]),
        Value::List(vec![]),
        Value::List(vec![Value::Text("item".into())]),
        Value::List(vec![Value::Int(1)]),
        map([])?,
        map([(CatalogKey::XmlUri, Value::Text("urn:example".into()))])?,
    ])
}

#[test]
fn every_catalog_field_type_mutation_keeps_service_shape_member_and_wire_errors() -> TestResult {
    for key in ALL_KEYS {
        for replacement in replacements()? {
            let mut service = service()?;
            set(&mut service, *key, replacement.clone())?;
            same_value(&service)?;
            let mut candidate_shape = shape()?;
            set(&mut candidate_shape, *key, replacement.clone())?;
            same_value(&service_with_shapes(vec![candidate_shape])?)?;
            let mut member = map([
                (CatalogKey::MemberId, Value::Int(1)),
                (CatalogKey::MemberTarget, Value::Int(-3)),
                (CatalogKey::MemberRequired, Value::Bool(false)),
            ])?;
            set(&mut member, *key, replacement.clone())?;
            let mut resolved_candidate_shape = shape()?;
            set(
                &mut resolved_candidate_shape,
                CatalogKey::Members,
                Value::List(vec![member]),
            )?;
            same_value(&service_with_shapes(vec![resolved_candidate_shape])?)?;
            let mut wire = map([])?;
            set(&mut wire, *key, replacement)?;
            let list = map([
                (CatalogKey::Name, Value::Text("List".into())),
                (CatalogKey::Kind, Value::Int(16)),
                (CatalogKey::Element, Value::Int(-3)),
                (CatalogKey::ElementWire, wire),
            ])?;
            same_value(&service_with_shapes(vec![list])?)?;
        }
    }
    Ok(())
}

#[test]
fn every_field_deletion_preserves_required_and_ignored_field_behavior() -> TestResult {
    let value = generated::populated(8, true)?;
    for key in ALL_KEYS {
        let mut changed = value.clone();
        let Value::Map(fields) = &mut changed else {
            return Err("test expected service map".into());
        };
        fields.remove(&Key::Field(key.field()?));
        same_value(&changed)?;
    }
    Ok(())
}

#[test]
fn every_truncation_and_selected_byte_corruptions_return_the_same_error() -> TestResult {
    let bytes = Record::encode(&generated::populated(3, true)?)?.into_bytes();
    for end in 0..bytes.len() {
        same(bytes.get(..end).ok_or("invalid truncation")?)?;
    }
    for index in 0..bytes.len() {
        for mask in [1, 0x80, 0xff] {
            let mut changed = bytes.clone();
            let value = changed.get_mut(index).ok_or("invalid mutation position")?;
            *value ^= mask;
            same(&changed)?;
        }
    }
    Ok(())
}

#[test]
fn shape_offsets_cannot_skip_duplicate_reorder_or_hide_shape_payloads() -> TestResult {
    let value = generated::populated(2, false)?;
    let Value::Map(fields) = &value else {
        return Err("test expected service map".into());
    };
    let Some(Value::Bytes(offsets)) = fields.get(&Key::Field(CatalogKey::ShapeOffsets.field()?))
    else {
        return Err("missing fixture offsets".into());
    };
    for index in 0..offsets.len() {
        for replacement in [0, 1, 127, 255] {
            let mut changed = offsets.clone();
            *changed.get_mut(index).ok_or("invalid offset position")? = replacement;
            let mut service = value.clone();
            set(
                &mut service,
                CatalogKey::ShapeOffsets,
                Value::Bytes(changed),
            )?;
            same_value(&service)?;
        }
    }
    for end in 0..offsets.len() {
        let mut service = value.clone();
        set(
            &mut service,
            CatalogKey::ShapeOffsets,
            Value::Bytes(offsets.get(..end).ok_or("offset prefix")?.to_vec()),
        )?;
        same_value(&service)?;
    }
    Ok(())
}

#[test]
fn absent_namespace_or_error_identity_keeps_uninterpreted_fields_ignored() -> TestResult {
    let mut candidate_shape = shape()?;
    for key in [
        CatalogKey::ShapeXmlPrefix,
        CatalogKey::ErrorRetryable,
        CatalogKey::ErrorThrottling,
    ] {
        set(&mut candidate_shape, key, Value::Int(123))?;
    }
    let value = service_with_shapes(vec![candidate_shape])?;
    same_value(&value)?;
    let record = Record::encode(&value)?;
    let (names, offsets) = registry()?;
    Service::open(record.as_bytes(), &names, &offsets)?;
    let mut inner_value = value;
    set(
        &mut inner_value,
        CatalogKey::NoErrorWrapping,
        Value::Int(123),
    )?;
    same_value(&inner_value)?;
    Ok(())
}

#[test]
fn member_order_and_shape_target_bounds_keep_exact_failure_order() -> TestResult {
    for ids in [[1, 1], [2, 1], [1, 9], [0, 1]] {
        for target in [i64::MIN, -15, -14, -1, 0, 1, i64::MAX] {
            let members = ids
                .into_iter()
                .map(|id| {
                    map([
                        (CatalogKey::MemberId, Value::Int(id)),
                        (CatalogKey::MemberTarget, Value::Int(target)),
                        (CatalogKey::MemberRequired, Value::Bool(false)),
                        (CatalogKey::ClientOptional, Value::Int(7)),
                    ])
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut candidate_shape = shape()?;
            set(
                &mut candidate_shape,
                CatalogKey::Members,
                Value::List(members),
            )?;
            same_value(&service_with_shapes(vec![candidate_shape])?)?;
        }
    }
    Ok(())
}
