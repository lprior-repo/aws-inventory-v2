use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Debug)]
pub struct CleanupFailure {
    pub database: String,
    pub reason: String,
}

#[derive(Clone)]
pub struct CleanupFailures(
    Arc<Mutex<Vec<CleanupFailure>>>,
    tokio::sync::watch::Sender<()>,
);

impl Default for CleanupFailures {
    fn default() -> Self {
        Self(Arc::default(), tokio::sync::watch::Sender::new(()))
    }
}

impl CleanupFailures {
    pub(crate) fn track(&self) -> tokio::sync::watch::Receiver<()> {
        self.1.subscribe()
    }

    pub async fn wait_for_cleanup(&self) {
        self.1.closed().await;
    }

    #[must_use]
    pub fn failures(&self) -> Vec<CleanupFailure> {
        self.lock().clone()
    }

    pub(crate) fn record(&self, database: &str, reason: impl ToString) {
        self.lock().push(CleanupFailure {
            database: database.into(),
            reason: reason.to_string(),
        });
    }

    fn lock(&self) -> MutexGuard<'_, Vec<CleanupFailure>> {
        match self.0.lock() {
            Ok(failures) => failures,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}
