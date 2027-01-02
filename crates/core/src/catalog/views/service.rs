#[cfg(test)]
mod scanned;

use super::{Operation, Service, XmlNamespace, fields::Fields, texts, wire};
use crate::catalog::{CatalogError, CatalogKey, map_value};
use crate::record::ValueRef;

pub struct ServiceWire<'a> {
    pub shape_id: &'a str,
    pub version: &'a str,
    pub sdk_id: Option<&'a str>,
    pub endpoint_prefix: Option<&'a str>,
    pub signing_name: Option<&'a str>,
    pub xml_namespace: Option<XmlNamespace<'a>>,
    pub aws_query_compatible: bool,
    pub no_error_wrapping: bool,
}

impl<'a> Service<'a> {
    pub fn wire_metadata(self, protocol: &str) -> Result<ServiceWire<'a>, CatalogError> {
        let fields = Fields::new(self.map)?;
        Ok(ServiceWire {
            shape_id: fields.text(CatalogKey::ServiceShape)?,
            version: fields.text(CatalogKey::ApiVersion)?,
            sdk_id: fields.optional_text(CatalogKey::SdkId)?,
            endpoint_prefix: fields.optional_text(CatalogKey::EndpointPrefix)?,
            signing_name: fields.optional_text(CatalogKey::Sigv4Name)?,
            xml_namespace: wire::service_namespace(fields.get(CatalogKey::XmlNamespace)?)?,
            aws_query_compatible: fields.flag(CatalogKey::AwsQueryCompatible)?,
            no_error_wrapping: no_error_wrapping(
                fields.get(CatalogKey::NoErrorWrapping)?,
                protocol,
            )?,
        })
    }
}

pub(super) fn no_error_wrapping(
    value: Option<ValueRef<'_>>,
    protocol: &str,
) -> Result<bool, CatalogError> {
    let values = match value {
        None => return Ok(false),
        Some(ValueRef::List(values)) => values,
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => return Err(CatalogError::Field(CatalogKey::NoErrorWrapping)),
    };
    texts(values)?.try_fold(false, |found, resolved_value| {
        Ok(resolved_value? == protocol || found)
    })
}

pub(in crate::catalog::views) fn validate<'a>(
    fields: &Fields<'a>,
    shape_count: usize,
    mut visit: impl FnMut(&'a str, Operation<'a>),
) -> Result<&'a str, CatalogError> {
    let name = fields.text(CatalogKey::Name)?;
    for key in [CatalogKey::ServiceShape, CatalogKey::ApiVersion] {
        fields.text(key)?;
    }
    for key in [
        CatalogKey::SdkId,
        CatalogKey::EndpointPrefix,
        CatalogKey::ArnNamespace,
        CatalogKey::Sigv4Name,
    ] {
        fields.optional_text(key)?;
    }
    texts(fields.list(CatalogKey::Protocols)?)?.try_for_each(|item| item.map(|_| ()))?;
    texts(fields.list(CatalogKey::Resources)?)?.try_for_each(|item| item.map(|_| ()))?;
    wire::validation::service(fields)?;
    fields.flag(CatalogKey::AwsQueryCompatible)?;
    fields
        .list(CatalogKey::Operations)?
        .try_iter()?
        .try_for_each(|item| {
            let operation = Operation::new(map_value(&item?)?, shape_count);
            visit(operation.validate()?, operation);
            Ok::<_, CatalogError>(())
        })?;
    Ok(name)
}
