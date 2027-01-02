use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use makepad_widgets::SignalToUI;

use super::model::EstateModel;
use super::{build_view_model, views::EstateView};
use crate::data::Estate;

struct Job {
    fingerprint: u64,
    estate: Arc<Estate>,
    view: EstateView,
}

struct Running {
    jobs: Sender<Job>,
    built: Receiver<EstateModel>,
}

#[derive(Default)]
pub(super) struct ViewWorker {
    running: Option<Running>,
    pending: Option<u64>,
    finished: Option<EstateModel>,
}

impl ViewWorker {
    pub fn submit(&mut self, estate: &Estate, view: EstateView, fingerprint: u64) -> bool {
        if self.pending == Some(fingerprint) {
            return true;
        }
        if self.running.is_none() {
            self.running = start();
        }
        let sent = self.running.as_ref().is_some_and(|running| {
            running.jobs.send(Job {
                fingerprint,
                estate: Arc::new(estate.clone()),
                view,
            }).is_ok()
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
                        self.finished = Some(model);
                        received = true;
                    }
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
        self.finished.take().filter(|model| model.fingerprint() == fingerprint)
    }
}

fn start() -> Option<Running> {
    let (jobs, recv) = channel();
    let (built, out) = channel();
    thread::Builder::new()
        .name("estate-view".to_owned())
        .spawn(move || run(&recv, &built, &SignalToUI::default()))
        .ok()
        .map(|_| Running { jobs, built: out })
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

    fn wait_for(worker: &mut ViewWorker, fingerprint: u64) -> Option<EstateModel> {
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
    fn a_newer_request_wins_over_an_older_model() {
        let mut worker = ViewWorker::default();
        assert!(worker.submit(&estate(3), EstateView::Estate, 1));
        assert!(worker.submit(&estate(4), EstateView::Containment, 2));
        let model = wait_for(&mut worker, 2).expect("latest model");
        assert_eq!(model.fingerprint(), 2);
        assert!(worker.take(1).is_none());
    }

    #[test]
    fn the_worker_returns_the_model_that_was_asked_for() {
        let mut worker = ViewWorker::default();
        assert!(worker.submit(&estate(3), EstateView::Estate, 42));
        let model = wait_for(&mut worker, 42).expect("finished model");
        assert_eq!(model.fingerprint(), 42);
        assert!(worker.take(42).is_none());
    }
}

fn run(jobs: &Receiver<Job>, built: &Sender<EstateModel>, signal: &SignalToUI) {
    while let Ok(job) = jobs.recv() {
        let model = build_view_model(&job.estate, job.view, job.fingerprint);
        if built.send(model).is_err() {
            return;
        }
        signal.set();
    }
}
