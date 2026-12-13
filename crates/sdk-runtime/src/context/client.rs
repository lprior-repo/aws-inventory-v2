use super::{Any, Mutex, OnceLock, SdkServiceError};
use std::sync::Condvar;
use tokio::sync::watch;

/// One cell per logical client. The hot path reads only the immutable value.
/// Waiters may be synchronous builders or async discovery callers.
#[derive(Default)]
pub(super) struct ClientCell {
    value: OnceLock<Box<dyn Any + Send + Sync>>,
    owner: Mutex<Option<Owner>>,
    ordinary: Condvar,
}

struct Owner {
    discovery: bool,
    changed: watch::Sender<()>,
}

pub(super) enum Claim<'a, T> {
    Cached(T),
    Leader(Guard<'a>),
    Waiter(watch::Receiver<()>),
}

pub(super) struct Guard<'a>(&'a ClientCell);

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        let owner = self
            .0
            .owner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        self.0.ordinary.notify_all();
        // Failure, panic and cancellation also release ownership for a retry.
        if let Some(owner) = owner {
            owner.changed.send_replace(());
        }
    }
}

impl Guard<'_> {
    pub(super) fn publish<T: Clone + Send + Sync + 'static>(
        self,
        value: T,
    ) -> Result<T, SdkServiceError> {
        self.0
            .value
            .set(Box::new(value))
            .map_err(|_| SdkServiceError::internal("duplicate SDK client publication"))?;
        self.0.cached()
    }
}

impl ClientCell {
    fn cached<T: Clone + 'static>(&self) -> Result<T, SdkServiceError> {
        self.value
            .get()
            .and_then(|v| v.downcast_ref::<T>())
            .cloned()
            .ok_or_else(|| SdkServiceError::internal("SDK client cache type mismatch"))
    }

    pub(super) fn claim<T: Clone + 'static>(
        &self,
        discovery: bool,
    ) -> Result<Claim<'_, T>, SdkServiceError> {
        if self.value.get().is_some() {
            return self.cached().map(Claim::Cached);
        }
        let mut owner = self
            .owner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if self.value.get().is_some() {
                drop(owner);
                return self.cached().map(Claim::Cached);
            }
            let Some(active) = &*owner else {
                *owner = Some(Owner {
                    discovery,
                    changed: watch::Sender::new(()),
                });
                return Ok(Claim::Leader(Guard(self)));
            };
            if discovery {
                return Ok(Claim::Waiter(active.changed.subscribe()));
            }
            if active.discovery {
                // Blocking a Tokio worker on its own discovery future can deadlock.
                return Err(SdkServiceError::internal(
                    "SDK client discovery is still in progress",
                ));
            }
            owner = self
                .ordinary
                .wait(owner)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}
