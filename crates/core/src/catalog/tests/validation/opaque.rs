//! Generic CBOR is permitted inside skipped fields even when `ValueRef` cannot
//! represent it. Index creation must not interpret those fields prematurely.

use super::*;
use crate::record::FieldId;

#[derive(Clone, Copy)]
enum Location {
    Service,
    Shape,
    Member,
    NestedWire,
}

fn opaque_values() -> Vec<Vec<u8>> {
    vec![
        vec![0xd8, 0x2a, 0xf6],                                     // unknown tag
        vec![0xc1, 0xf6],                   // unsupported timestamp representation
        vec![0xf9, 0x3c, 0x00],             // f16
        vec![0xfa, 0x3f, 0x80, 0x00, 0x00], // f32
        vec![0xf7],                         // undefined
        vec![0xf0],                         // unsupported simple value
        vec![0x1b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff], // beyond i64
        vec![0x3b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff], // below i64
        vec![0x9f, 0x01, 0xff],             // indefinite array
        vec![0x5f, 0x41, 0x7f, 0xff],       // indefinite bytes
        vec![0x7f, 0x61, 0x78, 0xff],       // indefinite text
        vec![0xbf, 0x61, 0x78, 0x01, 0xff], // indefinite map
        vec![0xd8, 0x2a, 0xa1, 0xf6, 0x01], // opaque tagged map with a generic key
    ]
}

fn mark(value: &mut Value, key: Key) -> TestResult {
    let Value::Map(fields) = value else {
        return Err("test expected a map".into());
    };
    fields.insert(key, Value::Null);
    Ok(())
}

fn marked(location: Location, key: Key) -> Result<Value, Box<dyn std::error::Error>> {
    let mut service = service()?;
    if matches!(location, Location::Service) {
        mark(&mut service, key)?;
        return Ok(service);
    }
    let mut shape = shape()?;
    match location {
        Location::Shape => mark(&mut shape, key)?,
        Location::Member => {
            let mut member = map([
                (CatalogKey::MemberId, Value::Int(1)),
                (CatalogKey::MemberTarget, Value::Int(-3)),
                (CatalogKey::MemberRequired, Value::Bool(false)),
            ])?;
            mark(&mut member, key)?;
            set(&mut shape, CatalogKey::Members, Value::List(vec![member]))?;
        }
        Location::NestedWire => {
            let mut wire = map([])?;
            mark(&mut wire, key)?;
            shape = map([
                (CatalogKey::Name, Value::Text("List".into())),
                (CatalogKey::Kind, Value::Int(16)),
                (CatalogKey::Element, Value::Int(-3)),
                (CatalogKey::ElementWire, wire),
            ])?;
        }
        Location::Service => return Err("service location already handled".into()),
    }
    service_with_shapes(vec![shape])
}

fn inject(location: Location, key: Key, raw: &[u8]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut encoder = minicbor::Encoder::new(Vec::new());
    match &key {
        Key::Field(id) => {
            encoder.u32(id.value())?;
        }
        Key::Name(name) => {
            encoder.str(name)?;
        }
    }
    encoder.null()?;
    let pattern = encoder.into_writer();
    let mut bytes = Record::encode(&marked(location, key)?)?.into_bytes();
    let positions = bytes
        .windows(pattern.len())
        .enumerate()
        .filter_map(|(index, candidate)| (candidate == pattern.as_slice()).then_some(index))
        .collect::<Vec<_>>();
    let [start] = positions.as_slice() else {
        return Err("test marker must occur exactly once".into());
    };
    let offset = start
        .checked_add(pattern.len())
        .and_then(|end| end.checked_sub(1))
        .ok_or("marker overflow")?;
    let end = offset.checked_add(1).ok_or("marker overflow")?;
    bytes.splice(offset..end, raw.iter().copied());
    Ok(bytes)
}

