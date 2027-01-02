use anyhow::{Context, Result};
use inventory_control::{AuthToken, Endpoint};
use inventory_control::{Client, ClientOptions, Id, JobState, Request, Response};
use std::{io::Write, path::Path, process::ExitCode, time::Duration};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

use crate::cli::{
    FleetCommand, FleetEndpointArgs, FleetReportArgs, FleetSocketArgs, FleetSubmitArgs,
};

pub(super) async fn run(command: FleetCommand) -> Result<ExitCode> {
    let cancel = CancellationToken::new();
    crate::signal_watcher::supervise(&cancel, execute(command, &cancel)).await
}

async fn execute(command: FleetCommand, cancel: &CancellationToken) -> Result<ExitCode> {
    match command {
        FleetCommand::Token { output } => {
            AuthToken::create_file(&output)?;
            crate::command_output::write_report(&serde_json::json!({"created":output}))?;
        }
        FleetCommand::Submit(options) => return submit(options, cancel).await,
        FleetCommand::Status(options) => {
            let request = match options.job {
                Some(id) => Request::Job {
                    id: Id::parse(&id)?,
                },
                None => Request::Ping {},
            };
            request_json(&client(&options.connection)?, request, cancel).await?;
        }
        FleetCommand::Jobs(options) => {
            let request = Request::List {
                after: options.after,
                limit: options.limit,
            };
            request_json(&client(&options.connection)?, request, cancel).await?;
        }
        FleetCommand::Events(options) => {
            let request = Request::Events {
                after: options.after,
                limit: options.limit,
            };
            request_json(&client(&options.connection)?, request, cancel).await?;
        }
        FleetCommand::Cancel(options) => {
            let client = client(&options.connection)?;
            let request = Request::Cancel {
                id: Id::parse(&options.job)?,
            };
            request_json(&client, request, cancel).await?;
        }
        FleetCommand::Drain(options) => {
            request_json(&client(&options)?, Request::Drain {}, cancel).await?;
        }
        FleetCommand::Prune(options) => {
            let request = Request::Prune {
                through: options.through,
                limit: options.limit,
            };
            request_json(&client(&options.connection)?, request, cancel).await?;
        }
        FleetCommand::Report(options) => report(options, cancel).await?,
        FleetCommand::Plan(_)
        | FleetCommand::Validate(_)
        | FleetCommand::Run(_)
        | FleetCommand::E2e(_)
        | FleetCommand::Daemon(_) => anyhow::bail!("unexpected local-control command"),
    }
    Ok(ExitCode::SUCCESS)
}

async fn submit(options: FleetSubmitArgs, cancel: &CancellationToken) -> Result<ExitCode> {
    let client = client(&options.connection)?;
    let key = match options.idempotency_key.as_deref() {
        Some(value) => Id::parse(value)?,
        None => Id::default(),
    };
    writeln!(
        std::io::stderr().lock(),
        "fleet submit idempotency key: {key}"
    )?;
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
        let inner_job = client
            .wait(&job.id, Duration::from_secs(seconds), cancel)
            .await?;
        crate::command_output::write_report(&inner_job)?;
        return Ok(state_code(inner_job.state));
    }
    crate::command_output::write_report(&response)?;
    Ok(ExitCode::SUCCESS)
}

async fn report(options: FleetReportArgs, cancel: &CancellationToken) -> Result<()> {
    let id = Id::parse(&options.job.job)?;
    let (bytes, hash) = publish_report(
        &client(&options.job.connection)?,
        &id,
        &options.output,
        cancel,
    )
    .await?;
    crate::command_output::write_report(
        &serde_json::json!({"job":id,"output":options.output,"bytes":bytes,"sha256":hash}),
    )?;
    Ok(())
}

async fn request_json(client: &Client, request: Request, cancel: &CancellationToken) -> Result<()> {
    crate::command_output::write_report(&client.request(&request, cancel).await?)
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
        JobState::Queued | JobState::Running | JobState::Partial | JobState::Failed => {
            ExitCode::from(2)
        }
    }
}

pub(super) fn endpoint(options: &FleetEndpointArgs) -> Result<Endpoint> {
    match (&options.socket, options.address, &options.token_file) {
        (Some(path), None, None) => Ok(Endpoint::local(path)?),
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
    let parent = match path.parent().filter(|p| !p.as_os_str().is_empty()) {
        Some(parent) => parent,
        None => Path::new("."),
    };
    let temporary = parent.join(format!(".inventory-report-{}.part", Id::new()));
    let mut options = tokio::fs::OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    options.mode(0o600);
    let file = options.open(&temporary).await?;
    let guard = Temporary(temporary.clone());
    let mut writer = tokio::io::BufWriter::with_capacity(262_144, file);
    let result = client.report_to(id, &mut writer, cancel).await?;
    writer.flush().await?;
    writer.get_ref().sync_all().await?;
    tokio::fs::hard_link(&temporary, path)
        .await
        .with_context(|| format!("publishing {} without replacement", path.display()))?;
    #[cfg(unix)]
    {
        let owned_parent = parent.to_owned();
        tokio::task::spawn_blocking(move || std::fs::File::open(owned_parent)?.sync_all())
            .await??;
    }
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
