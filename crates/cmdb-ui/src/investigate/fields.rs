use inventory_core::catalog::Catalog;
use inventory_core::record::FieldId;
use std::borrow::Cow;
use std::sync::Arc;

#[derive(Debug)]
pub struct FieldCatalogError(String);

impl std::fmt::Display for FieldCatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for FieldCatalogError {}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct FieldNames {
    text: String,
    ends: Vec<u32>,
}

impl FieldNames {
    pub fn from_catalog(bytes: &[u8]) -> Result<Self, FieldCatalogError> {
        let catalog =
            Catalog::borrow(bytes).map_err(|error| FieldCatalogError(error.to_string()))?;
        let names = (1..=u32::MAX)
            .map_while(|id| FieldId::new(id).ok())
            .map_while(|id| catalog.field_name(id).ok());
        Self::from_names(names)
            .ok_or_else(|| FieldCatalogError("field registry exceeds 4 GiB".to_owned()))
    }

    pub fn from_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<Self> {
        let mut table = Self::default();
        for name in names {
            table.text.push_str(name);
            table.ends.push(u32::try_from(table.text.len()).ok()?);
        }
        Some(table)
    }

    pub fn get(&self, id: FieldId) -> Option<&str> {
        let index = usize::try_from(id.value()).ok()?.checked_sub(1)?;
        let end = usize::try_from(*self.ends.get(index)?).ok()?;
        let start = match index.checked_sub(1) {
            Some(previous) => usize::try_from(*self.ends.get(previous)?).ok()?,
            None => 0,
        };
        self.text.get(start..end)
    }
}

#[derive(Clone, Debug)]
pub enum FieldLabels {
    Resolved(Arc<FieldNames>),
    Unavailable(Arc<str>),
}

impl FieldLabels {
    pub fn label(&self, id: FieldId) -> Cow<'_, str> {
        match self {
            Self::Resolved(names) => names
                .get(id)
                .map_or_else(|| Cow::Owned(fallback(id)), Cow::Borrowed),
            Self::Unavailable(_) => Cow::Owned(fallback(id)),
        }
    }

    pub fn unavailable_reason(&self) -> Option<&str> {
        match self {
            Self::Resolved(_) => None,
            Self::Unavailable(reason) => Some(reason),
        }
    }
}

fn fallback(id: FieldId) -> String {
    format!("Field {}", id.value())
}

#[cfg(test)]
mod tests {
    use super::{FieldLabels, FieldNames};
    use inventory_core::record::FieldId;
    use std::sync::Arc;

    fn id(value: u32) -> Option<FieldId> {
        FieldId::new(value).ok()
    }

    fn label(labels: &FieldLabels, value: u32) -> Option<String> {
        id(value).map(|field| labels.label(field).into_owned())
    }

    #[test]
    fn field_ids_resolve_to_catalog_names_and_fall_back_without_a_catalog() {
        let names = FieldNames::from_names(["apiKeyVersion", "features", "burstLimit"]);
        assert!(names.is_some());
        let Some(present_names) = names.map(Arc::new) else {
            return;
        };
        let resolved = FieldLabels::Resolved(present_names);
        assert_eq!(label(&resolved, 1).as_deref(), Some("apiKeyVersion"));
        assert_eq!(label(&resolved, 2).as_deref(), Some("features"));
        assert_eq!(label(&resolved, 3).as_deref(), Some("burstLimit"));
        assert_eq!(label(&resolved, 4).as_deref(), Some("Field 4"));
        assert_eq!(resolved.unavailable_reason(), None);

        let missing = FieldLabels::Unavailable(Arc::from("no reviewed catalog"));
        assert_eq!(label(&missing, 2).as_deref(), Some("Field 2"));
        assert_eq!(missing.unavailable_reason(), Some("no reviewed catalog"));
    }

    #[test]
    fn malformed_catalog_bytes_are_reported_not_resolved() {
        assert!(FieldNames::from_catalog(&[]).is_err());
        assert!(FieldNames::from_catalog(b"not a catalog").is_err());
    }
}
