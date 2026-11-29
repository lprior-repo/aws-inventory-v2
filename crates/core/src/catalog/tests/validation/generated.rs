use super::*;

pub(super) fn populated(
    member_count: usize,
    flags: bool,
) -> Result<Value, Box<dyn std::error::Error>> {
    let mut scalar = map([
        (CatalogKey::Name, Value::Text("Text".into())),
        (CatalogKey::Kind, Value::Int(2)),
        (CatalogKey::EnumValues, Value::Null),
        (CatalogKey::ValueConstraints, Value::Null),
    ])?;
    set(&mut scalar, CatalogKey::Sensitive, Value::Bool(flags))?;
    let structure = structure(member_count, flags)?;
    let list = map([
        (CatalogKey::Name, Value::Text("Texts".into())),
        (CatalogKey::Kind, Value::Int(16)),
        (CatalogKey::Element, Value::Int(0)),
        (CatalogKey::ElementWire, nested_wire(flags)?),
    ])?;
    let dictionary = map([
        (CatalogKey::Name, Value::Text("ByName".into())),
        (CatalogKey::Kind, Value::Int(17)),
        (CatalogKey::MapKey, Value::Int(0)),
        (CatalogKey::MapValue, Value::Int(1)),
        (CatalogKey::MapKeyWire, nested_wire(flags)?),
        (CatalogKey::MapValueWire, nested_wire(!flags)?),
    ])?;
    let mut service = service_with_shapes(vec![scalar, structure, list, dictionary])?;
    for key in [
        CatalogKey::SdkId,
        CatalogKey::EndpointPrefix,
        CatalogKey::ArnNamespace,
        CatalogKey::Sigv4Name,
    ] {
        set(&mut service, key, Value::Text("example".into()))?;
    }
    set(
        &mut service,
        CatalogKey::AwsQueryCompatible,
        Value::Bool(flags),
    )?;
    set(
        &mut service,
        CatalogKey::XmlNamespace,
        map([
            (CatalogKey::XmlUri, Value::Text("urn:example".into())),
            (CatalogKey::XmlPrefix, Value::Text("ex".into())),
        ])?,
    )?;
    Ok(service)
}

fn structure(member_count: usize, flag: bool) -> Result<Value, Box<dyn std::error::Error>> {
    let mut members = Vec::new();
    for index in 1..=member_count {
        let mut member = nested_wire(flag)?;
        set(
            &mut member,
            CatalogKey::MemberId,
            Value::Int(i64::try_from(index)?),
        )?;
        set(&mut member, CatalogKey::MemberTarget, Value::Int(0))?;
        set(&mut member, CatalogKey::MemberRequired, Value::Bool(flag))?;
        members.push(member);
    }
    Ok(map([
        (CatalogKey::Name, Value::Text("Input".into())),
        (CatalogKey::Kind, Value::Int(14)),
        (CatalogKey::Members, Value::List(members)),
        (CatalogKey::ErrorKind, Value::Text("client".into())),
        (CatalogKey::HttpError, Value::Int(400)),
        (CatalogKey::AwsQueryStatus, Value::Int(401)),
        (CatalogKey::AwsQueryError, Value::Text("Invalid".into())),
        (CatalogKey::ErrorRetryable, Value::Bool(flag)),
        (CatalogKey::ErrorThrottling, Value::Bool(flag)),
        (
            CatalogKey::ShapeXmlNamespace,
            Value::Text("urn:example".into()),
        ),
        (CatalogKey::ShapeXmlPrefix, Value::Text("shape".into())),
    ])?)
}

fn nested_wire(flag: bool) -> Result<Value, RecordError> {
    map([
        (CatalogKey::JsonName, Value::Text("json".into())),
        (CatalogKey::MemberXmlName, Value::Text("xml".into())),
        (CatalogKey::Ec2QueryName, Value::Text("Query".into())),
        (CatalogKey::MemberXmlUri, Value::Text("urn:member".into())),
        (CatalogKey::MemberXmlPrefix, Value::Text("member".into())),
        (CatalogKey::TimestampFormat, Value::Text("date-time".into())),
        (CatalogKey::MediaType, Value::Text("text/plain".into())),
        (CatalogKey::HttpQuery, Value::Text("query".into())),
        (CatalogKey::XmlFlattened, Value::Bool(flag)),
        (CatalogKey::XmlAttribute, Value::Bool(flag)),
        (CatalogKey::Sparse, Value::Bool(flag)),
        (CatalogKey::Streaming, Value::Bool(flag)),
        (CatalogKey::Sensitive, Value::Bool(flag)),
        (CatalogKey::IdempotencyToken, Value::Bool(flag)),
        (CatalogKey::MemberHostLabel, Value::Bool(flag)),
        (CatalogKey::ClientOptional, Value::Bool(flag)),
        (CatalogKey::DefaultValue, Value::Null),
        (CatalogKey::ValueConstraints, Value::Null),
    ])
}

#[test]
fn valid_shapes_members_and_nested_wire_traits_match_the_scanner() -> TestResult {
    for count in 0..=8 {
        for flag in [false, true] {
            let value = populated(count, flag)?;
            same_value(&value)?;
            let encoded = Record::encode(&value)?;
            let (names, offsets) = registry()?;
            Service::open(encoded.as_bytes(), &names, &offsets)?;
        }
    }
    Ok(())
}
