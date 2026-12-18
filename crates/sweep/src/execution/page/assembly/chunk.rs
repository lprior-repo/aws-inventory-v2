use super::*;
use inventory_core::inventory::{ResourceKey, TagCoverage, UnresolvedReference};
use inventory_core::record::{RecordRead, RecordView};
use inventory_engine::inventory::WorkSpec;

#[cfg(test)]
mod index_tags;

// GetIndex returns the index's tag map; only a complete snapshot can replace a separate read.
fn drop_redundant_index_tag_read(
    plan: &CallablePlan<'_>,
    tags: &[TagObservation],
    children: &mut Vec<WorkSpec>,
    expected: &mut Vec<ScopeKey>,
) {
    let [inline] = tags else { return };
    if plan.service_name() != "resource-explorer-2"
        || plan.operation_name() != "GetIndex"
        || inline.coverage() != TagCoverage::Complete
    {
        return;
    }
    children.retain(|child| {
        let scope = child.scope();
        !(scope.service().as_str() == "resource-explorer-2"
            && scope.operation().as_str() == "ListTagsForResource"
            && scope.parent() == Some(inline.resource()))
    });
    expected.retain(|scope| {
        !(scope.service().as_str() == "resource-explorer-2"
            && scope.operation().as_str() == "ListTagsForResource"
            && scope.parent() == Some(inline.resource()))
    });
}

impl page::Page<'_, '_> {
    pub(super) fn parts(
        &self,
        child_context: &child::Context<'_, '_>,
        chunk: selection::Chunk<'_>,
        budget: &mut child::PageContextBudget,
        projection: &mut Option<inventory_core::inventory::DiscoveryProjection>,
        cache_projection: bool,
    ) -> Result<PageParts, SweepError> {
        let contexts = self.contexts(&chunk, budget, projection, cache_projection)?;
        if self.emission == Emission::WorkOnly {
            return self.work_only_parts(&chunk, &contexts, child_context, budget);
        }
        if self.emission == Emission::DiscoveryOnly {
            let observations: &[rows::RowIdentity] = &[];
            let (children, expected_children) = child::work_with_row_children(
                child_context,
                &chunk.items,
                child::WorkBatch {
                    observations,
                    request: &self.request.record,
                    contexts: &contexts,
                    scope: self.lease.scope(),
                },
                budget,
                |_, _, _| Ok(()),
            )?;
            child::reconcile_scopes(&expected_children, &children)?;
            return Ok(PageParts {
                children,
                expected_children,
                ..PageParts::default()
            });
        }
        let identities = self.identities(&chunk.items, &contexts)?;
        // Only retained observations need an independent copy of the response bytes.
        let items = chunk
            .items
            .into_iter()
            .map(RecordView::into_record)
            .collect::<Vec<_>>();
        let references = self.references(&items, &identities)?;
        let tags = rows::tags(self.plan, &items, &identities)?;
        let (mut children, mut expected_children) = child::work_with_row_children(
            child_context,
            &items,
            child::WorkBatch {
                observations: &identities,
                request: &self.request.record,
                contexts: &contexts,
                scope: self.lease.scope(),
            },
            budget,
            |_, _, _| Ok(()),
        )?;
        drop_redundant_index_tag_read(
            self.plan, &tags, &mut children, &mut expected_children,
        );
        child::reconcile_scopes(&expected_children, &children)?;
        let observations = rows::observations(
            items,
            identities,
            self.plan.hash_exclusions(),
            self.plan.facet_precedence(),
        )?;
        Ok(PageParts {
            observations,
            references,
            tags,
            children,
            expected_children,
            ..PageParts::default()
        })
    }

    fn work_only_parts(
        &self,
        chunk: &selection::Chunk<'_>,
        contexts: &[DiscoveryContext],
        child_context: &child::Context<'_, '_>,
        budget: &mut child::PageContextBudget,
    ) -> Result<PageParts, SweepError> {
        let identity_text =
            record::IdentityTextValidation::Modeled(self.plan.identity_text("primary")?);
        let (children, expected_children) = child::work_with_row_children(
            child_context,
            &chunk.items,
            child::WorkBatch::<rows::RowIdentity> {
                observations: &[],
                request: &self.request.record,
                contexts,
                scope: self.lease.scope(),
            },
            budget,
            |row, ancestry, added| {
                let identity = record::resource_id_validated(
                    row,
                    self.plan.identity(),
                    Some(record::IdentityContext {
                        account: self.context.account,
                        region: &self.request.region,
                    }),
                    ancestry,
                    &self.request.record,
                    &identity_text,
                )?;
                added
                    .iter_mut()
                    .for_each(|child| child.mark_scope_member(identity.clone()));
                Ok(())
            },
        )?;
        child::reconcile_scopes(&expected_children, &children)?;
        Ok(PageParts {
            children,
            expected_children,
            ..PageParts::default()
        })
    }

    fn work(
        &self,
        child_context: &child::Context<'_, '_>,
        items: &[impl RecordRead],
        observations: &[impl AsRef<ResourceKey>],
        contexts: &[DiscoveryContext],
        budget: &mut child::PageContextBudget,
    ) -> Result<Vec<WorkSpec>, SweepError> {
        child::work(
            child_context,
            items,
            observations,
            &self.request.record,
            contexts,
            self.lease.scope(),
            budget,
        )
    }

    fn contexts(
        &self,
        chunk: &selection::Chunk<'_>,
        budget: &mut child::PageContextBudget,
        projection: &mut Option<inventory_core::inventory::DiscoveryProjection>,
        cache_projection: bool,
    ) -> Result<Vec<DiscoveryContext>, SweepError> {
        child::contexts_at_projected(
            self.plan,
            chunk
                .items
                .iter()
                .zip(chunk.ordinals.iter())
                .map(|(row, ordinal)| (*ordinal, row)),
            (
                &self.request.record,
                &self.response.record,
                self.ancestry,
                self.lease.scope(),
            ),
            budget,
            projection,
            cache_projection,
        )
    }

    fn identities(
        &self,
        items: &[RecordView<'_>],
        contexts: &[DiscoveryContext],
    ) -> Result<Vec<rows::RowIdentity>, SweepError> {
        rows::identities(
            self.context.catalog,
            record::IdentityContext {
                account: self.context.account,
                region: &self.request.region,
            },
            self.plan,
            self.lease.scope().region(),
            items,
            &self.request.record,
            contexts,
        )
    }

    fn references(
        &self,
        items: &[inventory_core::record::Record],
        observations: &[impl AsRef<ResourceKey>],
    ) -> Result<Vec<UnresolvedReference>, SweepError> {
        rows::references(
            self.context.catalog,
            self.plan,
            &self.request.region,
            items,
            observations,
            &self.request.record,
            self.lease.scope().parent(),
        )
    }
}
