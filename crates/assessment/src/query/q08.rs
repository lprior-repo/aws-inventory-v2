pub mod decision;
#[macro_use]
pub mod lookup;

use super::{q03, q07};
#[cfg(inventory_verus)]
use vstd::prelude::*;
use sha2::{Digest, Sha256};
use std::str::FromStr;
use tokio_util::sync::CancellationToken;

#[allow(unexpected_cfgs)]
#[cfg(all(inventory_verus, not(inventory_verus_aiq08_driver)))]
#[path = "../../../../proofaiq08.rs"]
mod proofaiq08;

/// Searches the real borrowed definitions in order, storing only the first
/// matching index. The shared transition is also the proof target.
pub fn find_definition_position(
    entries: &[q07::NamedQueryDefinition],
    wanted: u32,
) -> Option<usize> {
    let mut found = None;
    for (index, definition) in entries.iter().enumerate() {
        if found.is_none() {
            found = lookup::first_match_step(found, index, definition.id().get(), wanted);
        }
    }
    found
}

#[derive(Debug, thiserror::Error)]
pub enum LocalCatalogError {
    #[error("local sample query identifier is invalid: {0}")]
    QueryId(#[from] q07::QueryIdError),
    #[error("local sample schema is invalid: {0}")]
    Schema(#[from] q03::SchemaError),
    #[error("local sample snapshot is invalid: {0}")]
    Snapshot(#[from] q03::SnapshotError),
    #[error("local sample query is invalid: {0}")]
    Definition(#[from] q07::DefinitionBuildError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum QueryIdParseError {
    #[error("query identifier must use the form Q<number>")]
    Format,
    #[error("query identifier must use its canonical form, such as Q1")]
    NonCanonical,
    #[error("query identifier number is invalid")]
    Number,
    #[error("query identifier must be nonzero")]
    Zero,
}

#[derive(Debug, thiserror::Error)]
pub enum CatalogLookupError {
    #[error("query identifier has invalid syntax: {0}")]
    InvalidQueryId(#[from] QueryIdParseError),
    #[error("unknown local query {0}")]
    UnknownId(q07::QueryId),
    #[error("unknown local query name")]
    UnknownName,
    #[error("local query validation failed: {0}")]
    Validation(#[from] q07::NamedQueryError),
    #[error("could not reserve memory for the bounded local query list")]
    Allocation,
}

#[derive(Debug, thiserror::Error)]
pub enum NamedQueryExecuteError {
    #[error(transparent)]
    Lookup(#[from] CatalogLookupError),
    #[error(transparent)]
    Execute(#[from] q07::NamedQueryRunError),
}

/// The executable's bundled, read-only example catalog and immutable sample data.
/// It deliberately has no database, filesystem, provider, or network capability.
pub struct LocalQueryCatalog {
    schema: q03::SnapshotSchema,
    definitions: [q07::NamedQueryDefinition; 2],
    tables: q03::SnapshotTables,
}

impl LocalQueryCatalog {
    pub fn bundled() -> Result<Self, LocalCatalogError> {
        let schema = q03::SnapshotSchema::new(vec![q03::RelationSchema::new(
            "resources",
            vec![
                q03::ColumnSchema::new("id", q03::ScalarType::Text, false),
                q03::ColumnSchema::new("region", q03::ScalarType::Text, false),
            ],
        )])?;
        let definition = q07::NamedQueryDefinition::new(
            q07::NamedQueryInput::new(
                q07::QueryId::new(1)?,
                "sample_resources",
                1,
                q07::QueryAction::ReadOnly,
                "SELECT id FROM resources ORDER BY id",
            )
            .with_required_relations(vec![q07::RelationId::new("resources")])
            .with_examples(vec![q07::NamedQueryExample::new(
                "sample",
                "List the resource identities in the bundled offline snapshot.",
                Vec::new(),
            )]),
            &schema,
        )?;
        let locations = q07::NamedQueryDefinition::new(
            q07::NamedQueryInput::new(
                q07::QueryId::new(2)?,
                "sample_resource_locations",
                1,
                q07::QueryAction::ReadOnly,
                "SELECT id, region FROM resources ORDER BY id",
            )
            .with_required_relations(vec![q07::RelationId::new("resources")])
            .with_examples(vec![q07::NamedQueryExample::new(
                "sample",
                "List resource identities with their regions in the bundled offline snapshot.",
                Vec::new(),
            )]),
            &schema,
        )?;
        let tables = q03::SnapshotTables::new(
            schema.clone(),
            vec![q03::SnapshotTable::new(
                "resources",
                vec![
                    vec![
                        q03::Scalar::Text("i-1".into()),
                        q03::Scalar::Text("us-east-1".into()),
                    ],
                    vec![
                        q03::Scalar::Text("i-2".into()),
                        q03::Scalar::Text("us-east-1".into()),
                    ],
                ],
            )],
            q03::QueryProvenance::new(
                "sample-revision-1",
                1,
                Sha256::digest(b"aws-inventory-q08/sample-v1\0i-1\0us-east-1\0i-2\0us-east-1")
                    .into(),
            ),
        )?;
        Ok(Self {
            schema,
            definitions: [definition, locations],
            tables,
        })
    }

    pub fn tables(&self) -> &q03::SnapshotTables {
        &self.tables
    }

    pub fn query_catalog(&self) -> q07::QueryCatalog<'_> {
        q07::QueryCatalog::new(&self.definitions, &self.schema)
    }

    pub fn list(&self) -> Result<Vec<q07::ValidatedNamedQuery<'_>>, CatalogLookupError> {
        let catalog = self.query_catalog();
        let mut queries = Vec::new();
        queries
            .try_reserve_exact(self.definitions.len())
            .map_err(|_| CatalogLookupError::Allocation)?;
        for definition in &self.definitions {
            queries.push(q07::validate_named_query(definition, &catalog)?);
        }
        Ok(queries)
    }

    pub fn resolve_name(
        &self,
        name: &str,
    ) -> Result<q07::ValidatedNamedQuery<'_>, CatalogLookupError> {
        let catalog = self.query_catalog();
        let definition = self
            .definitions
            .iter()
            .find(|definition| definition.name() == name)
            .ok_or(CatalogLookupError::UnknownName)?;
        q07::validate_named_query(definition, &catalog).map_err(CatalogLookupError::from)
    }

    pub async fn execute_name(
        &self,
        name: &str,
        budget: q03::QueryBudget,
        cancel: &CancellationToken,
    ) -> Result<q03::QueryOutcome, NamedQueryExecuteError> {
        let query = self.resolve_name(name)?;
        self.execute(query.id(), budget, cancel)
            .await
            .map_err(NamedQueryExecuteError::from)
    }

    pub fn resolve_selector(
        &self,
        selector: &str,
    ) -> Result<q07::ValidatedNamedQuery<'_>, CatalogLookupError> {
        let name_known = self
            .definitions
            .iter()
            .any(|definition| definition.name() == selector);
        match classify_selector(selector, name_known) {
            SelectorDisposition::ResolvedByName => self.resolve_name(selector),
            SelectorDisposition::ResolvedById(id) => self.resolve(id),
            SelectorDisposition::UnknownName => Err(CatalogLookupError::UnknownName),
            SelectorDisposition::InvalidId(error) => Err(CatalogLookupError::InvalidQueryId(error)),
        }
    }

    pub fn resolve(
        &self,
        id: q07::QueryId,
    ) -> Result<q07::ValidatedNamedQuery<'_>, CatalogLookupError> {
        let catalog = self.query_catalog();
        let definition = find_definition_position(&self.definitions, id.get())
            .and_then(|position| self.definitions.get(position));
        if decision::id_is_unknown(definition.is_some()) {
            return Err(CatalogLookupError::UnknownId(id));
        }
        let Some(definition) = definition else {
            return Err(CatalogLookupError::UnknownId(id));
        };
        q07::validate_named_query(definition, &catalog).map_err(CatalogLookupError::from)
    }

    pub async fn execute(
        &self,
        id: q07::QueryId,
        budget: q03::QueryBudget,
        cancel: &CancellationToken,
    ) -> Result<q03::QueryOutcome, q07::NamedQueryRunError> {
        q07::run_named_query(&self.query_catalog(), id, &[], &self.tables, budget, cancel).await
    }
}

pub fn selector_may_be_query_id(value: &str) -> bool {
    value
        .as_bytes()
        .first()
        .is_some_and(|byte| decision::starts_with_query_prefix(*byte))
}

pub fn parse_query_id(value: &str) -> Result<q07::QueryId, QueryIdParseError> {
    if !decision::query_id_length_is_bounded(value.len()) {
        return Err(QueryIdParseError::Format);
    }
    let digits = value.strip_prefix('Q').ok_or(QueryIdParseError::Format)?;
    let number = u32::from_str(digits).map_err(|_| QueryIdParseError::Number)?;
    let id = q07::QueryId::new(number).map_err(|_| QueryIdParseError::Zero)?;
    if id.to_string() != value {
        return Err(QueryIdParseError::NonCanonical);
    }
    Ok(id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectorDisposition {
    ResolvedByName,
    ResolvedById(q07::QueryId),
    UnknownName,
    InvalidId(QueryIdParseError),
}

pub fn classify_selector(selector: &str, name_known: bool) -> SelectorDisposition {
    let is_id_selector = selector_may_be_query_id(selector);
    if !decision::selector_branch_is_resolvable(name_known, is_id_selector) {
        return SelectorDisposition::UnknownName;
    }
    if name_known {
        return SelectorDisposition::ResolvedByName;
    }
    match parse_query_id(selector) {
        Ok(id) => SelectorDisposition::ResolvedById(id),
        Err(error) => SelectorDisposition::InvalidId(error),
    }
}
