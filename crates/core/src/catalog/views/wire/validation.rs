//! Validation over a temporary field index; public wire accessors still borrow
//! the original map. Keep the role-specific omissions identical to accessors.

use super::{CatalogError, CatalogKey, ValueRef, WireRole};
use crate::catalog::views::{fields::Fields, optional_text};

pub(in crate::catalog::views) fn service(fields: &Fields<'_>) -> Result<(), CatalogError> {
    validate(fields, WireRole::Service)
}

pub(in crate::catalog::views) fn shape(fields: &Fields<'_>) -> Result<(), CatalogError> {
    validate(fields, WireRole::Shape)
}

pub(in crate::catalog::views) fn member(fields: &Fields<'_>) -> Result<(), CatalogError> {
    validate(fields, WireRole::Member)
}

pub(in crate::catalog::views) fn nested(
    fields: &Fields<'_>,
    key: CatalogKey,
) -> Result<(), CatalogError> {
    if let Some(map) = fields.optional_map(key)? {
        member(&Fields::new(map)?)?;
    }
    Ok(())
}

fn validate(fields: &Fields<'_>, role: WireRole) -> Result<(), CatalogError> {
    names(fields, role)?;
    namespace(fields, role)?;
    timestamp(fields, role)?;
    binding(fields)?;
    for key in [
        CatalogKey::XmlFlattened,
        CatalogKey::XmlAttribute,
        CatalogKey::Sparse,
        CatalogKey::Streaming,
        CatalogKey::Sensitive,
        CatalogKey::IdempotencyToken,
    ] {
        fields.flag(key)?;
    }
    if matches!(role, WireRole::Member) {
        // Every canonical value is an accepted default, including null.
        fields.get(CatalogKey::DefaultValue)?;
        fields.flag(CatalogKey::ClientOptional)?;
    }
    fields.flag(CatalogKey::MemberHostLabel)?;
    Ok(())
}

fn names(fields: &Fields<'_>, role: WireRole) -> Result<(), CatalogError> {
    if matches!(role, WireRole::Member) {
        fields.optional_text(CatalogKey::JsonName)?;
    }
    match role {
        WireRole::Shape => fields.optional_text(CatalogKey::ShapeXmlName)?,
        WireRole::Member => fields.optional_text(CatalogKey::MemberXmlName)?,
        WireRole::Service | WireRole::Empty => return Ok(()),
    };
    if matches!(role, WireRole::Member) {
        fields.optional_text(CatalogKey::Ec2QueryName)?;
    }
    fields.optional_text(CatalogKey::MediaType)?;
    Ok(())
}

fn namespace(fields: &Fields<'_>, role: WireRole) -> Result<(), CatalogError> {
    let (uri, prefix) = match role {
        WireRole::Shape => (CatalogKey::ShapeXmlNamespace, CatalogKey::ShapeXmlPrefix),
        WireRole::Member => (CatalogKey::MemberXmlUri, CatalogKey::MemberXmlPrefix),
        WireRole::Service => return service_namespace(fields),
        WireRole::Empty => return Ok(()),
    };
    // The prefix is meaningful only when a URI exists. Do not strengthen the
    // established format by rejecting an otherwise ignored prefix field.
    if fields.optional_text(uri)?.is_some() {
        fields.optional_text(prefix)?;
    }
    Ok(())
}

fn service_namespace(fields: &Fields<'_>) -> Result<(), CatalogError> {
    let Some(namespace) = fields.optional_map(CatalogKey::XmlNamespace)? else {
        return Ok(());
    };
    crate::catalog::text(namespace, CatalogKey::XmlUri)?;
    optional_text(namespace, CatalogKey::XmlPrefix)?;
    Ok(())
}

fn timestamp(fields: &Fields<'_>, role: WireRole) -> Result<(), CatalogError> {
    let key = match role {
        WireRole::Shape => CatalogKey::ShapeTimestampFormat,
        WireRole::Member => CatalogKey::TimestampFormat,
        WireRole::Service | WireRole::Empty => return Ok(()),
    };
    match fields.get(key)? {
        None | Some(ValueRef::Text("date-time" | "http-date" | "epoch-seconds")) => Ok(()),
        _ => Err(CatalogError::Field(key)),
    }
}

fn binding(fields: &Fields<'_>) -> Result<(), CatalogError> {
    let keys = [
        CatalogKey::HttpLabel,
        CatalogKey::HttpQuery,
        CatalogKey::HttpQueryParams,
        CatalogKey::HttpHeader,
        CatalogKey::HttpPrefixHeaders,
        CatalogKey::HttpPayload,
        CatalogKey::HttpResponseCode,
    ];
    if fields.lacks_all(&keys) {
        return Ok(());
    }
    let found = keys
        .into_iter()
        .try_fold(None, |found, key| match (found, fields.get(key)?) {
            (Some(_), Some(_)) => Err(CatalogError::Reference),
            (Some(existing), None) => Ok(Some(existing)),
            (None, Some(value)) => Ok(Some((key, value))),
            (None, None) => Ok(None),
        })?;
    match found {
        None
        | Some((
            CatalogKey::HttpLabel
            | CatalogKey::HttpQueryParams
            | CatalogKey::HttpPayload
            | CatalogKey::HttpResponseCode,
            ValueRef::Bool(true),
        ))
        | Some((
            CatalogKey::HttpQuery | CatalogKey::HttpHeader | CatalogKey::HttpPrefixHeaders,
            ValueRef::Text(_),
        )) => Ok(()),
        _ => Err(CatalogError::Reference),
    }
}
