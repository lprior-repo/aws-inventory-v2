use anyhow::{Context, Result};
use inventory_engine::cadence::Shutdown;

use crate::signal_watcher::{SignalWatcher, shutdown_watch};

pub(super) fn watch(shutdown: &Shutdown) -> Result<SignalWatcher> {
    // Register before collection starts; a signal received before the watcher
    // first polls must still cancel profile admission and active collection.
    let signal = shutdown_watch().context("registering serve shutdown signals")?;
    Ok(SignalWatcher::spawn(&shutdown.token(), signal, |error| {
        tracing::warn!(%error, "serve signal watcher failed");
    }))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::process::Stdio;
    use std::time::Duration;

    const SIGNAL_ENV: &str = "INVENTORY_SERVE_SHUTDOWN_TEST_SIGNAL";

    #[tokio::test]
    async fn interrupt_and_terminate_cancel_serve_before_the_watcher_first_polls() -> Result<()> {
        for signal in ["-INT", "-TERM"] {
            let mut command = tokio::process::Command::new(std::env::current_exe()?);
            command
                .args([
                    "--exact",
                    "serve_command::enabled::shutdown::tests::unix_signal_child",
                    "--ignored",
                    "--nocapture",
                ])
                .env(SIGNAL_ENV, signal)
                .stdin(Stdio::null())
                .kill_on_drop(true);
            let output = tokio::time::timeout(Duration::from_secs(10), command.output()).await??;
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success()
                    && stdout.contains(&format!("serve shutdown verified {signal}")),
                "{signal} bypassed serve shutdown: {:?}\n{}\n{}",
                output.status,
                stdout,
                String::from_utf8_lossy(&output.stderr),
            );
        }
        Ok(())
    }

    // Process-wide Unix handlers must be exercised in an isolated process so a
    // missing registration fails this child, not the rest of the test suite.
    #[tokio::test]
    #[ignore = "isolated signal subprocess, invoked by the parent regression"]
    async fn unix_signal_child() -> Result<()> {
        let signal = match std::env::var(SIGNAL_ENV) {
            Ok(signal) => signal,
            Err(std::env::VarError::NotPresent) => return Ok(()),
            Err(error) => return Err(error.into()),
        };
        anyhow::ensure!(matches!(signal.as_str(), "-INT" | "-TERM"));
        let shutdown = Shutdown::new();
        let watcher = watch(&shutdown)?;
        // This current-thread runtime cannot poll the spawned watcher until the
        // first await below; the OS signal therefore tests eager registration.
        let status = std::process::Command::new("kill")
            .args([signal.as_str(), "--", &std::process::id().to_string()])
            .status()?;
        anyhow::ensure!(status.success(), "could not signal the owned child");
        tokio::time::timeout(Duration::from_secs(5), shutdown.requested()).await?;
        watcher.finish("joining serve test signal watcher").await?;
        assert!(shutdown.is_requested());
        assert!(shutdown.token().is_cancelled());
        println!("serve shutdown verified {signal}");
        Ok(())
    }
}
