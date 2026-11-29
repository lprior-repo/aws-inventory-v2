#[cfg(test)]
mod scanned;

use super::{Operation, fields::Fields, texts, wire};
use crate::catalog::{CatalogError, CatalogKey, map_value};

pub(in crate::catalog::views) fn validate(
    fields: &Fields<'_>,
    shape_count: usize,
) -> Result<(), CatalogError> {
    for key in [
        CatalogKey::Name,
        CatalogKey::ServiceShape,
        CatalogKey::ApiVersion,
    ] {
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
        .iter()?
        .try_for_each(|item| Operation::new(map_value(item?)?, shape_count).validate())?;
    Ok(())
}
