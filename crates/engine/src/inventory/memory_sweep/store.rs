use super::*;

impl InventoryStore for MemorySweep {
    async fn validate_catalog(&self, bytes: &[u8]) -> Result<(), StoreError> {
        self.validate_runtime_catalog(&RuntimeCatalog::from_bytes(bytes)?)
            .await
    }

    async fn validate_runtime_catalog(
        &self,
        catalog: &RuntimeCatalog<'_>,
    ) -> Result<(), StoreError> {
        if catalog.source_digest() != self.registry.digest() {
            return Err(StoreError::CatalogMismatch);
        }
        Ok(())
    }

    async fn seed_works(&self, works: &[WorkSpec]) -> Result<(), StoreError> {
        let Some(first) = works.first() else {
            return Ok(());
        };
        if works.iter().any(|work| !self.registry.allows(work.scope())) {
            return Err(StoreError::Invalid(
                "work scope is not in immutable catalog",
            ));
        }
        self.active(first.sweep(), |active| active.seed(works, self.limits))
    }

    async fn claim(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.active(sweep, |active| {
            Ok(active
                .queue
                .claim(sweep, now_ms, lease_ms, 1, false)?
                .into_iter()
                .next())
        })
    }

    async fn claim_batch(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
        limit: u16,
    ) -> Result<Vec<WorkLease>, StoreError> {
        self.active(sweep, |active| {
            active.queue.claim(sweep, now_ms, lease_ms, limit, false)
        })
    }

    async fn claim_with_depth(
        &self,
        sweep: &SweepId,
        now_ms: i64,
        lease_ms: i64,
    ) -> Result<Option<WorkLease>, StoreError> {
        self.active(sweep, |active| {
            Ok(active
                .queue
                .claim(sweep, now_ms, lease_ms, 1, true)?
                .into_iter()
                .next())
        })
    }

    async fn commit_page(&self, page: PageCommit) -> Result<CommitResult, StoreError> {
        Ok(self.page(page, None, None)?.0)
    }
    async fn commit_page_with_expected_children(
        &self,
        page: PageCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
        keep_ms: Option<i64>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        let item = BatchCommit { page, keep_ms };
        let mut counts = super::super::BatchCounts::default();
        counts.try_add_page_with_expected_children(&item, &expected_children)?;
        self.page(item.page, Some(expected_children), item.keep_ms)
    }

    async fn commit_page_keeping(
        &self,
        page: PageCommit,
        lease_ms: i64,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.page(page, None, Some(lease_ms))
    }

    async fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        if outcome == ScopeOutcome::Complete {
            self.registry.permissions.validate_completion(&lease)?;
        }
        let sweep = lease.sweep().clone();
        self.active(&sweep, |active| {
            let (lease, fence) = active.prepare_lease(&lease, observed_at_ms)?;
            let staged = active
                .stage
                .prepare(
                    WorkCommit::Finish(ScopeFinish {
                        lease,
                        outcome,
                        observed_at_ms,
                        detail: detail.map(str::to_owned),
                    }),
                    &self.cancel,
                )
                .map_err(stage_error)?;
            let WorkCommit::Finish(item) = staged.item() else {
                return Err(StoreError::Invalid("memory stage work kind mismatch"));
            };
            active.queue.finish(
                &item.lease,
                item.observed_at_ms,
                item.outcome,
                item.detail.as_deref(),
            )?;
            staged.commit();
            active.lease_fences.extend(fence);
            Ok(ChangeStats::default())
        })
    }

    async fn renew_lease(&self, lease: &WorkLease, lease_ms: i64) -> Result<(), StoreError> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| StoreError::Invalid("system clock precedes the Unix epoch"))?;
        let now_ms = i64::try_from(now.as_millis())
            .map_err(|_| StoreError::Invalid("system clock exceeds lease range"))?;
        self.active(lease.sweep(), |active| {
            active.queue.renew(lease, now_ms, lease_ms)
        })
    }

    async fn release_lease(&self, lease: WorkLease) -> Result<(), StoreError> {
        self.active(lease.sweep(), |active| active.queue.release(&lease))
    }

    async fn discover_active_sweep(&self) -> Result<Option<SweepId>, StoreError> {
        let state = self.lock()?;
        let Some(active) = state.as_ref() else {
            return Ok(None);
        };
        Ok((active.queue.summary(&active.sweep)?.work_pending != 0).then(|| active.sweep.clone()))
    }

    async fn discover_active_sweep_for(
        &self,
        account: &AccountId,
    ) -> Result<Option<SweepId>, StoreError> {
        if account != &self.account {
            return Err(StoreError::AccountMismatch(
                account.clone(),
                Some(self.account.clone()),
            ));
        }
        self.discover_active_sweep().await
    }

    async fn create_sweep_manifest(
        &self,
        sweep: &SweepId,
        account: &AccountId,
    ) -> Result<(), StoreError> {
        if account != &self.account {
            return Err(StoreError::AccountMismatch(
                account.clone(),
                Some(self.account.clone()),
            ));
        }
        let started_at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| StoreError::Invalid("system clock precedes the Unix epoch"))?
            .as_millis();
        let started_at_ms = i64::try_from(started_at_ms)
            .map_err(|_| StoreError::Invalid("system clock exceeds lease range"))?;
        let mut state = self.lock()?;
        if let Some(active) = state.as_ref() {
            return if &active.sweep == sweep {
                Ok(())
            } else {
                Err(StoreError::ActiveSweepConflict)
            };
        }
        let queue = Queue::new(
            sweep.clone(),
            self.account.clone(),
            self.limits.queue_scopes.get(),
            self.limits.queue_tokens.get(),
            self.limits.queue_bytes.get(),
        )?;
        *state = Some(Active {
            sweep: sweep.clone(),
            started_at_ms,
            queue,
            stage: StagedWork::new(self.account.clone(), sweep.clone(), self.limits.stage),
            seeds: Vec::new(),
            lease_fences: Vec::new(),
            seed_items: 0,
            seed_bytes: 0,
        });
        Ok(())
    }

    async fn resume_sweep(&self, _sweep: &SweepId, _account: &AccountId) -> Result<(), StoreError> {
        Err(StoreError::Invalid("an in-memory sweep cannot be resumed"))
    }

    async fn sweep_summary(&self, sweep: &SweepId) -> Result<SweepSummary, StoreError> {
        self.active(sweep, |active| active.summary())
    }

    fn registry(&self) -> &SchemaRegistry {
        &self.registry
    }
}
