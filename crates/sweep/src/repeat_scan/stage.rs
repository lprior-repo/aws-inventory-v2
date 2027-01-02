use super::previous::{
    ChildFamily, HISTORY_OVERLAP_MS, ParentIdentity, ParentMatch, PreviousComplete,
};
use crate::change_history::{
    ChangeWindow, HistoryOutcome, HistoryReader, HistoryRuntime, HistoryScope, LookupEventsReader,
    evaluate_history,
};
use crate::execution::RuntimeContext;
use crate::execution::page::PageStage;
use crate::CredentialSource;
use inventory_core::catalog::runtime::CallablePlan;
use inventory_core::inventory::ScopeKey;
use inventory_engine::inventory::InventoryStore;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use tokio::sync::{Mutex as AsyncMutex, OnceCell};

pub const REPEAT_SCAN_UNCHANGED_DETAIL: &str =
    "Skipped: parent unchanged since previous complete scan";

type HistoryKey = (ChildFamily, String, String, String, String);

#[derive(Default)]
pub struct State {
    previous: AsyncMutex<Option<Option<PreviousComplete>>>,
    history: AsyncMutex<BTreeMap<HistoryKey, OnceCell<HistoryOutcome>>>,
    plan_fingerprint: Mutex<Option<[u8; 32]>>,
    bypass: Mutex<BTreeSet<ScopeKey>>,
}

impl State {
    pub fn store_plan_fingerprint(&self, fingerprint: [u8; 32]) {
        if let Ok(mut guard) = self.plan_fingerprint.lock() {
            *guard = Some(fingerprint);
        }
    }

    fn plan_fingerprint(&self) -> Option<[u8; 32]> {
        *self.plan_fingerprint.lock().ok()?
    }

    pub fn bypass_scope(&self, scope: &ScopeKey) {
        if let Ok(mut guard) = self.bypass.lock() {
            guard.insert(scope.clone());
        }
    }

    fn is_bypassed(&self, scope: &ScopeKey) -> bool {
        self.bypass
            .lock()
            .is_ok_and(|guard| guard.contains(scope))
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| i64::try_from(duration.as_millis()).unwrap_or(0))
        .unwrap_or(0)
}

async fn ensure_previous<S: InventoryStore>(
    context: &RuntimeContext<'_, '_, impl CredentialSource, S>,
) -> Option<PreviousComplete> {
    let mut guard = context.repeat_scan.previous.lock().await;
    if let Some(previous) = guard.as_ref() {
        return previous.clone();
    }
    let previous = match context
        .store
        .previous_complete_observations(&context.account)
        .await
    {
        Ok(snapshot) => snapshot.map(PreviousComplete::from_snapshot),
        Err(error) => {
            tracing::warn!(%error, "previous complete sweep could not be read; using full collection");
            None
        }
    };
    *guard = Some(previous.clone());
    previous
}

async fn ensure_history<S: InventoryStore>(
    context: &RuntimeContext<'_, '_, impl CredentialSource, S>,
    previous: &PreviousComplete,
    family: ChildFamily,
    region: &str,
    service: &str,
    operation: &str,
) -> HistoryOutcome {
    let key = history_key(family, region, context.account.as_str(), service, operation);
    let mut guard = context.repeat_scan.history.lock().await;
    let cell = guard.entry(key).or_default();
    if let Some(history) = cell.get() {
        return history.clone();
    }
    let window = ChangeWindow {
        since_ms: previous.window_since_ms(),
        until_ms: now_ms(),
        overlap_ms: HISTORY_OVERLAP_MS,
    };
    let history = match LookupEventsReader::new(
        HistoryRuntime {
            catalog: context.bootstrap.catalog,
            context: context.bootstrap.client,
            executor: context.bootstrap.executor,
            metrics: context.bootstrap.metrics,
        },
        HistoryScope {
            account: context.account.as_str().to_owned(),
            region: region.to_owned(),
        },
    ) {
        Ok(reader) => match reader
            .read_for(
                window,
                family.event_source(),
                family.parent_kind(),
                &family.known_event_names(),
            )
            .await
        {
            Ok(events) => evaluate_history(window, events, &family.known_event_names()),
            Err(error) => HistoryOutcome::ForceFullRead(error),
        },
        Err(error) => HistoryOutcome::ForceFullRead(error),
    };
    cell.get_or_init(|| async { history }).await.clone()
}

