#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{PageCommit, PgStore, SchemaRegistry, WorkLease};
use inventory_harness::postgres::TestDatabase;

pub(super) type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

pub(super) struct Fixture {
    pub database: TestDatabase,
    pub store: PgStore,
    pub sweep: SweepId,
    pub scope: ScopeKey,
    parent_kind: inventory_core::inventory::Kind,
    pub now: i64,
    pub lease_ms: i64,
}

impl Fixture {
    pub async fn new(name: &str) -> TestResult<Self> {
        let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
        Self::with_catalog(name, &catalog, "iottwinmaker", "ListWorkspaces").await
    }

    pub async fn with_catalog(
        name: &str,
        catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
        service: &str,
        operation: &str,
    ) -> TestResult<Self> {
        let plan = catalog
            .lookup(service, operation)
            .ok_or("producer absent")?;
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let (database, store) = crate::test_store::create(registry).await?;
        let sweep = SweepId::new(name.to_owned())?;
        let scope = ScopeKey::new(
            AccountId::parse("123456789012")?,
            Region::Regional(RegionId::parse("us-east-1")?),
            ServiceId::parse(plan.service_name())?,
            OperationId::parse(plan.operation_name())?,
            None,
        )?;
        let now = now_ms()?;
        let lease_ms = lease_budget(executor_config())?;
        Ok(Self {
            database,
            store,
            sweep,
            scope,
            parent_kind: plan.kind().clone(),
            now,
            lease_ms,
        })
    }

    pub async fn seed(&self) -> TestResult<WorkLease> {
        self.store
            .seed_works(&[WorkSpec::new(
                self.sweep.clone(),
                self.scope.clone(),
                None,
                Vec::new(),
            )?])
            .await?;
        Ok(self
            .store
            .claim(&self.sweep, self.now, self.lease_ms)
            .await?
            .ok_or("work absent")?)
    }

    pub fn scope_for(&self, ordinal: u32) -> TestResult<ScopeKey> {
        let parent = inventory_core::inventory::ResourceKey {
            account: self.scope.account().clone(),
            region: self.scope.region().clone(),
            kind: self.parent_kind.clone(),
            id: inventory_core::inventory::ResourceId::parse(&format!("parent-{ordinal}"))?,
        };
        Ok(ScopeKey::new(
            self.scope.account().clone(),
            self.scope.region().clone(),
            self.scope.service().clone(),
            self.scope.operation().clone(),
            Some(parent),
        )?)
    }

    pub async fn outcome(&self, expected: ScopeOutcome) -> TestResult {
        let summary = self.store.sweep_summary(&self.sweep).await?;
        assert_eq!(summary.work_pending, 0);
        match expected {
            ScopeOutcome::Complete => assert_eq!(summary.complete_scopes, 1),
            ScopeOutcome::Partial => assert_eq!(summary.partial_scopes, 1),
            _ => return Err("unexpected scheduler fixture outcome".into()),
        }
        assert!(
            self.store
                .claim(&self.sweep, now_ms()?, self.lease_ms)
                .await?
                .is_none()
        );
        Ok(())
    }

    pub async fn finish(self) -> TestResult {
        self.store.close().await;
        Ok(self.database.finish().await?)
    }
}

pub(super) fn page(lease: WorkLease, at: i64, next: Option<Vec<u8>>) -> PageCommit {
    let done = next.is_none();
    PageCommit {
        lease,
        observations: Vec::new(),
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        continuation_digest: next.as_ref().map(|_| [7; 32]),
        next_token: next,
        children: Vec::new(),
        done,
        observed_at_ms: at,
    }
}
