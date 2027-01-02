use inventory_read::ScanProgress;
use inventory_read::pg::{Database, Snapshot};
use std::io::Write;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio_util::task::AbortOnDropHandle;

const POLL: Duration = Duration::from_secs(10);

enum Command {
    Flush(tokio::sync::oneshot::Sender<()>),
}

pub(super) struct Reporter {
    task: AbortOnDropHandle<()>,
    commands: tokio::sync::mpsc::Sender<Command>,
}

#[derive(Default)]
struct State {
    printed: String,
}

impl Reporter {
    pub(super) fn start(url: &str, sweep_id: String) -> Self {
        let (commands, mut pending) = tokio::sync::mpsc::channel(1);
        let url = url.to_owned();
        let task = AbortOnDropHandle::new(tokio::spawn(async move {
            let mut state = State::default();
            let mut database = None;
            let mut ticker = tokio::time::interval(POLL);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            ticker.tick().await;
            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        poll(&url, &sweep_id, &mut state, &mut database).await;
                    }
                    command = pending.recv() => {
                        match command {
                            Some(Command::Flush(done)) => {
                                poll(&url, &sweep_id, &mut state, &mut database).await;
                                let _ = done.send(());
                                return;
                            }
                            None => return,
                        }
                    }
                }
            }
        }));
        Self { task, commands }
    }

    pub(super) async fn finish(self) {
        let (done, flushed) = tokio::sync::oneshot::channel();
        if self.commands.send(Command::Flush(done)).await.is_ok() {
            let _ = flushed.await;
        }
        let _ = self.task.await;
    }
}

async fn poll(url: &str, sweep_id: &str, state: &mut State, database: &mut Option<Database>) {
    if database.is_none() {
        *database = open(url).await;
    }
    let Some(database) = database.as_ref() else {
        return;
    };
    match database.snapshot().await {
        Ok(mut snapshot) => {
            emit(&mut snapshot, sweep_id, state).await;
            if let Err(error) = snapshot.finish().await {
                tracing::debug!(%error, "scan progress snapshot did not close");
            }
        }
        Err(error) => {
            tracing::debug!(%error, "scan progress snapshot unavailable");
        }
    }
}

async fn open(url: &str) -> Option<Database> {
    match Database::open(url).await {
        Ok(database) => Some(database),
        Err(error) => {
            tracing::debug!(%error, "scan progress reader unavailable");
            None
        }
    }
}

async fn emit(snapshot: &mut Snapshot, sweep_id: &str, state: &mut State) {
    let Some(progress) = read(snapshot, sweep_id).await else {
        return;
    };
    let text = render(&progress, now_ms());
    if state.printed == text {
        return;
    }
    let _ = writeln!(&mut std::io::stderr().lock(), "{text}");
    state.printed = text;
}

async fn read(snapshot: &mut Snapshot, sweep_id: &str) -> Option<ScanProgress> {
    match snapshot.sweep_progress(sweep_id).await {
        Ok(progress) => Some(progress),
        Err(error) => {
            tracing::debug!(%error, "scan progress unavailable");
            None
        }
    }
}

pub(super) fn render(progress: &ScanProgress, now_ms: i64) -> String {
    let mut text = progress.headline(now_ms);
    text.push('\n');
    text.push_str(&progress.counts_line());
    if let Some(waiting) = progress.waiting_summary() {
        text.push('\n');
        text.push_str(&waiting);
    }
    text
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_read::ServiceWait;

    fn progress(started_at_ms: i64, ended_at_ms: Option<i64>) -> ScanProgress {
        ScanProgress {
            sweep_id: "sweep-1".to_owned(),
            account: "111111111111".to_owned(),
            started_at_ms,
            ended_at_ms,
            ready: 2,
            leased: 1,
            finished: 37,
            waiting_services: 2,
            services: vec![
                ServiceWait {
                    service: "ec2".to_owned(),
                    ready: 2,
                    leased: 0,
                    finished: 20,
                },
                ServiceWait {
                    service: "lambda".to_owned(),
                    ready: 0,
                    leased: 1,
                    finished: 0,
                },
            ],
        }
    }

    #[test]
    fn render_reports_headline_counts_and_waiting_services() {
        assert_eq!(
            render(&progress(1_000, None), 61_000),
            "Scan in progress · 92% complete · 1m 00s elapsed\n\
             37 of 40 checks done · 3 remaining (2 ready, 1 leased)\n\
             Waiting on ec2 (2 ready), lambda (1 leased)"
        );
    }

    #[test]
    fn render_reports_completion_without_waiting_services() {
        let mut done = progress(1_000, Some(61_000));
        done.ready = 0;
        done.leased = 0;
        done.finished = 40;
        done.waiting_services = 0;
        done.services.clear();
        assert_eq!(
            render(&done, 5_000_000),
            "Scan finished in 1m 00s\n40 checks done"
        );
    }
}
