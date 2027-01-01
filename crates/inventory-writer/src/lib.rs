#![cfg_attr(
    test,
    allow(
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
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]
#![forbid(unsafe_code)]
#![deny(unused_must_use)]

#[cfg(test)]
#[macro_use]
#[path = "../tests/support/checks.rs"]
mod checks;

mod admission;
mod backend;
mod batch;
mod commit;
mod error;
mod handle;
mod lane;
mod options;
mod owner;
mod producer;
mod standalone;
mod stats;
mod wrapper;

pub use backend::PageAck;
pub use error::WriterError;
pub use handle::WriterHandle;
pub use options::WriterOptions;
pub use producer::{CommitTicket, FinishTicket};
pub use stats::WriterStats;
pub use wrapper::BufferedFleetStore;

use inventory_engine::inventory::PgStore;
use std::{sync::Arc, time::Duration};

#[must_use = "close and drain the writer so all accepted work and worker tasks are settled"]
pub struct Writer {
    owner: owner::Owner,
    handle: WriterHandle,
}

impl Writer {
    pub fn start(store: Arc<PgStore>, options: WriterOptions) -> Result<Self, WriterError> {
        Self::start_checked(store, &options.checked()?)
    }

    pub fn start_standalone(
        store: Arc<PgStore>,
        isolated: &'static [(&'static str, &'static str)],
    ) -> Result<Self, WriterError> {
        Self::start_checked(store, &options::Options::standalone(isolated)?)
    }

    fn start_checked(store: Arc<PgStore>, options: &options::Options) -> Result<Self, WriterError> {
        let owner = owner::Owner::start(Arc::clone(&store), *options)?;
        let handle = WriterHandle {
            producer: owner.producer.clone(),
            store,
        };
        Ok(Self { owner, handle })
    }
    #[must_use]
    pub fn handle(&self) -> WriterHandle {
        self.handle.clone()
    }
    #[must_use]
    pub fn statistics(&self) -> WriterStats {
        self.handle.statistics()
    }
    pub fn close(&self) {
        self.owner.producer.close();
    }
    pub async fn drain(self, grace: Duration) -> Result<WriterStats, WriterError> {
        self.owner.drain(grace).await
    }
}

#[cfg(test)]
mod tests;