#[test]
fn unknown_numeric_and_named_values_remain_opaque_in_every_validation_role() -> TestResult {
    let (names, offsets) = registry()?;
    for location in [
        Location::Service,
        Location::Shape,
        Location::Member,
        Location::NestedWire,
    ] {
        for key in [
            Key::Field(FieldId::new(101)?),
            Key::Field(FieldId::new(u32::MAX)?),
            Key::Name("forward-metadata".into()),
        ] {
            for raw in opaque_values() {
                let bytes = inject(location, key.clone(), &raw)?;
                Service::open_scanned(&bytes, &names, &offsets)?;
                same(&bytes)?;
                Service::open(&bytes, &names, &offsets)?;
            }
        }
    }
    Ok(())
}

#[test]
fn conditionally_ignored_known_fields_remain_opaque() -> TestResult {
    let (names, offsets) = registry()?;
    for (location, key) in [
        (Location::Service, CatalogKey::NoErrorWrapping),
        (Location::Service, CatalogKey::JsonName),
        (Location::Shape, CatalogKey::ShapeXmlPrefix),
        (Location::Shape, CatalogKey::ErrorRetryable),
        (Location::Shape, CatalogKey::ErrorThrottling),
        (Location::Shape, CatalogKey::DefaultValue),
        (Location::Member, CatalogKey::MemberXmlPrefix),
        (Location::NestedWire, CatalogKey::MemberXmlPrefix),
    ] {
        for raw in opaque_values() {
            let bytes = inject(location, Key::Field(key.field()?), &raw)?;
            Service::open_scanned(&bytes, &names, &offsets)?;
            same(&bytes)?;
            Service::open(&bytes, &names, &offsets)?;
        }
    }
    Ok(())
}

#[test]
fn selected_unsupported_values_keep_the_original_error_and_decoder_offset() -> TestResult {
    let (names, offsets) = registry()?;
    for (location, key) in [
        (Location::Service, CatalogKey::SdkId),
        (Location::Shape, CatalogKey::Arn),
        (Location::Member, CatalogKey::JsonName),
        (Location::Member, CatalogKey::DefaultValue),
        (Location::NestedWire, CatalogKey::TimestampFormat),
    ] {
        for raw in opaque_values() {
            let bytes = inject(location, Key::Field(key.field()?), &raw)?;
            assert!(Service::open_scanned(&bytes, &names, &offsets).is_err());
            same(&bytes)?;
        }
    }
    Ok(())
}

#[test]
fn positional_index_preserves_the_inclusive_structural_depth_bound() -> TestResult {
    let (names, offsets) = registry()?;
    for (location, allowed_lists) in [
        (Location::Service, 31),
        (Location::Shape, 29),
        (Location::Member, 27),
        (Location::NestedWire, 28),
    ] {
        let key = Key::Field(FieldId::new(101)?);
        let mut at_limit = vec![0x81; allowed_lists];
        at_limit.push(0xf6);
        let bytes = inject(location, key.clone(), &at_limit)?;
        Service::open_scanned(&bytes, &names, &offsets)?;
        same(&bytes)?;
        at_limit.insert(0, 0x81);
        let bytes = inject(location, key, &at_limit)?;
        assert!(matches!(
            Service::open(&bytes, &names, &offsets),
            Err(CatalogError::Record(RecordError::DepthLimit))
        ));
        same(&bytes)?;
    }
    Ok(())
}

#[test]
fn reachable_map_key_and_trailing_structure_errors_still_precede_indexing() -> TestResult {
    let (names, offsets) = registry()?;
    let bad_values = [
        vec![0xa2, 0x01, 0x01, 0x01, 0x02], // duplicate numeric keys
        vec![0xa2, 0x02, 0x01, 0x01, 0x02], // descending numeric keys
        vec![0xa1, 0x00, 0xf6],             // zero field ID
        vec![0xa1, 0xf6, 0x01],             // invalid reachable key type
        vec![0xd8, 0x2a, 0xff],             // tagged unmatched break
        vec![0x9f, 0x01],                   // unterminated indefinite array
    ];
    for location in [
        Location::Service,
        Location::Shape,
        Location::Member,
        Location::NestedWire,
    ] {
        for raw in &bad_values {
            let bytes = inject(location, Key::Field(FieldId::new(101)?), raw)?;
            assert!(matches!(
                Service::open(&bytes, &names, &offsets),
                Err(CatalogError::Record(_))
            ));
            same(&bytes)?;
        }
    }
    Ok(())
}
