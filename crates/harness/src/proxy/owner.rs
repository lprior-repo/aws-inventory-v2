use super::{
    DRAIN_TIMEOUT, MAX_CONNECTIONS, MAX_OWNER_EVENTS, ProxyError,
    lifecycle::{Command, Control, DrainReport},
    net::Network,
    session::{Context, Outcome},
};
use std::{net::SocketAddr, sync::Arc};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore, mpsc},
    task::{JoinError, JoinSet},
    time::Instant,
};

type Joined = Result<Outcome, JoinError>;
type Admitted<S> = Result<(S, OwnedSemaphorePermit), ProxyError>;
enum Event<S> {
    Cancel,
    Command(Option<Command>),
    Joined(Option<Joined>),
    Accepted(Admitted<S>),
    Resume,
}
enum ResumePolicy {
    Manual,
    Until(Instant),
}
enum ListenerState<L> {
    Accepting(L),
    Refusing(ResumePolicy),
}
struct Owner<N: Network> {
    intake: ListenerState<N::Listener>,
    address: SocketAddr,
    commands: mpsc::Receiver<Command>,
    context: Context,
    permits: Arc<Semaphore>,
    tasks: JoinSet<Outcome>,
    report: DrainReport,
}

pub(crate) async fn run<N: Network>(
    listener: N::Listener,
    commands: mpsc::Receiver<Command>,
    context: Context,
    permits: Arc<Semaphore>,
) -> Result<DrainReport, ProxyError> {
    let address = N::local_addr(&listener)?;
    let mut owner = Owner::<N> {
        intake: ListenerState::Accepting(listener),
        address,
        commands,
        context,
        permits,
        tasks: JoinSet::new(),
        report: DrainReport::default(),
    };
    let result = owner.drive().await;
    owner.stop().await;
    result?;
    Ok(owner.report)
}
impl<N: Network> Owner<N> {
    async fn stop(&mut self) {
        self.intake = ListenerState::Refusing(ResumePolicy::Manual);
        self.context.cancel.cancel();
        if tokio::time::timeout(DRAIN_TIMEOUT, self.drain())
            .await
            .is_err()
        {
            self.tasks.abort_all();
            self.drain().await;
        }
    }
    async fn drive(&mut self) -> Result<(), ProxyError> {
        for _ in 0..MAX_OWNER_EVENTS {
            match self.event().await {
                Event::Cancel | Event::Command(None) => return Ok(()),
                Event::Joined(Some(result)) => self.report.record(result),
                Event::Joined(None) => return Err(ProxyError::Stopped),
                Event::Accepted(Err(ProxyError::Io(error)))
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::ConnectionAborted
                            | std::io::ErrorKind::ConnectionReset
                            | std::io::ErrorKind::Interrupted
                            | std::io::ErrorKind::WouldBlock
                    ) || descriptor_limit(&error) =>
                {
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
                Event::Accepted(result) => self.spawn(result?)?,
                Event::Command(Some(command)) => self.command(command).await,
                Event::Resume => self.resume_after_timeout().await,
            }
        }
        Err(ProxyError::Limit("owner event count"))
    }
    async fn resume_after_timeout(&mut self) {
        if let Err(error) = self.rebind().await {
            pause_after_resume_failure(&mut self.intake, &mut self.report, error);
        }
    }
    async fn event(&mut self) -> Event<N::Stream> {
        tokio::select! {
            biased;
            () = self.context.cancel.cancelled() => Event::Cancel,
            result = self.tasks.join_next(), if !self.tasks.is_empty() => Event::Joined(result),
            command = self.commands.recv() => Event::Command(command),
            () = resume_timer(&self.intake) => Event::Resume,
            result = admit::<N>(&self.intake, &self.permits), if self.tasks.len() < MAX_CONNECTIONS
                => Event::Accepted(result),
        }
    }
    fn spawn(&mut self, admitted: (N::Stream, OwnedSemaphorePermit)) -> Result<(), ProxyError> {
        let (socket, permit) = admitted;
        self.context.state.accepted()?;
        self.report.accepted = self.report.accepted.saturating_add(1);
        let context = self.context.clone();
        drop(self.tasks.spawn(async move {
            let _permit = permit;
            super::session::run::<N>(socket, context).await
        }));
        Ok(())
    }
    async fn command(&mut self, command: Command) {
        let result = match command.action {
            Control::Refuse => {
                self.refuse(ResumePolicy::Manual);
                Ok(())
            }
            Control::RefuseFor(duration) => match Instant::now().checked_add(duration) {
                Some(deadline) => {
                    self.refuse(ResumePolicy::Until(deadline));
                    Ok(())
                }
                None => Err(ProxyError::Limit("refusal deadline")),
            },
            Control::Resume => self.rebind().await,
        };

        if let Err(Err(error)) = command.reply.send(result) {
            self.report.last_error = Some(error);
        }
    }
    fn refuse(&mut self, requested: ResumePolicy) {
        let policy = match (&self.intake, requested) {
            (ListenerState::Refusing(ResumePolicy::Manual), _) => ResumePolicy::Manual,
            (ListenerState::Refusing(ResumePolicy::Until(old)), ResumePolicy::Until(new)) => {
                ResumePolicy::Until((*old).max(new))
            }
            (_, fallback) => fallback,
        };
        self.intake = ListenerState::Refusing(policy);
    }
    async fn rebind(&mut self) -> Result<(), ProxyError> {
        if matches!(self.intake, ListenerState::Refusing(_)) {
            let listener = match N::bind(self.address).await {
                Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                    self.intake = ListenerState::Refusing(ResumePolicy::Manual);
                    return Err(ProxyError::Io(error));
                }
                result => result?,
            };
            self.intake = ListenerState::Accepting(listener);
        }
        Ok(())
    }
    async fn drain(&mut self) {
        for _ in 0..MAX_CONNECTIONS {
            match self.tasks.join_next().await {
                Some(result) => self.report.record(result),
                None => return,
            }
        }
    }
}

