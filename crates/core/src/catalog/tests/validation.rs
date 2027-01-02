#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

mod generated;
mod mutations;
mod opaque;
mod properties;

use super::*;

fn registry() -> Result<(Vec<u8>, Vec<u8>), Box<dyn std::error::Error>> {
    let (Value::Bytes(names), Value::Bytes(offsets)) = field_registry_values() else {
        return Err("invalid test field registry".into());
    };
    Ok((names, offsets))
}

fn same(bytes: &[u8]) -> TestResult {
    let (names, offsets) = registry()?;
    same_registry(bytes, &names, &offsets)
}

fn same_registry(bytes: &[u8], names: &[u8], offsets: &[u8]) -> TestResult {
    let indexed = Service::open(bytes, names, offsets);
    let scanned = Service::open_scanned(bytes, names, offsets);
    let result = |value: Result<Service<'_>, CatalogError>| {
        value
            .and_then(|service| Ok((service.name()?.to_owned(), service.shape_count())))
            .map_err(|error| error.to_string())
    };
    assert_eq!(result(indexed), result(scanned));
    Ok(())
}

fn same_value(value: &Value) -> TestResult {
    same(Record::encode(value)?.as_bytes())
}

fn set(value: &mut Value, key: CatalogKey, replacement: Value) -> TestResult {
    let Value::Map(fields) = value else {
        return Err("test expected a map".into());
    };
    fields.insert(Key::Field(key.field()?), replacement);
    Ok(())
}

fn service_with_shapes(shapes: Vec<Value>) -> Result<Value, Box<dyn std::error::Error>> {
    let mut value = service()?;
    set(
        &mut value,
        CatalogKey::ShapeOffsets,
        shape_offsets(&shapes)?,
    )?;
    set(&mut value, CatalogKey::Shapes, Value::List(shapes))?;
    Ok(value)
}

#[test]
fn hot_borrowed_views_keep_their_original_size() {
    let word = std::mem::size_of::<usize>();
    assert_eq!(std::mem::size_of::<Service<'_>>(), word * 11);
    assert_eq!(std::mem::size_of::<Shape<'_>>(), word * 7);
    assert_eq!(std::mem::size_of::<Operation<'_>>(), word * 3);
    assert_eq!(std::mem::size_of::<WireTraits<'_>>(), word * 3);
}

#[test]
#[ignore = "requires the generated pinned catalog; compares every service with the scanned oracle"]
fn full_pinned_catalog_matches_the_scanned_validator() -> TestResult {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    let bytes = std::fs::read(path)?;
    let catalog = Catalog::borrow(&bytes)?;
    for raw in catalog.services.try_iter()? {
        let ValueRef::Bytes(bytes_raw) = raw? else {
            return Err("catalog service is not bytes".into());
        };
        same_registry(bytes_raw, catalog.field_names, catalog.field_offsets)?;
    }
    Ok(())
}

#[test]
fn public_catalog_keys_keep_their_wire_field_ids() -> TestResult {
    assert_eq!(ALL_KEYS.len(), 100);
    for (&key, id) in ALL_KEYS.iter().zip(1_u32..=100) {
        assert_eq!(key.field()?, crate::record::FieldId::new(id)?, "{key:?}");
    }
    Ok(())
}

pub(in crate::catalog) const ALL_KEYS: &[CatalogKey] = &[
    CatalogKey::Format,
    CatalogKey::ModelsCommit,
    CatalogKey::Services,
    CatalogKey::Name,
    CatalogKey::Protocols,
    CatalogKey::Operations,
    CatalogKey::Shapes,
    CatalogKey::Resources,
    CatalogKey::Kind,
    CatalogKey::Members,
    CatalogKey::Element,
    CatalogKey::MapKey,
    CatalogKey::MapValue,
    CatalogKey::Arn,
    CatalogKey::Flags,
    CatalogKey::Input,
    CatalogKey::Output,
    CatalogKey::ServiceShape,
    CatalogKey::SdkId,
    CatalogKey::EndpointPrefix,
    CatalogKey::ArnNamespace,
    CatalogKey::Sigv4Name,
    CatalogKey::ApiVersion,
    CatalogKey::Json10Payload,
    CatalogKey::Json11Payload,
    CatalogKey::CborPayload,
    CatalogKey::XmlNamespace,
    CatalogKey::PaginatedDefaults,
    CatalogKey::HttpMethod,
    CatalogKey::HttpUri,
    CatalogKey::HttpSuccess,
    CatalogKey::HostPrefix,
    CatalogKey::PaginatedInput,
    CatalogKey::PaginatedOutput,
    CatalogKey::PaginatedResult,
    CatalogKey::PaginatedLimit,
    CatalogKey::PaginatedPageSize,
    CatalogKey::Errors,
    CatalogKey::HttpChecksum,
    CatalogKey::JsonName,
    CatalogKey::MemberXmlName,
    CatalogKey::Ec2QueryName,
    CatalogKey::HttpLabel,
    CatalogKey::HttpQuery,
    CatalogKey::HttpQueryParams,
    CatalogKey::HttpHeader,
    CatalogKey::HttpPrefixHeaders,
    CatalogKey::HttpPayload,
    CatalogKey::HttpResponseCode,
    CatalogKey::MemberHostLabel,
    CatalogKey::XmlFlattened,
    CatalogKey::XmlAttribute,
    CatalogKey::MemberXmlNamespace,
    CatalogKey::TimestampFormat,
    CatalogKey::IdempotencyToken,
    CatalogKey::MediaType,
    CatalogKey::Sensitive,
    CatalogKey::ShapeXmlName,
    CatalogKey::ShapeXmlNamespace,
    CatalogKey::ShapeTimestampFormat,
    CatalogKey::ListMemberName,
    CatalogKey::MapKeyName,
    CatalogKey::MapValueName,
    CatalogKey::Sparse,
    CatalogKey::Streaming,
    CatalogKey::HttpError,
    CatalogKey::AwsQueryError,
    CatalogKey::ErrorRetryable,
    CatalogKey::MemberId,
    CatalogKey::MemberTarget,
    CatalogKey::MemberRequired,
    CatalogKey::FieldNames,
    CatalogKey::FieldNameOffsets,
    CatalogKey::XmlPrefix,
    CatalogKey::XmlUri,
    CatalogKey::AwsQueryStatus,
    CatalogKey::ErrorThrottling,
    CatalogKey::MemberXmlUri,
    CatalogKey::MemberXmlPrefix,
    CatalogKey::ShapeXmlPrefix,
    CatalogKey::ServiceVersion,
    CatalogKey::NoErrorWrapping,
    CatalogKey::AwsQueryCompatible,
    CatalogKey::CommonErrors,
    CatalogKey::PaginatorMaxPageSize,
    CatalogKey::ElementWire,
    CatalogKey::MapKeyWire,
    CatalogKey::MapValueWire,
    CatalogKey::ErrorKind,
    CatalogKey::RequestCompression,
    CatalogKey::DefaultValue,
    CatalogKey::ClientOptional,
    CatalogKey::S3UnwrappedXmlOutput,
    CatalogKey::ShapeOffsets,
    CatalogKey::EnumValues,
    CatalogKey::ValueConstraints,
    CatalogKey::References,
    CatalogKey::ArnReference,
    CatalogKey::ResourceOperations,
    CatalogKey::ResourceIdentifiers,
];
