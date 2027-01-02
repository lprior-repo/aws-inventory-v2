use super::previous::{ChildFamily, ParentIdentity, PreviousComplete};
use crate::change_history::{
    ChangeWindow, HistoryOutcome, HistoryReader, LookupEventsReader, decide, evaluate_history,
};
use crate::execution::RuntimeContext;
use crate::execution::page::PageStage;
use crate::CredentialSource;
use inventory_core::catalog::runtime::CallablePlan;
use inventory_core::inventory::ScopeOutcome as StoredOutcome;
use inventory_engine::inventory::{InventoryStore, WorkLease};
use std::sync::Mutex;

pub const REPEAT_SCAN_UNCHANGED_DETAIL: &str =
    "Skipped: parent unchanged since previous complete scan";

#[derive(Default)]
pub struct State {
    previous: Mutex<Option<PreviousComplete>>,
    history: Mutex<Option<HistoryOutcome>>,
}

impl State {
    #[must_use]
    pub fn previous_clone(&self) -> Option<PreviousComplete> {
        self.previous.lock().ok()?.clone()
    }

    pub fn store_previous(&self, previous: PreviousComplete) {
        if let Ok(mut guard) = self.previous.lock() {
            *guard = Some(previous);
        }
    }

    #[must_use]
    pub fn history_clone(&self) -> Option<HistoryOutcome> {
        self.history.lock().ok()?.clone()
    }

    pub fn store_history(&self, history: HistoryOutcome) {
        if let Ok(mut guard) = self.history.lock() {
            *guard = Some(history);
        }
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
) -> PreviousComplete {
    if let Some(previous) = context.repeat_scan.previous_clone() {
        return previous;
    }
    let previous = match context
        .store
        .previous_complete_observations(&context.account)
        .await
    {
        Ok(rows) => PreviousComplete::from_rows(rows),
        Err(_) => PreviousComplete::default(),
    };
    context.repeat_scan.store_previous(previous.clone());
    previous
}

async fn ensure_history<S: InventoryStore>(
    context: &RuntimeContext<'_, '_, impl CredentialSource, S>,
    previous: &PreviousComplete,
    family: ChildFamily,
) -> HistoryOutcome {
    if let Some(history) = context.repeat_scan.history_clone() {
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
        Ok(reader) => match reader.read(window).await {
            Ok(events) => evaluate_history(window, events, &family.known_event_names()),
            Err(error) => HistoryOutcome::ForceFullRead(error),
        },
        Err(error) => HistoryOutcome::ForceFullRead(error),
    };
    context.repeat_scan.store_history(history.clone());
    history
}

pub async fn repeat_scan_stage<S: InventoryStore>(
    context: &RuntimeContext<'_, '_, impl CredentialSource, S>,
    lease: &WorkLease,
    plan: &CallablePlan<'_>,
) -> Option<PageStage> {
    let family = ChildFamily::for_scope(plan.service_name(), plan.operation_name())?;
    if !ChildFamily::is_child_scope(lease.scope()) {
        return None;
    }
    let previous = ensure_previous(context).await;
    if previous.is_empty() {
        return None;
    }
    let history = ensure_history(context, &previous, family).await;
    let parent_key = lease.scope().parent()?;
    let parent = ParentIdentity::from_resource_key(parent_key);
    let parent_is_new = previous.is_new(lease.scope());
    match decide(&history, &parent.as_parent_ref(), parent_is_new) {
        crate::change_history::ReadDecision::Read => None,
        crate::change_history::ReadDecision::Skip(_) => Some(PageStage::FinalizeAt {
            outcome: StoredOutcome::Unobserved,
            detail: Some(REPEAT_SCAN_UNCHANGED_DETAIL),
            observed_at_ms: previous
                .previous_observed_at(lease.scope())
                .unwrap_or(previous.watermark_ms),
        }),
    }
}