fn pause_after_resume_failure<L>(
    intake: &mut ListenerState<L>,
    report: &mut DrainReport,
    error: ProxyError,
) {
    *intake = ListenerState::Refusing(ResumePolicy::Manual);
    report.last_error = Some(error);
}

async fn admit<N: Network>(
    intake: &ListenerState<N::Listener>,
    permits: &Arc<Semaphore>,
) -> Admitted<N::Stream> {
    let ListenerState::Accepting(listener) = intake else {
        return std::future::pending().await;
    };
    let permit = Arc::clone(permits)
        .acquire_owned()
        .await
        .map_err(|_| ProxyError::Stopped)?;
    let socket = N::accept(listener).await?;
    Ok((socket, permit))
}
async fn resume_timer<L>(intake: &ListenerState<L>) {
    match intake {
        ListenerState::Refusing(ResumePolicy::Until(at)) => tokio::time::sleep_until(*at).await,
        ListenerState::Accepting(_) | ListenerState::Refusing(ResumePolicy::Manual) => {
            std::future::pending().await
        }
    }
}
impl DrainReport {
    fn record(&mut self, joined: Joined) {
        match joined {
            Ok(Outcome::Completed) => self.completed = self.completed.saturating_add(1),
            Ok(Outcome::Failed(error)) => {
                self.completed = self.completed.saturating_add(1);
                self.failed = self.failed.saturating_add(1);
                self.last_error = Some(error);
            }
            Ok(Outcome::Cancelled) => self.cancelled = self.cancelled.saturating_add(1),
            Err(error) if error.is_panic() => self.panicked = self.panicked.saturating_add(1),
            Err(_) => self.aborted = self.aborted.saturating_add(1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_resume_failure_disarms_the_timer_and_preserves_the_error() {
        let mut intake: ListenerState<()> =
            ListenerState::Refusing(ResumePolicy::Until(Instant::now()));
        let mut report = DrainReport::default();
        let error = std::io::Error::other("injected listener failure").into();

        pause_after_resume_failure(&mut intake, &mut report, error);

        assert!(matches!(
            intake,
            ListenerState::Refusing(ResumePolicy::Manual)
        ));
        assert_eq!(
            report.last_error.map(|item_error| item_error.to_string()),
            Some("injected listener failure".into())
        );
    }
}

#[cfg(unix)]
fn descriptor_limit(error: &std::io::Error) -> bool {
    matches!(error.raw_os_error(), Some(libc::EMFILE | libc::ENFILE))
}

#[cfg(not(unix))]
fn descriptor_limit(_: &std::io::Error) -> bool {
    false
}
