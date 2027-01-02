use crate::{execution::page::PageStage, record};
use inventory_core::{
    catalog::runtime::{CallablePlan, IdentityPlan, ItemPlan, RuntimeCatalog},
    inventory::{ResourceKeyHash, ScopeKey},
    record::{Record, ValueRef},
};
use inventory_engine::{
    inventory::{PageCommit, WorkLease},
    limiter::ApiExecutor,
};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tokio::sync::watch;

const MAX_MACHINES: usize = 100_000;
const MAX_BATCH_BYTES: usize = 8 * 1024 * 1024;
const VERSION_LIST: &str = "ListStateMachineVersions";
const ALIAS_LIST: &str = "ListStateMachineAliases";

type Signal = watch::Sender<Option<bool>>;

#[derive(Default)]
pub(super) struct Evidence {
    machines: Option<Mutex<HashMap<ResourceKeyHash, Signal>>>,
    rules: bool,
    batch: Mutex<Batch>,
}

#[derive(Default)]
struct Batch {
    rows: HashMap<ResourceKeyHash, Record>,
    bytes: usize,
}

impl Evidence {
    pub(super) fn listed(
        catalog: &RuntimeCatalog<'_>,
        selectors: &[String],
        uncapped: bool,
    ) -> Self {
        let eligible = |service: &str, list: &str, detail: &str| {
            catalog.lookup(service, list).is_some()
                && catalog.lookup(service, detail).is_some()
                && !selectors
                    .iter()
                    .any(|s| s.split_once(':') == Some((service, detail)))
        };
        Self {
            machines: (uncapped && eligible("sfn", VERSION_LIST, ALIAS_LIST)).then(Mutex::default),
            rules: eligible("eventbridge", "ListRules", "DescribeRule"),
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(super) fn test_machines() -> Self {
        Self {
            machines: Some(Mutex::default()),
            ..Self::default()
        }
    }

    pub(super) fn full(catalog: &RuntimeCatalog<'_>, selectors: &[String], uncapped: bool) -> Self {
        Self {
            rules: false,
            ..Self::listed(catalog, selectors, uncapped)
        }
    }

    pub(super) fn signal(    fn signal(&self, scope: &ScopeKey) -> Option<Signal> {self, scope: &ScopeKey) -> Option<Signal> {
        let parent = scope.parent()?;
        if parent.kind.as_str() != "AWS::StepFunctions::StateMachine"
            || &parent.region != scope.region()
        {
            return None;
        }
        let key = parent.digest();
        let mut machines = self.machines.as_ref()?.lock().ok()?;
        if let Some(signal) = machines.get(&key) {
            return Some(signal.clone());
        }
        if machines.len() >= MAX_MACHINES {
            return None;
        }
        machines.try_reserve(1).ok()?;
        let signal = watch::Sender::new(None);
        machines.insert(key, signal.clone());
        Some(signal)
    }

    pub(super) async fn excludes_aliases(&self, lease: &WorkLease, executor: &ApiExecutor) -> bool {
        if self.machines.is_none() || !first(lease, ALIAS_LIST) {
            return false;
        }
        let Some(signal) = self.signal(lease.scope()) else {
            return false;
        };
        let mut rx = signal.subscribe();
        tokio::select! {
            biased;
            () = executor.cancelled() => false,
            value = rx.wait_for(Option::is_some) => value.is_ok_and(|v| *v == Some(true)),
            () = tokio::time::sleep(Duration::from_secs(600)) => false,
        }
    }

    pub(super) fn check_versions(
        &self,
        lease: &WorkLease,
        plan: &CallablePlan<'_>,
        response: &Record,
    ) {
        if self.machines.is_none() || !first(lease, VERSION_LIST) {
            return;
        }
        let empty = match plan.items() {
            ItemPlan::Path(path) | ItemPlan::Select { path, .. } => matches!(
                record::path_value(response.root(), path), Ok(Some(ValueRef::List(list))) if list.count().ok() == Some(0)
            ),
            ItemPlan::Root | ItemPlan::Nested { .. } => false,
        };
        if !empty && let Some(signal) = self.signal(lease.scope()) {
            signal.send_replace(Some(false));
        }
    }

    pub(super) fn pending(&self, lease: &WorkLease, stage: &PageStage) -> Option<Signal> {
        if self.machines.is_none() || !first(lease, VERSION_LIST) {
            return None;
        }
        let signal = self.signal(lease.scope())?;
        if !matches!(stage, PageStage::Commit { commit, .. } if commit.done && commit.observations.is_empty() && commit.next_token.is_none())
        {
            signal.send_replace(Some(false));
            return None;
        }
        signal.borrow().is_none().then_some(signal.clone())
    }

    pub(super) fn collect(&self, commit: &PageCommit) -> Option<Vec<(ResourceKeyHash, Record)>> {
        let scope = commit.lease.scope();
        if scope.service().as_str() != "eventbridge" {
            return None;
        }
        let kind = match scope.operation().as_str() {
            "ListRules" if self.rules => "AWS::Events::Rule",
            _ => return None,
        };
        let mut bytes = 0_usize;
        let mut rows = Vec::new();
        rows.try_reserve_exact(commit.observations.len()).ok()?;
        commit
            .observations
            .iter()
            .filter(|o| o.key().kind.as_str() == kind)
            .try_for_each(|o| {
                bytes = bytes.checked_add(o.record().as_bytes().len())?;
                if bytes > MAX_BATCH_BYTES {
                    return None;
                }
                rows.push((o.key().digest(), o.record().clone()));
                Some(())
            })?;
        Some(rows)
    }

    pub(super) fn publish(&self, rows: Vec<(ResourceKeyHash, Record)>) {
        let Ok(mut batch) = self.batch.lock() else {
            return;
        };
        if batch.rows.len().saturating_add(rows.len()) > 10_000
            || batch.rows.try_reserve(rows.len()).is_err()
        {
            return;
        }
        rows.into_iter().for_each(|(key, row)| {
            let next = batch.bytes.saturating_add(row.as_bytes().len());
            if next <= MAX_BATCH_BYTES && !batch.rows.contains_key(&key) {
                batch.bytes = next;
                batch.rows.insert(key, row);
            }
        });
    }

    pub(super) fn take(&self, lease: &WorkLease, plan: &CallablePlan<'_>) -> Option<Record> {
        if plan.service_name() != "eventbridge" || lease.token().is_some() {
            return None;
        }
        let parent = lease.scope().parent()?;
        let expected = match plan.operation_name() {
            "DescribeRule" if self.rules => "AWS::Events::Rule",
            _ => return None,
        };
        if parent.kind.as_str() != expected || &parent.region != lease.scope().region() {
            return None;
        }
        let IdentityPlan::Arn(path) = plan.identity() else {
            return None;
        };
        let mut batch = self.batch.lock().ok()?;
        let row = batch.rows.remove(&parent.digest())?;
        batch.bytes = batch.bytes.saturating_sub(row.as_bytes().len());
        drop(batch);
        matches!(record::path_value(row.root(), path), Ok(Some(ValueRef::Text(arn))) if arn == parent.id.as_str()).then_some(row)
    }
}

fn first(lease: &WorkLease, operation: &str) -> bool {
    lease.scope().service().as_str() == "sfn"
        && lease.scope().operation().as_str() == operation
        && lease.token().is_none()
}
