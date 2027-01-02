use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use makepad_widgets::SignalToUI;

use super::model::EstateModel;
use super::{EstateDisplayOptions, build_display_model};
use crate::data::Estate;

pub(super) const INLINE_LAYOUT_NODES: usize = 2_000;

struct Job {
    fingerprint: u64,
    estate: Estate,
    options: EstateDisplayOptions,
}

struct Running {
    jobs: Sender<Job>,
    built: Receiver<EstateModel>,
}

#[derive(Default)]
pub(super) struct LayoutWorker {
    running: Option<Running>,
    pending: Option<u64>,
    finished: Option<EstateModel>,
}

impl LayoutWorker {
    pub fn submit(
        &mut self,
        estate: &Estate,
        options: EstateDisplayOptions,
        fingerprint: u64,
    ) -> bool {
        if self.pending == Some(fingerprint) {
            return true;
        }
        if self.running.is_none() {
            self.running = start();
        }
        let sent = self.running.as_ref().is_some_and(|running| {
            running
                .jobs
                .send(Job {
                    fingerprint,
                    estate: estate.clone(),
                    options,
                })
                .is_ok()
        });
        self.pending = sent.then_some(fingerprint);
        sent
    }

    pub fn collect(&mut self) -> bool {
        let Some(running) = &self.running else {
            return false;
        };
        let mut received = false;
        loop {
            match running.built.try_recv() {
                Ok(model) => {
                    if self.pending == Some(model.fingerprint()) {
                        self.pending = None;
                    }
                    self.finished = Some(model);
                    received = true;
                }
                Err(TryRecvError::Empty) => return received,
                Err(TryRecvError::Disconnected) => {
                    self.running = None;
                    self.pending = None;
                    return true;
                }
            }
        }
    }

    pub fn take(&mut self, fingerprint: u64) -> Option<EstateModel> {
        self.collect();
        self.finished
            .take()
            .filter(|model| model.fingerprint() == fingerprint)
    }
}

fn start() -> Option<Running> {
    let (job_sender, job_receiver) = channel();
    let (built_sender, built_receiver) = channel();
    thread::Builder::new()
        .name("estate-layout".to_owned())
        .spawn(move || run(&job_receiver, &built_sender, &SignalToUI::default()))
        .ok()
        .map(|_| Running {
            jobs: job_sender,
            built: built_receiver,
        })
}

fn run(jobs: &Receiver<Job>, built: &Sender<EstateModel>, signal: &SignalToUI) {
    while let Ok(first) = jobs.recv() {
        let job = jobs.try_iter().last().unwrap_or(first);
        let model = build_display_model(&job.estate, job.options, job.fingerprint);
        if built.send(model).is_err() {
            return;
        }
        signal.set();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Row;
    use std::time::{Duration, Instant};

    fn estate(count: usize) -> Estate {
        Estate {
            nodes: (0..count)
                .map(|index| Row {
                    kind: "AWS::S3::Bucket".to_owned(),
                    id: format!("bucket-{index}"),
                    key: format!("AWS::S3::Bucket/bucket-{index}"),
                    ..Row::default()
                })
                .collect::<Vec<_>>()
                .into(),
            ..Estate::default()
        }
    }

    fn submit(worker: &mut LayoutWorker, count: usize, fingerprint: u64) -> bool {
        worker.submit(
            &estate(count),
            EstateDisplayOptions::new(false, false, fingerprint),
            fingerprint,
        )
    }

    fn wait_for(worker: &mut LayoutWorker, fingerprint: u64) -> Option<EstateModel> {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if let Some(model) = worker.take(fingerprint) {
                return Some(model);
            }
            thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[test]
    fn the_worker_returns_the_map_that_was_asked_for() {
        let mut worker = LayoutWorker::default();
        assert!(submit(&mut worker, 3, 42));
        let model = wait_for(&mut worker, 42).expect("finished map");
        assert_eq!(model.fingerprint(), 42);
        assert_eq!(model.layout().node_count(), 3);
        assert!(worker.take(42).is_none());
    }

    #[test]
    fn a_newer_request_wins_over_an_older_map() {
        let mut worker = LayoutWorker::default();
        assert!(submit(&mut worker, 3, 1));
        assert!(submit(&mut worker, 4, 2));
        let model = wait_for(&mut worker, 2).expect("latest map");
        assert_eq!(model.layout().node_count(), 4);
        assert!(worker.take(1).is_none());
    }

    #[test]
    fn returning_to_an_earlier_map_builds_it_again() {
        let mut worker = LayoutWorker::default();
        assert!(submit(&mut worker, 3, 1));
        assert!(submit(&mut worker, 4, 2));
        assert!(submit(&mut worker, 3, 1));
        let model = wait_for(&mut worker, 1).expect("earlier map");
        assert_eq!(model.layout().node_count(), 3);
    }
}
