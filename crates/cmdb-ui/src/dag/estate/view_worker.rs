use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use makepad_widgets::SignalToUI;

use super::model::EstateModel;
use super::{build_view_model, views::EstateView};
use crate::data::Estate;

struct Job {
    fingerprint: u64,
    estate: Estate,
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
                estate: estate.clone(),
                view,
            }).is_ok()
        });
        self.pending = sent.then_some(fingerprint);
        sent
    }

    pub fn take(&mut self, fingerprint: u64) -> Option<EstateModel> {
        if self.pending == Some(fingerprint) {
            self.finished.take()
        } else {
            None
        }
    }
}

fn start() -> Option<Running> {
    let (jobs, recv) = channel();
    let (built, out) = channel();
    let signal = SignalToUI::new();
    thread::spawn(move || run(recv, built, signal));
    Some(Running { jobs, built: out })
}

fn run(jobs: &Receiver<Job>, built: &Sender<EstateModel>, _signal: SignalToUI) {
    while let Ok(job) = jobs.recv() {
        let model = build_view_model(&job.estate, job.view, job.fingerprint);
        let _ = built.send(model);
    }
}
