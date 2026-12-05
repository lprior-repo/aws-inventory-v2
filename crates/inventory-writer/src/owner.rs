use std::{sync::Arc, time::Duration};

use tokio::{
    sync::{Semaphore, mpsc},
    task::JoinSet,
    time::{Instant, timeout_at},
};
use tokio_util::sync::CancellationToken;

use crate::{
    WriterError, WriterStats,
    admission::Lane,
    backend::Backend,
    lane,
    options::Options,
    producer::{Producer, Shared},
    stats::Counters,
};

pub(crate) struct Owner {
    pub producer: Producer,
    tasks: JoinSet<Result<(), &'static str>>,
    drained: bool,
}

impl Owner {
    pub fn start<B: Backend>(backend: Arc<B>, options: Options) -> Result<Self, WriterError> {
        tokio::runtime::Handle::try_current().map_err(|_| WriterError::Runtime)?;
        let shared = Arc::new(Shared {
            options,
            bytes: Arc::new(Semaphore::new(options.max_pending_bytes)),
            closing: CancellationToken::new(),
            counters: Arc::new(Counters::default()),
            account_barriers: std::sync::Mutex::new(std::collections::HashMap::new()),
        });
        let mut tasks = JoinSet::new();
        let mut lanes = Vec::with_capacity(options.lanes);
        for _ in 0..options.lanes {
            let (sender, receiver) = mpsc::channel(options.queue_pages);
            lanes.push(Lane::new(sender));
            tasks.spawn(lane::run(
                Arc::clone(&backend),
                receiver,
                Arc::clone(&shared),
            ));
        }
        Ok(Self {
            producer: Producer {
                shared,
                lanes: Arc::from(lanes),
            },
            tasks,
            drained: false,
        })
    }

    pub async fn drain(mut self, grace: Duration) -> Result<WriterStats, WriterError> {
        self.producer.close();
        let deadline = Instant::now()
            .checked_add(grace)
            .unwrap_or_else(Instant::now);
        let mut failures = 0_u8;
        let mut expired = false;
        while !self.tasks.is_empty() {
            match timeout_at(deadline, self.tasks.join_next()).await {
                Ok(Some(Ok(Ok(())))) => {}
                Ok(Some(Ok(Err(reason)))) => {
                    tracing::error!(reason, "group writer worker stopped unexpectedly");
                    failures = failures.saturating_add(1);
                }
                Ok(Some(Err(error))) => {
                    tracing::error!(
                        cancelled = error.is_cancelled(),
                        panicked = error.is_panic(),
                        "group writer worker join failed"
                    );
                    failures = failures.saturating_add(1);
                }
                Ok(None) => break,
                Err(_) => {
                    expired = true;
                    break;
                }
            }
        }
        if expired {
            self.tasks.abort_all();
        }
        while let Some(result) = self.tasks.join_next().await {
            if !matches!(result, Ok(Ok(()))) {
                failures = failures.saturating_add(1);
            }
        }
        self.drained = true;
        let statistics = self.producer.statistics();
        if expired || failures > 0 {
            return Err(WriterError::Shutdown {
                deadline_exceeded: expired,
                failed_workers: failures,
                statistics: Box::new(statistics),
            });
        }
        Ok(statistics)
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        if !self.drained {
            self.producer.close();
            self.tasks.abort_all();
        }
    }
}
