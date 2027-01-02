extern crate self as inventory_control;
use std::io::Write;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;
use tokio_util::sync::CancellationToken;
mod source;

#[derive(Clone)]
struct Claim;
#[derive(Clone, Debug)]
enum Error {
    Deadline,
    Scripted,
}
type Result<T> = std::result::Result<T, Error>;
#[derive(Clone)]
struct Options {
    database_timeout_ms: u32,
}
impl Options {
    fn poll_interval(&self) -> Duration {
        Duration::from_secs(5)
    }
    fn spec(&self) -> &Self {
        self
    }
}
#[derive(Clone, Copy)]
enum Reply {
    No,
    Yes,
    Failure,
    Timeout,
}
#[derive(Clone)]
struct ControlStore {
    options: Options,
    done: CancellationToken,
    late_done: bool,
    polls: Arc<AtomicUsize>,
    reply: Reply,
}
impl ControlStore {
    fn options(&self) -> &Options {
        &self.options
    }
    async fn cancellation_requested(&self, _: &Claim) -> Result<bool> {
        self.polls.fetch_add(1, Ordering::Relaxed);
        if self.late_done {
            self.done.cancel();
        }
        tokio::task::yield_now().await;
        match self.reply {
            Reply::No => Ok(false),
            Reply::Yes => Ok(true),
            Reply::Failure => Err(Error::Scripted),
            Reply::Timeout => std::future::pending().await,
        }
    }
}

#[tokio::main(flavor = "current_thread", start_paused = true)]
async fn main() -> std::io::Result<()> {
    let setups = [
        (true, true, false, Reply::Yes),
        (true, false, false, Reply::Yes),
        (false, true, false, Reply::Yes),
        (false, false, false, Reply::Yes),
        (false, false, true, Reply::No),
        (false, false, true, Reply::Yes),
        (false, false, true, Reply::Failure),
        (false, false, true, Reply::Timeout),
    ];
    for (i, (ready, stopped, late_done, reply)) in setups.into_iter().enumerate() {
        let done = CancellationToken::new();
        let cancel = CancellationToken::new();
        let abort = CancellationToken::new();
        let polls = Arc::new(AtomicUsize::new(0));
        if ready {
            done.cancel();
        }
        if stopped {
            abort.cancel();
        }
        let store = ControlStore {
            options: Options {
                database_timeout_ms: 5,
            },
            done: done.clone(),
            late_done,
            polls: polls.clone(),
            reply,
        };
        let result = source::guarded(
            abort.clone(),
            cancel.clone(),
            source::job(store, Claim, done, abort.clone(), cancel.clone()),
        )
        .await;
        let error_kind = match result {
            Ok(()) => 0,
            Err(Error::Scripted) => 1,
            Err(Error::Deadline) => 2,
        };
        writeln!(
            std::io::stdout().lock(),
            "{i},{},{},{},{}",
            polls.load(Ordering::Relaxed),
            u8::from(abort.is_cancelled()),
            u8::from(cancel.is_cancelled()),
            error_kind
        )?;
    }
    Ok(())
}
