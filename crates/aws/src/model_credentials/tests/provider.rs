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

use aws_credential_types::{
    Credentials,
    provider::{ProvideCredentials, error::CredentialsError, future},
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Clone, Debug)]
pub(super) enum Mode {
    Success(Credentials),
    Failure,
    InvalidConfiguration,
}

#[derive(Clone, Debug)]
pub(super) struct TestProvider {
    mode: Mode,
    calls: Arc<AtomicUsize>,
    pub active: Arc<AtomicUsize>,
    pub started: Arc<tokio::sync::Notify>,
    pub release: Arc<tokio::sync::Semaphore>,
    blocked: bool,
}

impl TestProvider {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            calls: Arc::new(AtomicUsize::new(0)),
            active: Arc::new(AtomicUsize::new(0)),
            started: Arc::new(tokio::sync::Notify::new()),
            release: Arc::new(tokio::sync::Semaphore::new(0)),
            blocked: false,
        }
    }
    pub fn blocked(mode: Mode) -> Self {
        Self {
            blocked: true,
            ..Self::new(mode)
        }
    }
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

struct Active(Arc<AtomicUsize>);
impl Drop for Active {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl ProvideCredentials for TestProvider {
    fn provide_credentials<'a>(&'a self) -> future::ProvideCredentials<'a>
    where
        Self: 'a,
    {
        future::ProvideCredentials::new(async {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.active.fetch_add(1, Ordering::SeqCst);
            let _active = Active(Arc::clone(&self.active));
            self.started.notify_one();
            if self.blocked {
                self.release
                    .acquire()
                    .await
                    .map_err(|_| CredentialsError::provider_error("test gate closed"))?
                    .forget();
            }
            match &self.mode {
                Mode::Success(value) => Ok(value.clone()),
                Mode::Failure => Err(CredentialsError::provider_error(
                    "private-provider-material",
                )),
                Mode::InvalidConfiguration => Err(CredentialsError::invalid_configuration(
                    "private-provider-material",
                )),
            }
        })
    }
}
