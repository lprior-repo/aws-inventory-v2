use super::previous::{ChildFamily, ParentIdentity, PreviousComplete};
use crate::change_history::{
    ChangeWindow, HistoryOutcome, HistoryReader, LookupEventsReader, evaluate_history,
};
use crate::execution::RuntimeContext;
use crate::execution::page::PageStage;
use crate::CredentialSource;
use inventory_core::catalog::runtime::CallablePlan;
use inventory_core::inventory::ScopeKey;
use inventory_engine::inventory::InventoryStore;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

pub const REPEAT_SCAN_UNCHANGED_DETAIL: &str =
    "Skipped: parent unchanged since previous complete scan";

#[derive(Default)]
pub struct State {
    previous: Mutex<Option<Option<PreviousComplete>>>,
    history: Mutex<BTreeMap<ChildFamily, HistoryOutcome>>,
    plan_fingerprint: Mutex<Option<[u8; 32]>>,
    bypass: Mutex<BTreeSet<ScopeKey>>,
}

impl State {
    fn previous_clone(&self) -> Option<Option<PreviousComplete>> {
        self.previous.lock().ok()?.clone()
    }

    fn store_previous(&self, previous: Option<PreviousComplete>) {
        if let Ok(mut guard) = self.previous.lock() {
            *guard = Some(previous);
        }
    }

    fn history_clone(&self, family: ChildFamily) -> Option<HistoryOutcome> {
        self.history.lock().ok()?.get(&family).cloned()
    }

    fn store_history(&self, family: ChildFamily, history: HistoryOutcome) {
        if let Ok(mut guard) = self.history.lock() {
            guard.insert(family, history);
        }
    }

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
    if let Some(previous) = context.repeat_scan.previous_clone() {
        return previous;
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
    context.repeat_scan.store_previous(previous.clone());
    previous
}

async fn ensure_history<S: InventoryStore>(
    context: &RuntimeContext<'_, '_, impl CredentialSource, S>,
    previous: &PreviousComplete,
    family: ChildFamily,
) -> HistoryOutcome {
    if let Some(history) = context.repeat_scan.history_clone(family) {
        return history;
    }
    let window = ChangeWindow {
        since_ms: previous.watermark_ms,
        until_ms: now_ms(),
        overlap_ms: 300_000,
    };
    let history = match LookupEventsReader::new(
        context.bootstrap.catalog,
        context.bootstrap.client,
        "cloudtrail",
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
    context
        .repeat_scan
        .store_history(family, history.clone());
    history
}

pub async fn repeat_scan_stage<S: InventoryStore>(
    context: &RuntimeContext<'_, '_, impl CredentialSource, S>,
    lease: &inventory_engine::inventory::WorkLease,
    plan: &CallablePlan<'_>,
) -> Option<PageStage> {
    let family = ChildFamily::for_scope(plan.service_name(), plan.operation_name())?;
    if !ChildFamily::is_child_scope(lease.scope())
        || context.repeat_scan.is_bypassed(lease.scope())
    {
        return None;
    }
    let previous = ensure_previous(context).await?;
    if !previous.compatible(context.repeat_scan.plan_fingerprint()) {
        return None;
    }
    let history = ensure_history(context, &previous, family).await;
    let parent_key = lease.scope().parent()?;
    let parent = ParentIdentity::from_resource_key(parent_key);
    let changed = match &history {
        HistoryOutcome::ForceFullRead(_) => true,
        HistoryOutcome::Complete(events) => {
            previous.is_new(lease.scope())
                || events
                    .iter()
                    .any(|event| parent.matches(family, event))
        }
    };
    if changed {
        return None;
    }
    Some(PageStage::CarryForward {
        previous_sweep: previous.sweep_id,
        observed_at_ms: now_ms(),
        detail: Some(REPEAT_SCAN_UNCHANGED_DETAIL),
    })
}
