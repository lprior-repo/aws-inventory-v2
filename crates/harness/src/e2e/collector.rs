use super::stack::Stack;
use crate::HarnessError;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::process::Command;

#[derive(Clone, Copy, Debug)]
pub struct SweepTarget<'a> {
    pub endpoint: &'a str,
    pub timeout: Duration,
}

pub struct SweepInputs<'a> {
    pub catalog: &'a Path,
    pub database: &'a str,
    pub services: &'a [String],
}

pub async fn sweep(
    stack: &Stack,
    collector: &Path,
    catalog: &Path,
    database: &str,
    services: &[String],
    log: &Path,
) -> Result<String, HarnessError> {
    sweep_at(
        stack,
        collector,
        catalog,
        database,
        services,
        log,
        stack.emulator().endpoint(),
    )
    .await
}

pub async fn sweep_at(
    stack: &Stack,
    collector: &Path,
    catalog: &Path,
    database: &str,
    services: &[String],
    log: &Path,
    endpoint: &str,
) -> Result<String, HarnessError> {
    let target = SweepTarget {
        endpoint,
        timeout: Duration::from_secs(300),
    };
    sweep_at_with_timeout(stack, collector, catalog, database, services, log, target).await
}

pub async fn sweep_at_with_timeout(
    stack: &Stack,
    collector: &Path,
    catalog: &Path,
    database: &str,
    services: &[String],
    log: &Path,
    target: SweepTarget<'_>,
) -> Result<String, HarnessError> {
    let mut command = sweep_command(collector, catalog, database);
    configure_request(stack, &mut command, target.endpoint);
    services.iter().for_each(|service| {
        command.args(["--service", service]);
    });
    stack.configure(&mut command);
    execute_with_timeout(command, log, target.timeout).await
}

pub fn command(
    stack: &Stack,
    collector: &Path,
    inputs: &SweepInputs<'_>,
    endpoint: &str,
) -> Command {
    let mut command = sweep_command(collector, inputs.catalog, inputs.database);
    configure_request(stack, &mut command, endpoint);
    inputs.services.iter().for_each(|service| {
        command.args(["--service", service]);
    });
    stack.configure(&mut command);
    command
}

fn sweep_command(collector: &Path, catalog: &Path, database: &str) -> Command {
    let mut command = Command::new(collector);
    command
        .arg("sweep")
        .arg("--details")
        .env("INVENTORY_SWEEP_DATABASE", database)
        .arg("--catalog")
        .arg(catalog);
    command
}

fn configure_request(stack: &Stack, command: &mut Command, endpoint: &str) {
    command.args(["--profile", "default", "--region", "us-east-1"]);
    command.args(["--endpoint", endpoint]);
    command.arg("--ca-bundle").arg(stack.emulator().ca_bundle());
    command.env("INVENTORY_SWEEP_GRAPH_URL", stack.graph().url());
    command.args(["--graph-name", "aws_inventory_e2e"]);
    command.args(["--max-pages", "100000"]);
}

pub async fn execute(command: Command, log: &Path) -> Result<String, HarnessError> {
    execute_with_timeout(command, log, Duration::from_secs(300)).await
}

pub async fn execute_with_timeout(
    mut command: Command,
    log: &Path,
    timeout: Duration,
) -> Result<String, HarnessError> {
    let file = std::fs::File::create(log)?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(file.try_clone()?))
        .stderr(Stdio::from(file))
        .kill_on_drop(true);
    let mut child = CollectorChild::spawn(&mut command)?;
    let status = wait(&mut child, timeout).await?;
    let summary = super::verify::read_text(log)?;
    let outcome = super::verify::outcome(&summary);
    if !outcome.is_empty() {
        println!("collector {outcome}");
    }
    super::outcome::accept(status.code(), &summary)?;
    Ok(summary)
}

pub struct CollectorChild(tokio::process::Child);

impl CollectorChild {
    pub fn spawn(command: &mut Command) -> std::io::Result<Self> {
        command
            .process_group(0)
            .kill_on_drop(true)
            .spawn()
            .map(Self)
    }

    pub async fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        self.0.wait().await
    }

    fn signal(&mut self) -> std::io::Result<()> {
        use rustix::process::{Pid, Signal, kill_process_group};
        if let Some(group) = self
            .0
            .id()
            .and_then(|id| i32::try_from(id).ok())
            .and_then(Pid::from_raw)
        {
            match kill_process_group(group, Signal::KILL) {
                Ok(()) | Err(rustix::io::Errno::SRCH) => return Ok(()),
                Err(error) => {
                    self.0.start_kill()?;
                    return Err(error.into());
                }
            }
        }
        Ok(())
    }

    pub async fn stop(&mut self) -> std::io::Result<()> {
        let signalled = self.signal();
        tokio::time::timeout(Duration::from_secs(15), self.wait())
            .await
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))??;
        signalled
    }
}

impl Drop for CollectorChild {
    fn drop(&mut self) {
        if let Err(error) = self.signal() {
            eprintln!("collector group cleanup failed: {error}");
        }
    }
}

async fn wait(
    child: &mut CollectorChild,
    timeout: Duration,
) -> Result<std::process::ExitStatus, HarnessError> {
    match tokio::time::timeout(timeout, child.wait()).await {
        Ok(status) => Ok(status?),
        Err(_) => {
            child.stop().await?;
            Err(HarnessError::invalid(format!(
                "collector exceeded {timeout:?}; child stopped"
            )))
        }
    }
}

#[cfg(test)]
mod tests;
