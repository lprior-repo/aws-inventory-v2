use super::{
    Confidence, Provenance, QueryError, Relation, RelationError, ResourceIdentity, ResourceRow,
    Scope, ScopeCoverageState, Tag, query, snapshot_fingerprint,
};
use crate::snapshot::snap::Snapshot;
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{KindSchema, TagCoverage, TagSource},
};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryPageRequest<'a> {
    pub scope: Scope<'a>,
    pub after: Option<InventoryPageCursor<'a>>,
    pub limit: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryPageCursor<'a> {
    identity: ResourceIdentity<'a>,
    scope: Scope<'a>,
    as_of_ms: i64,
    snapshot_fingerprint: [u8; 32],
}

impl InventoryPageCursor<'_> {
    pub fn identity(&self) -> ResourceIdentity<'_> {
        self.identity
    }

    pub fn scope(&self) -> Scope<'_> {
        self.scope
    }

    pub fn as_of_ms(&self) -> i64 {
        self.as_of_ms
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct InventoryPage<'a> {
    relation: Relation<'a>,
    snapshot_fingerprint: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryPageRow<'page, 'data> {
    pub identity: ResourceIdentity<'data>,
    pub key: crate::cloud::CloudResourceRef<'data>,
    pub scope: Scope<'data>,
    pub as_of_ms: i64,
    pub display_name: Option<&'data str>,
    pub schema: Option<&'data KindSchema>,
    pub record: &'data [u8],
    pub confidence: Confidence,
    pub tags: &'page [Tag<'data>],
    pub tag_coverage: Option<TagCoverage>,
    pub tag_source: Option<TagSource>,
    pub tag_observed_at_ms: Option<i64>,
    pub tag_last_complete_at_ms: Option<i64>,
    pub provenance: &'page [Provenance<'data>],
}

impl<'a> InventoryPage<'a> {
    pub fn query(
        snapshot: &'a Snapshot<'_>,
        catalog: &'a RuntimeCatalog<'_>,
        request: InventoryPageRequest<'a>,
        cancel: &CancellationToken,
    ) -> Result<Self, RelationError> {
        if cancel.is_cancelled() {
            return Err(RelationError::Cancelled);
        }
        let (after, prior_fingerprint) = match request.after {
            Some(cursor) => {
                let fingerprint = snapshot_fingerprint(snapshot);
                if cursor.scope != request.scope
                    || cursor.as_of_ms != snapshot.finished_at_ms()
                    || cursor.snapshot_fingerprint != fingerprint
                {
                    return Err(QueryError::InvalidCursor.into());
                }
                (Some(cursor.identity), Some(fingerprint))
            }
            None => (None, None),
        };
        let relation = query(
            snapshot,
            catalog,
            request.scope,
            after,
            request.limit,
            cancel,
        )?;
        let snapshot_fingerprint = match (relation.next, prior_fingerprint) {
            (Some(_), Some(fingerprint)) => fingerprint,
            (Some(_), None) => snapshot_fingerprint(snapshot),
            (None, _) => [0; 32],
        };
        Ok(Self {
            relation,
            snapshot_fingerprint,
        })
    }

    pub fn scope(&self) -> Scope<'a> {
        self.relation.scope
    }

    pub fn as_of_ms(&self) -> i64 {
        self.relation.as_of_ms
    }

    pub fn coverage(&self) -> ScopeCoverageState {
        self.relation.coverage()
    }

    pub fn next(&self) -> Option<InventoryPageCursor<'a>> {
        self.relation.next.map(|identity| InventoryPageCursor {
            identity,
            scope: self.relation.scope,
            as_of_ms: self.relation.as_of_ms,
            snapshot_fingerprint: self.snapshot_fingerprint,
        })
    }

    pub fn rows(
        &self,
    ) -> impl std::iter::FusedIterator<Item = Result<InventoryPageRow<'_, 'a>, RelationError>> {
        self.relation
            .resources()
            .iter()
            .map(|row| self.row(row).map_err(RelationError::Query))
    }

    fn row<'page>(
        &'page self,
        row: &'page ResourceRow<'a>,
    ) -> Result<InventoryPageRow<'page, 'a>, QueryError> {
        let tags = self
            .relation
            .page_tags(row.tag_range.clone())
            .ok_or(QueryError::MalformedSnapshot)?;
        let provenance = self
            .relation
            .page_provenance(row.provenance_range.clone())
            .ok_or(QueryError::MalformedSnapshot)?;
        Ok(InventoryPageRow {
            identity: row.identity,
            key: row.key,
            scope: row.scope,
            as_of_ms: self.relation.as_of_ms,
            display_name: row.display_name,
            schema: row.schema,
            record: row.record,
            confidence: row.confidence,
            tags,
            tag_coverage: row.tag_coverage,
            tag_source: row.tag_source,
            tag_observed_at_ms: row.tag_observed_at_ms,
            tag_last_complete_at_ms: row.tag_last_complete_at_ms,
            provenance,
        })
    }
}
