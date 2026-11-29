use anyhow::{Context, Result};
use inventory_control::{AuthToken, Endpoint};
use inventory_control::{Client, ClientOptions, Id, JobState, Request, Response};
use std::{path::Path, process::ExitCode, time::Duration};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

use crate::cli::{FleetCommand, FleetEndpointArgs, FleetSocketArgs};

pub(super) async fn run(command: FleetCommand) -> Result<ExitCode> {
    let cancel = CancellationToken::new();
    let done = CancellationToken::new();
    let mut tasks = tokio::task::JoinSet::new();
    let signal_cancel = cancel.clone();
    let signal_done = done.clone();
    tasks.spawn(async move {
        tokio::select! {biased;()=signal_done.cancelled()=>{},result=tokio::signal::ctrl_c()=>{if let Err(error)=result{tracing::warn!(%error,"control signal watcher failed");}signal_cancel.cancel();}}
    });
    let result = execute(command, &cancel).await;
    done.cancel();
    while let Some(joined) = tasks.join_next().await {
        joined.context("joining control signal watcher")?;
    }
    result
}

async fn execute(command: FleetCommand, cancel: &CancellationToken) -> Result<ExitCode> {
    match command {
        FleetCommand::Token { output } => {
            AuthToken::create_file(&output)?;
            super::write_json(&serde_json::json!({"created":output}))?;
        }
        FleetCommand::Submit(options) => {
            let client = client(&options.connection)?;
            let key = options
                .idempotency_key
                .as_deref()
                .map(Id::parse)
                .transpose()?
                .unwrap_or_default();
            // If the connection disappears after a durable submit, the caller
            // has the exact key needed for a safe retry.
            eprintln!("fleet submit idempotency key: {key}");
            let response = client
                .request(
                    &Request::Submit {
                        idempotency_key: key,
                        label: options.label,
                    },
                    cancel,
                )
                .await?;
            if let Some(seconds) = options.wait_seconds {
                let Response::Submitted { job, .. } = response else {
                    anyhow::bail!("unexpected submit response");
                };
                let job = client
                    .wait(&job.id, Duration::from_secs(seconds), cancel)
                    .await?;
                super::write_json(&job)?;
                return Ok(state_code(job.state));
            }
            super::write_json(&response)?;
        }
        FleetCommand::Status(options) => {
            let request = match options.job {
                Some(id) => Request::Job {
                    id: Id::parse(&id)?,
                },
                None => Request::Ping {},
            };
            super::write_json(
                &client(&options.connection)?
                    .request(&request, cancel)
                    .await?,
            )?;
        }
        FleetCommand::Jobs(options) => super::write_json(
            &client(&options.connection)?
                .request(
                    &Request::List {
                        after: options.after,
                        limit: options.limit,
                    },
                    cancel,
                )
                .await?,
        )?,
        FleetCommand::Events(options) => super::write_json(
            &client(&options.connection)?
                .request(
                    &Request::Events {
                        after: options.after,
                        limit: options.limit,
                    },
                    cancel,
                )
                .await?,
        )?,
        FleetCommand::Cancel(options) => super::write_json(
            &client(&options.connection)?
                .request(
                    &Request::Cancel {
                        id: Id::parse(&options.job)?,
                    },
                    cancel,
                )
                .await?,
        )?,
        FleetCommand::Drain(options) => super::write_json(
            &client(&options)?
                .request(&Request::Drain {}, cancel)
                .await?,
        )?,
        FleetCommand::Prune(options) => super::write_json(
            &client(&options.connection)?
                .request(
                    &Request::Prune {
                        through: options.through,
                        limit: options.limit,
                    },
                    cancel,
                )
                .await?,
        )?,
        FleetCommand::Report(options) => {
            let id = Id::parse(&options.job.job)?;
            let (bytes, hash) = publish_report(
                &client(&options.job.connection)?,
                &id,
                &options.output,
                cancel,
            )
            .await?;
            super::write_json(
                &serde_json::json!({"job":id,"output":options.output,"bytes":bytes,"sha256":hash}),
            )?;
        }
        _ => anyhow::bail!("unexpected local-control command"),
    }
    Ok(ExitCode::SUCCESS)
}

fn client(options: &FleetSocketArgs) -> Result<Client> {
    Ok(Client::with_endpoint(
        endpoint(&options.endpoint)?,
        ClientOptions {
            timeout: Duration::from_millis(options.request_timeout_ms),
            ..ClientOptions::default()
        },
    )?)
}

fn state_code(state: JobState) -> ExitCode {
    match state {
        JobState::Complete => ExitCode::SUCCESS,
        JobState::Cancelled => ExitCode::from(130),
        _ => ExitCode::from(2),
    }
}

pub(super) fn endpoint(options: &FleetEndpointArgs) -> Result<Endpoint> {
    match (&options.socket, options.address, &options.token_file) {
        (Some(path), None, None) => Ok(Endpoint::unix(path)?),
        (None, Some(address), Some(token)) => {
            Ok(Endpoint::loopback(address, AuthToken::load(token)?)?)
        }
        _ => anyhow::bail!("select --socket or --address with --token-file"),
    }
}

async fn publish_report(
    client: &Client,
    id: &Id,
    path: &Path,
    cancel: &CancellationToken,
) -> Result<(u32, String)> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temporary = parent.join(format!(".inventory-report-{}.part", Id::new()));
    let file = tokio::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temporary)
        .await?;
    let guard = Temporary(temporary.clone());
    let mut writer = tokio::io::BufWriter::with_capacity(262_144, file);
    let result = client.report_to(id, &mut writer, cancel).await?;
    writer.flush().await?;
    writer.get_ref().sync_all().await?;
    // hard_link is an atomic no-clobber publication on the same filesystem.
    tokio::fs::hard_link(&temporary, path)
        .await
        .with_context(|| format!("publishing {} without replacement", path.display()))?;
    let parent = parent.to_owned();
    tokio::task::spawn_blocking(move || std::fs::File::open(parent)?.sync_all()).await??;
    drop(guard);
    Ok(result)
}

struct Temporary(std::path::PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.0) {
            tracing::warn!(%error,"removing report temporary file failed");
        }
    }
}
