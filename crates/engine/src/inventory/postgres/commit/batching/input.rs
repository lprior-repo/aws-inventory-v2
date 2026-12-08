use super::{Input, validation};
use crate::inventory::work::transitions::encode_scope;
use crate::inventory::{
    BatchCommit, PageCommit, SchemaRegistry, ScopeFinish, StoreError, WorkLease,
};
use inventory_core::inventory::{ResourceKey, ScopeOutcome, TagCoverage};

#[derive(Clone, Copy)]
pub(in super::super) enum Item<'a> {
    Page(&'a BatchCommit),
    Finish(&'a ScopeFinish),
}

impl<'a> Item<'a> {
    pub fn lease(self) -> &'a WorkLease {
        match self {
            Self::Page(item) => &item.page.lease,
            Self::Finish(item) => &item.lease,
        }
    }

    pub fn observed_at(self) -> i64 {
        match self {
            Self::Page(item) => item.page.observed_at_ms,
            Self::Finish(item) => item.observed_at_ms,
        }
    }

    pub fn page(self) -> Option<&'a PageCommit> {
        match self {
            Self::Page(item) => Some(&item.page),
            Self::Finish(_) => None,
        }
    }

    pub fn done(self) -> bool {
        match self {
            Self::Page(item) => item.page.done,
            Self::Finish(_) => true,
        }
    }

    fn tag_finish(self, registry: &SchemaRegistry) -> Option<(&'a ResourceKey, TagCoverage)> {
        let Self::Finish(item) = self else {
            return None;
        };
        let coverage = match item.outcome {
            ScopeOutcome::Complete => return None,
            ScopeOutcome::Partial => TagCoverage::Partial,
            ScopeOutcome::Failed | ScopeOutcome::Inaccessible => TagCoverage::Failed,
            ScopeOutcome::Unsupported | ScopeOutcome::Unobserved => TagCoverage::Unobserved,
        };
        let scope = item.lease.scope();
        let parent = scope.parent()?;
        if &parent.account != scope.account() || &parent.region != scope.region() {
            return None;
        }
        registry
            .permissions
            .is_tag_endpoint(&item.lease)
            .then_some((parent, coverage))
    }

    pub fn prepare(self, registry: &SchemaRegistry) -> Result<Input<'a>, StoreError> {
        let direct = match self {
            Self::Page(item) => {
                validation::page(registry, &item.page)?;
                if let Some(keep) = item.keep_ms {
                    crate::inventory::work::keep_interval(keep)?;
                }
                crate::inventory::commit::edges::references(registry, &item.page)?
            }
            Self::Finish(item) => {
                item.validate()?;
                if item.outcome == ScopeOutcome::Complete {
                    registry.permissions.validate_completion(&item.lease)?;
                }
                Vec::new()
            }
        };
        Ok(Input {
            item: self,
            scope: encode_scope(self.lease().scope())?,
            direct,
            tag_finish: self.tag_finish(registry),
        })
    }
}
