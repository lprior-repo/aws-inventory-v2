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
        let deadline = match Instant::now().checked_add(grace) {
            Some(deadline) => deadline,
            None => Instant::now(),
        };
        let cleanup = match grace.checked_div(10) {
            Some(cleanup) => cleanup.min(Duration::from_millis(50)),
            None => Duration::ZERO,
        };
        let drain_until = match deadline.checked_sub(cleanup) {
            Some(until) => until,
            None => deadline,
        };
        let (mut failures, expired) = self.join_workers_until(drain_until).await;
        if expired {
            self.tasks.abort_all();
        }
        failures = self.collect_remaining(deadline, failures).await;
        let unsettled_workers = self.tasks.len();
        self.drained = unsettled_workers == 0;
        let statistics = self.producer.statistics();
        if expired || failures > 0 {
            return Err(shutdown_report(
                expired,
                failures,
                unsettled_workers,
                &statistics,
            ));
        }
        Ok(statistics)
    }

    async fn collect_remaining(&mut self, deadline: Instant, mut failures: u8) -> u8 {
        while let Ok(Some(result)) = timeout_at(deadline, self.tasks.join_next()).await {
            if !matches!(result, Ok(Ok(()))) {
                failures = failures.saturating_add(1);
            }
        }
        failures
    }

    async fn join_workers_until(&mut self, drain_until: Instant) -> (u8, bool) {
        let mut failures = 0_u8;
        while !self.tasks.is_empty() {
            match timeout_at(drain_until, self.tasks.join_next()).await {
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
                Err(_) => return (failures, true),
            }
        }
        (failures, false)
    }
}

fn shutdown_report(
    deadline_exceeded: bool,
    failed_workers: u8,
    unsettled_workers: usize,
    statistics: &WriterStats,
) -> WriterError {
    WriterError::Shutdown {
        deadline_exceeded,
        failed_workers,
        unsettled_workers,
        statistics: Box::new(*statistics),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{Mode, TestResult, actor, options};

    #[test]
    fn shutdown_report_preserves_statistics_and_message() -> TestResult {
        let statistics = WriterStats {
            accepted_pages: 12,
            committed_pages: 7,
            queued_commands: 5,
            ..WriterStats::default()
        };
        let report = shutdown_report(true, 3, 2, &statistics);
        check_eq!(
            report.to_string(),
            "group writer shutdown failed: deadline_exceeded=true, failed_workers=3, unsettled_workers=2"
        );
        match report {
            WriterError::Shutdown {
                deadline_exceeded,
                failed_workers,
                unsettled_workers,
                statistics: reported,
            } => {
                check!(deadline_exceeded);
                check_eq!(failed_workers, 3);
                check_eq!(unsettled_workers, 2);
                check_eq!(*reported, statistics);
            }
            _ => return Err("expected shutdown report".into()),
        }
        let exhausted = shutdown_report(false, u8::MAX, 0, &statistics);
        check_eq!(
            exhausted.to_string(),
            "group writer shutdown failed: deadline_exceeded=false, failed_workers=255, unsettled_workers=0"
        );
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn shutdown_reports_a_worker_still_inside_poll_at_the_deadline() -> TestResult {
        let (mut owner, backend) = actor(Mode::Success, 0, options(1))?;
        let retained = Arc::clone(&backend);
        let (started, ready) = tokio::sync::oneshot::channel();
        let (release, wait) = std::sync::mpsc::channel();
        let (finished, stopped) = tokio::sync::oneshot::channel();
        owner.tasks.spawn(async move {
            started.send(()).map_err(|_| "start receiver dropped")?;
            wait.recv_timeout(Duration::from_secs(3))
                .map_err(|_| "release not received")?;
            drop(retained);
            finished.send(()).map_err(|_| "finish receiver dropped")?;
            Ok(())
        });
        ready.await?;
        let drained = owner.drain(Duration::from_millis(100)).await;
        check!(matches!(
            drained,
            Err(WriterError::Shutdown {
                deadline_exceeded: true,
                unsettled_workers: 1,
                ..
            })
        ));
        check!(Arc::strong_count(&backend) >= 2);
        release.send(())?;
        stopped.await?;
        check_eq!(Arc::strong_count(&backend), 1);
        Ok(())
    }
}
