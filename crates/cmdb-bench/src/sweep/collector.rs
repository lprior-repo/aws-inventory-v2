use super::summary::{self, SweepLines};
use std::{
    path::Path,
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;
#[derive(Debug)]
pub(crate) struct Finished {
    pub wall_ms: u64,
    pub code: i32,
    pub lines: SweepLines,
}
impl Finished {
    pub(crate) fn succeeded(&self) -> bool {
        self.code == 0
    }
}
pub(crate) async fn sweep(
    command: Command,
    log: &Path,
    cancel: &CancellationToken,
) -> Result<Finished, String> {
    sweep_target(command, log, cancel, false).await
}

/// Time the whole child process. In database mode there is no graph
/// connection. Process teardown is included, so the measurement is an
/// upper bound on elapsed time to the final durable PostgreSQL commit.
pub(crate) async fn sweep_target(
    mut command: Command,
    log: &Path,
    cancel: &CancellationToken,
    database_only: bool,
) -> Result<Finished, String> {
    if cancel.is_cancelled() {
        return Err("collector cancelled before launch".into());
    }
    let file = std::fs::File::create(log).map_err(|error| error.to_string())?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(
            file.try_clone().map_err(|error| error.to_string())?,
        ))
        .stderr(Stdio::from(file))
        .kill_on_drop(true);
    let started = Instant::now();
    let mut child = command
        .spawn()
        .map_err(|error| format!("start collector: {error}"))?;
    let waited = tokio::select! {
        biased;
        () = cancel.cancelled() => {
            child.kill().await.map_err(|error| format!("kill cancelled collector: {error}"))?;
            return Err("collector cancelled and reaped".into());
        }
        status = tokio::time::timeout(Duration::from_secs(3600), child.wait()) => status,
    };
    let status = match waited {
        Ok(status) => status.map_err(|error| format!("wait for collector: {error}"))?,
        Err(_) => {
            child
                .kill()
                .await
                .map_err(|error| format!("kill timed-out collector: {error}"))?;
            return Err(format!(
                "collector exceeded one hour; log {}",
                log.display()
            ));
        }
    };
    let wall_ms =
        u64::try_from(started.elapsed().as_millis()).map_err(|error| error.to_string())?;
    let code = status
        .code()
        .ok_or_else(|| format!("collector terminated by signal; log {}", log.display()))?;
    if code != 0 && code != 2 {
        return Err(format!("collector exit={code}; log {}", log.display()));
    }
    let text = super::bounded::read(log, super::bounded::REPORT_LIMIT).await?;
    let lines = summary::parse(&text).map_err(|error| format!("{error}; log {}", log.display()))?;
    if database_only {
        inventory_harness::e2e::validate_database_outcome(Some(code), &text)
    } else {
        inventory_harness::e2e::validate_collector_outcome(Some(code), &text)
    }
    .map_err(|error| format!("{error}; log {}", log.display()))?;
    Ok(Finished {
        wall_ms,
        code,
        lines,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn actual_process_exit_and_both_output_streams_are_observed() -> Result<(), String> {
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let valid = "resource_writes_scope=invocation resource_writes=1 rows=1 scopes=1 complete=1 partial=0 inaccessible=0 unsupported=0 failed=0 unobserved=0 graph_pending=0 work_remaining=0\nmetrics bootstrap_ms=1 seed_ms=1 drain_ms=1 api_attempts=1 api_retries=0 api_throttles=0 connections_opened=1 connections_closed=0 capacity_evictions=0 idle_gaps=0 idle_gaps_over_timeout=0 idle_gap_reconnects=0 idle_gap_reconnect_rate_ppm=0 requests_sent=1 requests_reused=0 http2_requests=0 bytes_read=1 handshake_ns=0 dns_ns=0 dns_p99_ns=0 dns_max_ns=0 tcp_ns=0 tcp_p99_ns=0 tcp_max_ns=0 tls_ns=0 tls_p99_ns=0 tls_max_ns=0 hosts=1 request_errors=0 pages=1 decode_ns=0 store_commit_ns=1 store_commits=1 claims=1 progress_dropped=0 child_requests_skipped=0 cpu_user_ms=1 cpu_system_ms=1 peak_rss_kb=1 process_metrics=available\nenabled_regions=us-east-1\nchild_scope_census=0 xor=0000000000000000000000000000000000000000000000000000000000000000 sum=0000000000000000000000000000000000000000000000000000000000000000";
        let mut command = Command::new("/bin/sh");
        let incomplete = valid
            .replace("scopes=1 complete=1", "scopes=2 complete=1")
            .replace(" failed=0", " failed=1");
        command.args([
            "-c",
            "printf '%s\\n' \"$1\" >&2; exit 2",
            "collector",
            &incomplete,
        ]);
        let result = sweep(
            command,
            &directory.path().join("log"),
            &CancellationToken::new(),
        )
        .await?;
        assert_eq!(result.code, 2);
        assert!(!result.succeeded());
        assert_eq!(result.lines.get("rows")?, 1);
        assert_eq!(result.lines.get("scopes")?, 2);
        assert_eq!(result.lines.get("complete")?, 1);
        let gate_error = super::super::gate::check(&result.lines, 11_999, Some(30_000))
            .err()
            .ok_or("exit 2 incomplete work passed performance gate")?;
        assert!(gate_error.contains("incomplete coverage"), "{gate_error}");
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "printf '%s\\n' \"$1\"", "collector", valid]);
        let path = directory.path().join("stdout");
        let result = sweep(command, &path, &CancellationToken::new()).await?;
        assert_eq!(result.code, 0);
        assert!(result.succeeded());
        super::super::gate::check(&result.lines, 11_999, Some(24_510))?;
        assert_eq!(result.lines.get("api_attempts")?, 1);
        assert!(
            tokio::fs::read_to_string(path)
                .await
                .map_err(|error| error.to_string())?
                .starts_with("resource_writes_scope=invocation")
        );
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "exit 1"]);
        assert!(
            sweep(
                command,
                &directory.path().join("error"),
                &CancellationToken::new()
            )
            .await
            .is_err()
        );
        Ok(())
    }
    #[tokio::test]
    async fn zero_exit_requires_nonvacuous_and_consistent_scope_evidence() -> Result<(), String> {
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let log = directory.path().join("outcome");
        let cancel = CancellationToken::new();
        let base = super::super::summary::tests::valid();
        let completed = [
            "resource_writes_scope=invocation resource_writes=0 rows=0 scopes=1 complete=1",
            "partial=0 inaccessible=0 unsupported=0 failed=0 unobserved=0",
            "graph_pending=0 work_remaining=0 unattributed_resources=0",
        ]
        .join(" ");
        let metrics = base.lines().nth(1).ok_or("missing metrics fixture")?;
        let trailer = base.lines().skip(2).collect::<Vec<_>>().join("\n");
        for (receipt, expected) in [
            (completed.clone(), None),
            (
                completed.replace("scopes=1 complete=1", "scopes=0 complete=0"),
                Some("completed no scopes"),
            ),
            (
                completed.replace("scopes=1", "scopes=2"),
                Some("scope total disagrees"),
            ),
            (
                completed
                    .replace("scopes=1", "scopes=2")
                    .replace(" failed=0", " failed=1"),
                Some("exit disagrees"),
            ),
        ] {
            let output = format!("{receipt}\n{metrics}\n{trailer}");
            let mut command = Command::new("/bin/sh");
            command.args(["-c", "printf '%s\\n' \"$1\"", "collector", &output]);
            let result = sweep(command, &log, &cancel).await;
            match expected {
                None => assert_eq!(result?.lines.get("rows")?, 0),
                Some(expected) => {
                    let error = result.err().ok_or_else(|| format!("accepted: {receipt}"))?;
                    assert!(error.contains(expected), "{error}");
                }
            }
        }
        Ok(())
    }
    #[tokio::test]
    async fn oversized_collector_log_is_rejected_before_parsing() -> Result<(), String> {
        let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "truncate -s 16777217 /proc/self/fd/1"]);
        let error = sweep(
            command,
            &directory.path().join("sparse-log"),
            &CancellationToken::new(),
        )
        .await
        .err()
        .ok_or("oversized log accepted")?;
        assert!(error.contains("16777216-byte"), "{error}");
        Ok(())
    }
}
