use std::{
    path::Path,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use inventory_control::{AuthToken, Client, ClientOptions, Endpoint, Id, Job, Request, Response};
use serde_json::Value;
use tokio::{process::Child, task::JoinSet};
use tokio_util::sync::CancellationToken;

use super::{DEADLINE, fixture, state::Session};

pub(super) struct Submission {
    pub(super) job: Job,
    pub(super) started: Instant,
}

pub(super) struct Completed {
    pub(super) job: Job,
    pub(super) report: Value,
    pub(super) started: Instant,
    pub(super) terminal_elapsed: Duration,
}

pub(super) struct Worker {
    child: Child,
    client: Client,
    cancel: CancellationToken,
    outputs: JoinSet<std::io::Result<(bool, Vec<u8>)>>,
    pub(super) started: Instant,
}

impl Worker {
    pub(super) async fn launch(session: &Session) -> Result<Self> {
        let token_file = session.fixture.root.path().join("lifecycle-token");
        AuthToken::create_file(&token_file)?;
        let reserved = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = reserved.local_addr()?;
        drop(reserved);
        let client = Client::with_endpoint(
            Endpoint::loopback(address, AuthToken::load(&token_file)?)?,
            ClientOptions {
                timeout: Duration::from_secs(5),
                maximum_report_bytes: 1_048_576,
                poll_interval: Duration::from_millis(10),
            },
        )?;
        let started = Instant::now();
        let mut child = session
            .fixture
            .daemon(&session.peer, session.database.url(), address, &token_file)
            .spawn()?;
        let stdout = child.stdout.take().context("lifecycle daemon stdout")?;
        let stderr = child.stderr.take().context("lifecycle daemon stderr")?;
        let mut outputs = JoinSet::new();
        outputs.spawn(async move { Ok((true, fixture::bounded_output(stdout).await?)) });
        outputs.spawn(async move { Ok((false, fixture::bounded_output(stderr).await?)) });
        let worker = Self {
            child,
            client,
            cancel: CancellationToken::new(),
            outputs,
            started,
        };
        match worker.ready().await {
            Ok(()) => Ok(worker),
            Err(error) => worker
                .finish(Err::<Self, _>(error))
                .await
                .map(|(item_worker, _)| item_worker),
        }
    }

    async fn ready(&self) -> Result<()> {
        tokio::time::timeout(Duration::from_secs(10), self.ready_loop()).await?
    }

    async fn ready_loop(&self) -> Result<()> {
        for _ in 0..1_000 {
            if matches!(self.client.request(&Request::Ping {}, &self.cancel).await, Ok(Response::Status(status)) if status.accepting)
            {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        anyhow::bail!("lifecycle daemon did not become ready")
    }

    pub(super) async fn submit(&self, label: &str) -> Result<Submission> {
        let started = Instant::now();
        let request = Request::Submit {
            idempotency_key: Id::new(),
            label: label.to_owned(),
        };
        let Response::Submitted { job, .. } = self.client.request(&request, &self.cancel).await?
        else {
            anyhow::bail!("lifecycle submit response");
        };
        Ok(Submission { job, started })
    }

    pub(super) async fn wait(&self, submitted: Submission, directory: &Path) -> Result<Completed> {
        let job = self
            .client
            .wait(&submitted.job.id, Duration::from_secs(60), &self.cancel)
            .await?;
        let path = directory.join(format!("job-{}.cbor", job.id));
        let mut output = tokio::fs::File::create(&path).await?;
        let (written, _) = self
            .client
            .report_to(&job.id, &mut output, &self.cancel)
            .await?;
        ensure!(
            written == job.report_bytes && written > 0,
            "published job report size changed"
        );
        let report = crate::decode_report(&tokio::fs::read(path).await?)?;
        Ok(Completed {
            job,
            report,
            started: submitted.started,
            terminal_elapsed: submitted.started.elapsed(),
        })
    }

    pub(super) async fn run(&self, label: &str, directory: &Path) -> Result<Completed> {
        self.wait(self.submit(label).await?, directory).await
    }

    pub(super) async fn cancel_job(&self, id: &Id) -> Result<()> {
        let response = self
            .client
            .request(&Request::Cancel { id: id.clone() }, &self.cancel)
            .await?;
        ensure!(
            matches!(response, Response::Job(ref job) if &job.id == id && job.cancellation_requested),
            "cancel response: {response:?}"
        );
        Ok(())
    }

    pub(super) async fn finish<T>(mut self, result: Result<T>) -> Result<(T, Value)> {
        let stopped = if result.is_ok() {
            self.stop().await
        } else {
            self.kill().await
        };
        let output = self.collect_outputs().await;
        let (value, stdout) = match (result, stopped, output) {
            (Ok(value), Ok(()), Ok((stdout, _))) => (value, stdout),
            (Err(error), matched_stopped, matched_output) => {
                let diagnostics = match matched_output {
                    Ok((_, stderr)) => String::from_utf8_lossy(&stderr).into_owned(),
                    Err(failed_error) => format!("output cleanup failed: {failed_error:#}"),
                };
                return Err(error.context(format!(
                    "daemon stop={matched_stopped:?}; stderr={diagnostics}"
                )));
            }
            (Ok(_), Err(error), matched_output) => {
                return Err(error.context(format!("daemon output={matched_output:?}")));
            }
            (Ok(_), Ok(()), Err(error)) => return Err(error),
        };
        let summary = crate::decode_report(&stdout)
            .with_context(|| format!("daemon summary: {}", String::from_utf8_lossy(&stdout)))?;
        Ok((value, summary))
    }

    async fn stop(&mut self) -> Result<()> {
        let stopped = tokio::time::timeout(DEADLINE, async {
            ensure!(
                matches!(
                    self.client
                        .request(&Request::Drain {}, &self.cancel)
                        .await?,
                    Response::Draining
                ),
                "drain acknowledgement"
            );
            let status = self.child.wait().await?;
            ensure!(status.success(), "lifecycle daemon exited {status}");
            Ok::<_, anyhow::Error>(())
        })
        .await;
        match stopped {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => {
                self.kill().await?;
                Err(error)
            }
            Err(error) => {
                self.kill().await?;
                Err(error.into())
            }
        }
    }

    async fn kill(&mut self) -> Result<()> {
        if self.child.try_wait()?.is_none() {
            self.child
                .kill()
                .await
                .context("killing and reaping lifecycle daemon")?;
        }
        self.child.wait().await?;
        Ok(())
    }

    async fn collect_outputs(&mut self) -> Result<(Vec<u8>, Vec<u8>)> {
        let mut stdout = None;
        let mut stderr = None;
        let mut failure = None;
        for _ in 0..2 {
            match self.outputs.join_next().await {
                Some(Ok(Ok((true, bytes)))) => stdout = Some(bytes),
                Some(Ok(Ok((false, bytes)))) => stderr = Some(bytes),
                Some(Ok(Err(error))) => failure = Some(anyhow::Error::from(error)),
                Some(Err(error)) => failure = Some(error.into()),
                None => break,
            }
        }
        if let Some(error) = failure {
            return Err(error);
        }
        Ok((
            stdout.context("lifecycle stdout reader disappeared")?,
            stderr.context("lifecycle stderr reader disappeared")?,
        ))
    }
}
