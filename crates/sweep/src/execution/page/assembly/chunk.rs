#[cfg(test)]
use super::{AccountId, PlanPurpose, RegionId, tag_endpoint};
use super::{
    CallablePlan, DiscoveryContext, Emission, PageParts, SweepError, TagObservation, child, page,
    record, rows, selection,
};
use inventory_core::inventory::ScopeKey;
use inventory_core::inventory::{ResourceId, ResourceKey, TagCoverage, UnresolvedReference};
use inventory_core::record::RecordView;
use inventory_engine::inventory::WorkSpec;

#[cfg(test)]
mod index_tags;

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

pub(super) struct PartsState<'a> {
    pub(super) budget: &'a mut child::PageContextBudget,
    pub(super) projection: &'a mut Option<inventory_core::inventory::DiscoveryProjection>,
    pub(super) cache_projection: bool,
}

impl page::Page<'_, '_> {
    pub(super) fn parts(
        &self,
        child_context: &child::Context<'_, '_>,
        chunk: selection::Chunk<'_>,
        state: PartsState<'_>,
    ) -> Result<PageParts, SweepError> {
        let PartsState {
            budget,
            projection,
            cache_projection,
        } = state;
        let contexts = self.contexts(&chunk, budget, projection, cache_projection)?;
        if self.emission == Emission::WorkOnly {
            return self.work_only_parts(&chunk, &contexts, child_context, budget);
        }
        if self.emission == Emission::DiscoveryOnly {
            let observations: &[rows::RowIdentity] = &[];
            let member = ResourceId::parse("discovered")?;
            let (children, expected_children) = child::work_with_row_children(child::ChildWorkContext {
                context: child_context,
                rows: &chunk.items,
                batch: child::WorkBatch {
                    observations,
                    request: &self.request.record,
                    contexts: &contexts,
                    scope: self.lease.scope(),
                },
                budget,
                observe: |_, _, added| {
                    added
                        .iter_mut()
                        .for_each(|child| child.mark_scope_member(member.clone()));
                    Ok(())
                },
            })?;
            child::reconcile_scopes(&expected_children, &children)?;
            return Ok(PageParts {
                children,
                expected_children,
                ..PageParts::default()
            });
        }
        let identities = self.identities(&chunk.items, &contexts)?;
        let items = chunk
            .items
            .into_iter()
            .map(RecordView::into_record)
            .collect::<Vec<_>>();
        let references = self.references(&items, &identities)?;
        let tags = rows::tags(self.plan, &items, &identities)?;
        let (mut children, mut expected_children) = child::work_with_row_children(child::ChildWorkContext {
            context: child_context,
            rows: &items,
            batch: child::WorkBatch {
                observations: &identities,
                request: &self.request.record,
                contexts: &contexts,
                scope: self.lease.scope(),
            },
            budget,
            observe: |_, _, _| Ok(()),
        })?;
        drop_redundant_index_tag_read(self.plan, &tags, &mut children, &mut expected_children);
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
        let (children, expected_children) = child::work_with_row_children(child::ChildWorkContext {
            context: child_context,
            rows: &chunk.items,
            batch: child::WorkBatch::<rows::RowIdentity> {
                observations: &[],
                request: &self.request.record,
                contexts,
                scope: self.lease.scope(),
            },
            budget,
            observe: |row, ancestry, added| {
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
        })?;
        child::reconcile_scopes(&expected_children, &children)?;
        Ok(PageParts {
            children,
            expected_children,
            ..PageParts::default()
        })
    }

    fn contexts(
        &self,
        chunk: &selection::Chunk<'_>,
        budget: &mut child::PageContextBudget,
        projection: &mut Option<inventory_core::inventory::DiscoveryProjection>,
        cache_projection: bool,
    ) -> Result<Vec<DiscoveryContext>, SweepError> {
        child::contexts_at_projected(
            chunk
                .items
                .iter()
                .zip(chunk.ordinals.iter())
                .map(|(row, ordinal)| (*ordinal, row)),
            &child::PageSources::new(
                self.plan,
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
            rows::IdentityScope {
                catalog: self.context.catalog,
                identity_context: record::IdentityContext {
                    account: self.context.account,
                    region: &self.request.region,
                },
                plan: self.plan,
                region: self.lease.scope().region(),
                request: &self.request.record,
            },
            items,
            contexts,
        )
    }

    fn references(
        &self,
        items: &[inventory_core::record::Record],
        observations: &[impl AsRef<ResourceKey>],
    ) -> Result<Vec<UnresolvedReference>, SweepError> {
        rows::references(
            &rows::ReferenceScope {
                catalog: self.context.catalog,
                plan: self.plan,
                home: &self.request.region,
                request: &self.request.record,
                parent: self.lease.scope().parent(),
            },
            items,
            observations,
        )
    }
}