fn history_key(
    family: ChildFamily,
    region: &str,
    account: &str,
    service: &str,
    operation: &str,
) -> HistoryKey {
    (
        family,
        region.to_owned(),
        account.to_owned(),
        service.to_owned(),
        operation.to_owned(),
    )
}

fn needs_full_read(previous: &PreviousComplete, history: &HistoryOutcome, scope: &ScopeKey, family: ChildFamily) -> bool {
    let Some(parent_key) = scope.parent() else { return true };
    let parent = ParentIdentity::from_resource_key(parent_key);
    match history {
        HistoryOutcome::ForceFullRead(_) => true,
        HistoryOutcome::Complete(events) => previous.is_new(scope) || events.iter().any(|event| parent.match_event(family, event) != ParentMatch::Unchanged),
    }
}

pub async fn repeat_scan_stage<S: InventoryStore>(
    context: &RuntimeContext<'_, '_, impl CredentialSource, S>,
    lease: &inventory_engine::inventory::WorkLease,
    plan: &CallablePlan<'_>,
) -> Option<PageStage> {
    let family = ChildFamily::for_scope(plan.service_name(), plan.operation_name())?;
    if !ChildFamily::history_covers_child_changes(plan.service_name(), plan.operation_name())
        || !ChildFamily::is_child_scope(lease.scope())
        || context.repeat_scan.is_bypassed(lease.scope())
    {
        return None;
    }
    let previous = ensure_previous(context).await?;
    if !previous.compatible(context.repeat_scan.plan_fingerprint())
        || !previous.is_complete()
        || !previous.is_fresh(now_ms())
    {
        return None;
    }
    let history = ensure_history(
        context,
        &previous,
        family,
        lease.scope().region().as_str(),
        plan.service_name(),
        plan.operation_name(),
    )
    .await;
    let changed = needs_full_read(&previous, &history, lease.scope(), family);
    if changed {
        return None;
    }
    let observed_at_ms = previous.reusable_observed_at(lease.scope(), now_ms())?;
    Some(PageStage::CarryForward {
        previous_sweep: previous.sweep_id,
        observed_at_ms,
        detail: Some(REPEAT_SCAN_UNCHANGED_DETAIL),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::change_history::{
        ChangeEvent, ChangeWindow, EventName, HistoryError, ParentRef, evaluate_history,
    };
    use inventory_core::inventory::{AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId};
    use inventory_engine::inventory::{CompletedSweep, SweepId};

    pub(super) fn scope(service: &str, operation: &str, parent: ResourceKey) -> ScopeKey {
        ScopeKey::new(AccountId::parse("123456789012").unwrap(), Region::parse("us-east-1").unwrap(), ServiceId::parse(service).unwrap(), OperationId::parse(operation).unwrap(), Some(parent)).unwrap()
    }
    pub(super) fn parent_key(id: &str) -> ResourceKey {
        ResourceKey { account: AccountId::parse("123456789012").unwrap(), region: Region::parse("us-east-1").unwrap(), kind: Kind::parse("AWS::Lambda::Function").unwrap(), id: ResourceId::parse(id).unwrap() }
    }
    fn scope_no_parent(service: &str, operation: &str) -> ScopeKey {
        ScopeKey::new(AccountId::parse("123456789012").unwrap(), Region::parse("us-east-1").unwrap(), ServiceId::parse(service).unwrap(), OperationId::parse(operation).unwrap(), None).unwrap()
    }
    pub(super) fn previous() -> PreviousComplete {
        PreviousComplete::from_snapshot(CompletedSweep { sweep_id: SweepId::new("prev".to_owned()).unwrap(), started_at_ms: 1_000, authority_fingerprint: [7; 32], observations: vec![(scope("lambda", "ListAliases", parent_key("fn-1")), 1_000)] })
    }
    #[test]
    fn history_records_to_carry_or_full_read() {
        let prev = previous();
        let window = ChangeWindow { since_ms: prev.window_since_ms(), until_ms: 2_000_000, overlap_ms: 900_000 };
        let changed = evaluate_history(window, vec![ChangeEvent { name: EventName("CreateFunction".to_owned()), parent: ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: "fn-1".to_owned() }, occurred_at_ms: 1_500, failed: false }], &ChildFamily::Lambda.known_event_names());
        assert!(needs_full_read(&prev, &changed, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
        let empty = evaluate_history(window, vec![], &ChildFamily::Lambda.known_event_names());
        assert!(!needs_full_read(&prev, &empty, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
    }
    #[test]
    fn parentless_scope_needs_full_read() {
        let prev = previous();
        let empty = evaluate_history(ChangeWindow { since_ms: prev.window_since_ms(), until_ms: 2_000_000, overlap_ms: 900_000 }, vec![], &ChildFamily::Lambda.known_event_names());
        assert!(needs_full_read(&prev, &empty, &scope_no_parent("lambda", "ListAliases"), ChildFamily::Lambda));
    }
    #[test]
    fn force_full_read_needs_full_read() {
        let prev = previous();
        let outcome = HistoryOutcome::ForceFullRead(HistoryError::Truncated);
        assert!(needs_full_read(&prev, &outcome, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
    }
    #[test]
    fn change_landing_after_previous_until_is_picked_up_by_next_scan() {
        let prev = previous();
        let window = ChangeWindow { since_ms: prev.window_since_ms(), until_ms: 2_000_000, overlap_ms: 900_000 };
        let changed = evaluate_history(window, vec![ChangeEvent { name: EventName("CreateFunction".to_owned()), parent: ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: "fn-1".to_owned() }, occurred_at_ms: 1_500, failed: false }], &ChildFamily::Lambda.known_event_names());
        assert!(needs_full_read(&prev, &changed, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
    }
    #[test]
    fn two_scans_second_window_catches_change_after_first_until() {
        let first = previous();
        let first_window = ChangeWindow { since_ms: first.window_since_ms(), until_ms: 2_000, overlap_ms: 900_000 };
        let event = ChangeEvent { name: EventName("CreateFunction".to_owned()), parent: ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: "fn-1".to_owned() }, occurred_at_ms: 1_500, failed: false };
        let first_outcome = evaluate_history(first_window, vec![event.clone()], &ChildFamily::Lambda.known_event_names());
        assert!(matches!(first_outcome, HistoryOutcome::Complete(_)));
        let second = PreviousComplete::from_snapshot(CompletedSweep { sweep_id: SweepId::new("prev2".to_owned()).unwrap(), started_at_ms: 1_000, authority_fingerprint: [7; 32], observations: vec![(scope("lambda", "ListAliases", parent_key("fn-1")), 1_000)] });
        let second_window = ChangeWindow { since_ms: second.window_since_ms(), until_ms: 3_000_000, overlap_ms: 900_000 };
        let second_outcome = evaluate_history(second_window, vec![event], &ChildFamily::Lambda.known_event_names());
        assert!(needs_full_read(&second, &second_outcome, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
    }
    #[test]
    fn history_key_differs_by_account() {
        assert_ne!(history_key(ChildFamily::Lambda, "us-east-1", "123456789012", "lambda", "ListAliases"), history_key(ChildFamily::Lambda, "us-east-1", "210987654321", "lambda", "ListAliases"));
        assert_eq!(history_key(ChildFamily::Lambda, "us-east-1", "123456789012", "lambda", "ListAliases"), history_key(ChildFamily::Lambda, "us-east-1", "123456789012", "lambda", "ListAliases"));
    }
    #[test]
    fn history_key_differs_by_region() {
        assert_ne!(history_key(ChildFamily::Lambda, "us-east-1", "123456789012", "lambda", "ListAliases"), history_key(ChildFamily::Lambda, "eu-west-1", "123456789012", "lambda", "ListAliases"));
    }
    #[test]
    fn history_key_differs_by_service_operation() {
        assert_ne!(history_key(ChildFamily::Lambda, "us-east-1", "123456789012", "lambda", "ListAliases"), history_key(ChildFamily::Lambda, "us-east-1", "123456789012", "lambda", "ListVersionsByFunction"));
    }
    #[test]
    fn previous_observed_at_exact_requires_exact_scope() {
        let prev = previous();
        assert_eq!(prev.previous_observed_at_exact(&scope("lambda", "ListAliases", parent_key("fn-1"))), Some(1_000));
        assert_eq!(prev.previous_observed_at_exact(&scope("lambda", "ListVersionsByFunction", parent_key("fn-1"))), None);
        assert_eq!(prev.previous_observed_at_exact(&scope("lambda", "ListAliases", parent_key("fn-2"))), None);
    }
    #[test]
    fn delete_event_forces_full_read() {
        let prev = previous();
        let window = ChangeWindow { since_ms: prev.window_since_ms(), until_ms: 2_000_000, overlap_ms: 900_000 };
        let deleted = evaluate_history(window, vec![ChangeEvent { name: EventName("DeleteFunction".to_owned()), parent: ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: "fn-1".to_owned() }, occurred_at_ms: 1_500, failed: false }], &ChildFamily::Lambda.known_event_names());
        assert!(needs_full_read(&prev, &deleted, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
    }
    #[test]
    fn scope_unknown_to_previous_needs_full_read() {
        let prev = previous();
        let empty = evaluate_history(ChangeWindow { since_ms: prev.window_since_ms(), until_ms: 2_000_000, overlap_ms: 900_000 }, vec![], &ChildFamily::Lambda.known_event_names());
        assert!(needs_full_read(&prev, &empty, &scope("lambda", "ListAliases", parent_key("fn-2")), ChildFamily::Lambda));
    }
}

#[cfg(test)]
mod region_tests {
    use super::*;
    use super::tests::{parent_key, previous, scope};
    use crate::change_history::{ChangeEvent, ChangeWindow, EventName, HistoryError, ParentRef, evaluate_history};

    fn window() -> ChangeWindow {
        ChangeWindow { since_ms: 1_000, until_ms: 2_000_000, overlap_ms: 900_000 }
    }

    fn event(id: &str, at_ms: i64) -> ChangeEvent {
        ChangeEvent { name: EventName("CreateFunction".to_owned()), parent: ParentRef { kind: "AWS::Lambda::Function".to_owned(), id: id.to_owned() }, occurred_at_ms: at_ms, failed: false }
    }

    #[test]
    fn two_regions_change_only_in_second() {
        let prev = previous();
        let first = evaluate_history(window(), vec![], &ChildFamily::Lambda.known_event_names());
        assert!(!needs_full_read(&prev, &first, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
        let second = evaluate_history(window(), vec![event("fn-2", 1_500)], &ChildFamily::Lambda.known_event_names());
        assert!(needs_full_read(&prev, &second, &scope("lambda", "ListAliases", parent_key("fn-2")), ChildFamily::Lambda));
        assert!(!needs_full_read(&prev, &second, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
    }

    #[test]
    fn failed_lookup_events_forces_full_read_only_in_that_region() {
        let prev = previous();
        let failed = HistoryOutcome::ForceFullRead(HistoryError::Unreadable);
        assert!(needs_full_read(&prev, &failed, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
        let empty = evaluate_history(window(), vec![], &ChildFamily::Lambda.known_event_names());
        assert!(!needs_full_read(&prev, &empty, &scope("lambda", "ListAliases", parent_key("fn-1")), ChildFamily::Lambda));
    }
}
