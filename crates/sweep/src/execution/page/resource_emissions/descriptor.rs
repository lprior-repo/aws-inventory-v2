use super::{
    CallablePlan, DiscoveryContext, PageParts, PageRequest, Record, RecordView,
    ResourceEmissionPlan, StreamExt, SweepError, TryStreamExt, WorkLease, assembly, record, rows,
    selected, stream,
};

pub(super) struct Descriptor<'a, 'catalog> {
    context: &'a assembly::Context<'a, 'catalog>,
    lease: &'a WorkLease,
    plan: &'a CallablePlan<'catalog>,
    emission: &'a ResourceEmissionPlan,
    request: &'a PageRequest,
    ancestry: &'a DiscoveryContext,
}

impl<'a, 'catalog> Descriptor<'a, 'catalog> {
    pub(super) fn new(
        context: &'a assembly::Context<'a, 'catalog>,
        lease: &'a WorkLease,
        plan: &'a CallablePlan<'catalog>,
        emission: &'a ResourceEmissionPlan,
        request: &'a PageRequest,
        ancestry: &'a DiscoveryContext,
    ) -> Self {
        Self {
            context,
            lease,
            plan,
            emission,
            request,
            ancestry,
        }
    }

    pub(super) async fn collect(&self, response: &Record) -> Result<PageParts, SweepError> {
        let (count, selected) = record::item_views(response, self.emission.items())?;
        if count > assembly::MAX_PAGE_ROWS {
            return Err(SweepError::Operation(
                "page exceeds the atomic observation bound",
            ));
        }
        self.collect_chunks(selected, count).await
    }

    async fn collect_chunks<'row>(
        &self,
        selected: impl Iterator<Item = Result<RecordView<'row>, SweepError>>,
        count: usize,
    ) -> Result<PageParts, SweepError> {
        stream::iter(0..count.div_ceil(assembly::ROWS_PER_CHECKPOINT))
            .map(Ok::<_, SweepError>)
            .try_fold(
                (PageParts::default(), 0, selected),
                |(mut parts, mut tags, mut item_selected), chunk_index| async move {
                    assembly::checkpoint(self.context.executor)?;
                    if chunk_index > 0 {
                        tokio::task::yield_now().await;
                    }
                    let raw = item_selected
                        .by_ref()
                        .take(assembly::ROWS_PER_CHECKPOINT)
                        .collect::<Result<Vec<_>, _>>()?;
                    let next = self.chunk(raw)?;
                    assembly::append(&mut parts, next, &mut tags)?;
                    Ok((parts, tags, item_selected))
                },
            )
            .await
            .map(|(parts, _, _)| parts)
    }

    pub(super) fn chunk(&self, raw: Vec<RecordView<'_>>) -> Result<PageParts, SweepError> {
        let items = selected(self.emission, raw)?;
        let identities = self.identities(&items)?;
        let inner_items = items
            .into_iter()
            .map(RecordView::into_record)
            .collect::<Vec<_>>();
        let references = rows::references(
            &rows::ReferenceScope {
                catalog: self.context.catalog,
                plan: self.plan,
                home: &self.request.region,
                request: &self.request.record,
                parent: self.lease.scope().parent(),
            },
            &inner_items,
            &identities,
        )?;
        let tags = rows::emission_tags(self.emission, &inner_items, &identities)?;
        let observations = rows::observations(
            inner_items,
            identities,
            self.emission.hash_exclusions(),
            self.plan.facet_precedence(),
        )?;
        Ok(PageParts {
            observations,
            references,
            tags,
            ..PageParts::default()
        })
    }

    fn scope(&self) -> rows::EmissionScope<'_, '_> {
        rows::EmissionScope {
            identity: rows::IdentityScope {
                catalog: self.context.catalog,
                identity_context: record::IdentityContext {
                    account: self.context.account,
                    region: &self.request.region,
                },
                plan: self.plan,
                region: self.lease.scope().region(),
                request: &self.request.record,
            },
            emission: self.emission,
            ancestry: self.ancestry,
        }
    }

    fn identities(&self, items: &[RecordView<'_>]) -> Result<Vec<rows::RowIdentity>, SweepError> {
        items
            .iter()
            .map(|row| rows::emission_identity(self.scope(), row))
            .collect()
    }
}
