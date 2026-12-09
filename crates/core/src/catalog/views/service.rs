#[cfg(test)]
mod scanned;

use super::{Operation, fields::Fields, texts, wire};
use crate::catalog::{CatalogError, CatalogKey, map_value};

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
        .iter()?
        .try_for_each(|item| {
            let operation = Operation::new(map_value(item?)?, shape_count);
            visit(operation.validate()?, operation);
            Ok::<_, CatalogError>(())
        })?;
    Ok(name)
}
