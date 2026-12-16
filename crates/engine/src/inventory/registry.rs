use super::{MAX_CATALOG_BYTES, RuntimeCatalog, SchemaRegistry, StoreError, relation_permissions};
use inventory_core::inventory::{KindSchema, ScopeKey};
use std::{collections::BTreeSet, ops::Deref, sync::Arc};

/// A decoded runtime catalog whose plan set is the complete reviewed catalog.
///
/// Only [`CompleteCatalog::from_bytes`] constructs it, so holding one proves the
/// catalog was not narrowed by `select_services`. Only such a catalog may seed
/// a [`SchemaRegistry`], which grants operation permissions for the whole store.
pub struct CompleteCatalog<'a>(RuntimeCatalog<'a>);

impl<'a> CompleteCatalog<'a> {
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, StoreError> {
        if bytes.is_empty() || bytes.len() > MAX_CATALOG_BYTES {
            return Err(StoreError::Invalid("catalog size or kind schema count"));
        }
        Ok(Self(RuntimeCatalog::from_bytes(bytes)?))
    }
}

impl<'a> Deref for CompleteCatalog<'a> {
    type Target = RuntimeCatalog<'a>;

    fn deref(&self) -> &RuntimeCatalog<'a> {
        &self.0
    }
}

impl SchemaRegistry {
    pub fn new(catalog: &[u8], schemas: Vec<Arc<KindSchema>>) -> Result<Self, StoreError> {
        if schemas.is_empty() {
            return Err(StoreError::Invalid("catalog size or kind schema count"));
        }
        let catalog = CompleteCatalog::from_bytes(catalog)?;
        Self::from_runtime(&catalog, schemas)
    }

    /// Builds the registry from the catalog already decoded by the caller,
    /// without decoding the bytes again.
    pub fn from_complete(catalog: &CompleteCatalog<'_>) -> Result<Self, StoreError> {
        Self::from_runtime(catalog, catalog.schemas().to_vec())
    }

    pub(crate) fn from_runtime(
        runtime: &RuntimeCatalog<'_>,
        schemas: Vec<Arc<KindSchema>>,
    ) -> Result<Self, StoreError> {
        if schemas.is_empty() {
            return Err(StoreError::Invalid("catalog size or kind schema count"));
        }
        let operations = operations(runtime);
        let permissions = relation_permissions::Permissions::new(runtime.raw_bytes(), runtime)?;
        let registry = Self::stored(*runtime.source_digest(), schemas, operations, permissions)?;
        if !registry.matches_catalog(runtime) {
            return Err(StoreError::Invalid(
                "kind schemas differ from checked runtime catalog",
            ));
        }
        Ok(registry)
    }

    pub(super) fn stored(
        digest: [u8; 32],
        schemas: Vec<Arc<KindSchema>>,
        operations: BTreeSet<(String, String)>,
        permissions: relation_permissions::Permissions,
    ) -> Result<Self, StoreError> {
        let mut ordered = schemas;
        ordered.sort_unstable_by(|left, right| left.kind().cmp(right.kind()));
        if ordered.is_empty()
            || ordered
                .windows(2)
                .any(|pair| matches!(pair, [left, right] if left.kind() == right.kind()))
        {
            return Err(StoreError::Invalid("missing or duplicate kind schema"));
        }
        Ok(Self {
            schemas: ordered.into(),
            digest,
            operations: Arc::new(operations),
            permissions,
        })
    }

    pub fn schemas(&self) -> &[Arc<KindSchema>] {
        &self.schemas
    }

    pub(super) fn lookup_columns<'a>(
        &self,
        schema: &'a KindSchema,
    ) -> Vec<&'a inventory_core::inventory::Column> {
        let Some(paths) = self.permissions.lookup_paths(schema.kind()) else {
            return Vec::new();
        };
        schema
            .columns()
            .iter()
            .filter(|column| {
                column.scalar() == inventory_core::inventory::ScalarType::Text
                    && paths.contains(column.path())
            })
            .collect()
    }

    pub(super) fn schema(&self, kind: &str) -> Option<&KindSchema> {
        let index = self
            .schemas
            .binary_search_by(|schema| schema.kind().as_str().cmp(kind))
            .ok()?;
        self.schemas.get(index).map(AsRef::as_ref)
    }

    fn matches_catalog(&self, catalog: &RuntimeCatalog<'_>) -> bool {
        // The registry and decoded catalog each enforce unique kinds. Catalog order may differ.
        self.schemas.len() == catalog.schemas().len()
            && catalog
                .schemas()
                .iter()
                .all(|schema| self.schema(schema.kind().as_str()) == Some(schema.as_ref()))
    }

    pub(super) fn reference_target(
        &self,
        account: inventory_core::inventory::AccountId,
        region: inventory_core::inventory::Region,
        kind: inventory_core::inventory::Kind,
        path: Vec<inventory_core::record::FieldId>,
        value: inventory_core::inventory::ResourceId,
    ) -> Result<inventory_core::inventory::ReferenceTarget, StoreError> {
        if path.is_empty() {
            let schema = self.schema(kind.as_str()).ok_or(StoreError::Invalid(
                "reference target kind is absent from schema registry",
            ))?;
            Ok(inventory_core::inventory::ReferenceTarget::root_text(
                account, region, schema, value,
            )?)
        } else {
            Ok(inventory_core::inventory::ReferenceTarget::new(
                account, region, kind, path, value,
            )?)
        }
    }
    pub fn digest(&self) -> &[u8; 32] {
        &self.digest
    }
    pub(crate) fn operations(&self) -> &BTreeSet<(String, String)> {
        &self.operations
    }
    pub(crate) fn allows(&self, scope: &ScopeKey) -> bool {
        self.operations.contains(&(
            scope.service().as_str().to_owned(),
            scope.operation().as_str().to_owned(),
        ))
    }
}

fn operations(runtime: &RuntimeCatalog) -> BTreeSet<(String, String)> {
    runtime
        .plans()
        .iter()
        .map(|plan| {
            (
                plan.service_name().to_owned(),
                plan.operation_name().to_owned(),
            )
        })
        .collect()
}
