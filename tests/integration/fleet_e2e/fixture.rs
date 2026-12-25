use std::{fmt::Write, path::PathBuf, process::Stdio, time::Instant};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use tokio::{io::AsyncReadExt, process::Command};

use super::{DEADLINE, REGION, catalog, peer::Peer};

const OUTPUT_LIMIT: u64 = 1_048_576;
pub(super) const LOGIN_SESSION_TOKEN: &str = "local-only-fleet-login-session";

pub(super) struct Fixture {
    pub(super) root: tempfile::TempDir,
    catalog: PathBuf,
    plan: PathBuf,
    credentials: PathBuf,
    config: PathBuf,
    binary: PathBuf,
    writer_options: Option<PathBuf>,
}

pub(super) struct Collected {
    pub(super) report: Value,
    pub(super) code: Option<i32>,
    pub(super) elapsed: std::time::Duration,
}

impl Fixture {
    fn command(&self, peer: &Peer, database: &str, action: &str) -> Command {
        let mut command = Command::new(&self.binary);
        command
            .env_clear()
            // Winsock and the system resolver need SystemRoot on Windows.
            .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
            .env("AWS_CONFIG_FILE", &self.config)
            .env("AWS_SHARED_CREDENTIALS_FILE", &self.credentials)
            .env(
                "AWS_LOGIN_CACHE_DIRECTORY",
                self.root.path().join("login-cache"),
            )
            .env("AWS_EC2_METADATA_DISABLED", "true")
            .env("AWS_SDK_LOAD_CONFIG", "1")
            .env("INVENTORY_DATABASE_URL", database)
            .env("RUST_LOG", "warn")
            .args(["fleet", action, "--plan"])
            .arg(&self.plan)
            .arg("--catalog")
            .arg(&self.catalog)
            .args(["--database-connections", "8", "--endpoint"])
            .arg(&peer.endpoint)
            .arg("--ca-bundle")
            .arg(&peer.ca)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(options) = &self.writer_options {
            command.arg("--writer-options").arg(options);
        }
        command
    }

    pub(super) fn e2e_command(
        &self,
        peer: &Peer,
        database: &str,
        output: &std::path::Path,
    ) -> Command {
        let mut command = self.command(peer, database, "e2e");
        command.arg("--output-dir").arg(output);
        command
    }

    pub(super) fn daemon(
        &self,
        peer: &Peer,
        database: &str,
        address: std::net::SocketAddr,
        token: &std::path::Path,
    ) -> Command {
        let mut command = self.command(peer, database, "daemon");
        command
            .arg("--address")
            .arg(address.to_string())
            .arg("--token-file")
            .arg(token)
            .args(["--service-name", "fixture"]);
        command
    }

    pub(super) fn remove_cold_inputs(&self) -> Result<()> {
        std::fs::remove_file(&self.catalog)?;
        std::fs::remove_file(&self.credentials)?;
        Ok(())
    }
    pub(super) fn create(accounts: &[String], operations: u16) -> Result<Self> {
        ensure!(
            !accounts.is_empty() && accounts.len() <= 128,
            "fixture account bound"
        );
        let root = tempfile::tempdir()?;
        let catalog = root.path().join("fixture.catalog");
        std::fs::write(&catalog, catalog::build(&root.path().join("source"))?)?;
        let plan = root.path().join("plan.toml");
        let credentials = root.path().join("credentials");
        let config = root.path().join("config");
        let mut keys = String::new();
        let mut profiles = String::new();
        for account in accounts {
            ensure!(
                account.len() == 12 && account.bytes().all(|byte| byte.is_ascii_digit()),
                "fixture account ID"
            );
            writeln!(
                keys,
                "[account-{account}]\naws_access_key_id=AKIAFLEET{account}\naws_secret_access_key=local-only-fleet-secret-{account}\n"
            )?;
            writeln!(profiles, "[profile account-{account}]\nregion={REGION}\n")?;
        }
        std::fs::write(&credentials, keys)?;
        std::fs::write(&config, profiles)?;
        let targets = accounts
            .iter()
            .map(|account| {
                json!({
                    "account":account,"home_region":REGION,"regions":[REGION],
                    "credentials":{"kind":"profile","name":format!("account-{account}")}
                })
            })
            .collect::<Vec<_>>();
        let spec = json!({
            "version":1,"services":catalog::selectors(operations)?,"targets":targets,
            "budget":{
                "execution_workers":4,"active_accounts":8,
                "page_memory_bytes":134217728,"response_bytes":1048576,
                "response_working_factor":4,"account_timeout_seconds":40,
                "shutdown_grace_seconds":3,"max_pages":32,"lease_seconds":30
            }
        });
        std::fs::write(&plan, toml::to_string(&spec)?)?;
        Ok(Self {
            root,
            catalog,
            plan,
            credentials,
            config,
            binary: PathBuf::from(env!("CARGO_BIN_EXE_aws-inventory")),
            writer_options: None,
        })
    }

    #[cfg(unix)]
    pub(super) fn use_cached_login(&self, account: &str) -> Result<()> {
        use sha2::{Digest, Sha256};

        let session = format!("arn:aws:iam::{account}:root");
        std::fs::write(
            &self.config,
            format!("[profile account-{account}]\nregion={REGION}\nlogin_session={session}\n"),
        )?;
        std::fs::write(&self.credentials, "")?;
        let cache = self.root.path().join("login-cache");
        std::fs::create_dir(&cache)?;
        let key = base16ct::lower::encode_string(&Sha256::digest(session));
        let token = json!({
            "accessToken": {
                "accessKeyId": format!("ASIAFLEET{account}"),
                "secretAccessKey": format!("local-only-fleet-secret-{account}"),
                "sessionToken": LOGIN_SESSION_TOKEN,
                "accountId": account,
                "expiresAt": "2199-12-25T21:30:00Z"
            },
            "tokenType": "aws_sigv4",
            "refreshToken": "unused-in-unexpired-test",
            "clientId": "arn:aws:signin:::devtools/same-device",
            "dpopKey": "unused-in-unexpired-test"
        });
        std::fs::write(
            cache.join(format!("{key}.json")),
            serde_json::to_vec(&token)?,
        )?;
        Ok(())
    }

    /// Restrict every target to `region`, which discovery may not return.
    pub(super) fn request_region(&self, region: &str) -> Result<()> {
        let mut plan: Value = toml::from_str(&std::fs::read_to_string(&self.plan)?)?;
        let targets = plan
            .get_mut("targets")
            .and_then(Value::as_array_mut)
            .context("fleet targets")?;
        for target in targets {
            target
                .as_object_mut()
                .context("fleet target")?
                .insert("regions".to_owned(), json!([region]));
        }
        std::fs::write(&self.plan, toml::to_string(&plan)?)?;
        Ok(())
    }

    /// Sweep every enabled region: only unfiltered sweeps retire resources.
    pub(super) fn request_every_region(&self) -> Result<()> {
        let mut plan: Value = toml::from_str(&std::fs::read_to_string(&self.plan)?)?;
        let targets = plan
            .get_mut("targets")
            .and_then(Value::as_array_mut)
            .context("fleet targets")?;
        for target in targets {
            target
                .as_object_mut()
                .context("fleet target")?
                .remove("regions");
        }
        std::fs::write(&self.plan, toml::to_string(&plan)?)?;
        Ok(())
    }

    pub(super) fn multiplex_pages(&self) -> Result<()> {
        let mut plan: Value = toml::from_str(&std::fs::read_to_string(&self.plan)?)?;
        let budget = plan
            .get_mut("budget")
            .and_then(Value::as_object_mut)
            .context("fleet budget")?;
        budget.insert("execution_workers".to_owned(), json!(1));
        budget.insert("active_accounts".to_owned(), json!(2));
        budget.insert("account_execution_workers".to_owned(), json!(4));
        std::fs::write(&self.plan, toml::to_string(&plan)?)?;
        Ok(())
    }

    pub(super) fn configure_probe(
        &mut self,
        roots: u16,
        budget: &Value,
        binary: Option<PathBuf>,
        writer: &Value,
    ) -> Result<Value> {
        std::fs::write(
            &self.catalog,
            catalog::build(&self.root.path().join("source"))?,
        )?;
        let probe = catalog::probe_plan(roots)?;
        let mut plan: Value = toml::from_str(&std::fs::read_to_string(&self.plan)?)?;
        *plan.get_mut("services").context("probe services")? =
            serde_json::to_value(&probe.selectors)?;
        let targets = plan
            .get_mut("targets")
            .and_then(Value::as_array_mut)
            .context("probe targets")?;
        for target in targets {
            target
                .as_object_mut()
                .context("probe target")?
                .insert("regions".to_owned(), json!(&probe.regions));
        }
        let target = plan
            .get_mut("budget")
            .and_then(Value::as_object_mut)
            .context("probe budget")?;
        for (key, value) in budget.as_object().context("probe budget object")? {
            target.insert(key.clone(), value.clone());
        }
        std::fs::write(&self.plan, toml::to_string(&plan)?)?;
        if let Some(binary) = binary {
            ensure!(
                binary.is_absolute() && binary.is_file(),
                "probe binary must be an existing absolute file"
            );
            self.binary = binary;
        }
        let path = self.root.path().join("writer-options.toml");
        std::fs::write(&path, toml::to_string(writer)?)?;
        self.writer_options = Some(path);
        Ok(plan)
    }

    pub(super) async fn collect(&self, peer: &Peer, database: &str) -> Result<Collected> {
        let started = Instant::now();
        self.collect_started(peer, database, started).await
    }

    pub(super) async fn collect_started(
        &self,
        peer: &Peer,
        database: &str,
        started: Instant,
    ) -> Result<Collected> {
        let mut command = self.command(peer, database, "run");
        command.args(["--resume", "fresh", "--copy-min-rows", "64"]);
        let output = collect_child(command.spawn().context("launching fleet CLI")?).await?;
        ensure!(
            matches!(output.status.code(), Some(0 | 2)),
            "fleet CLI exited {}; stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        let report = crate::decode_report(&output.stdout).with_context(|| {
            format!(
                "fleet report was not a single CBOR value; stderr={}",
                String::from_utf8_lossy(&output.stderr)
            )
        })?;
        Ok(Collected {
            report,
            code: output.status.code(),
            elapsed: started.elapsed(),
        })
    }
}

pub(super) async fn collect_child(
    mut child: tokio::process::Child,
) -> Result<std::process::Output> {
    let stdout = child.stdout.take().context("CLI stdout missing")?;
    let stderr = child.stderr.take().context("CLI stderr missing")?;
    let result = tokio::time::timeout(DEADLINE, async {
        tokio::try_join!(child.wait(), bounded_output(stdout), bounded_output(stderr))
    })
    .await;
    match result {
        Ok(Ok((status, stdout, stderr))) => Ok(std::process::Output {
            status,
            stdout,
            stderr,
        }),
        other => {
            if child.try_wait()?.is_none() {
                child
                    .kill()
                    .await
                    .context("killing and reaping fleet CLI")?;
            }
            child.wait().await?;
            match other {
                Err(error) => Err(error.into()),
                Ok(Err(error)) => Err(error.into()),
                Ok(Ok(_)) => anyhow::bail!("unexpected child collection state"),
            }
        }
    }
}

pub(super) async fn bounded_output(
    reader: impl tokio::io::AsyncRead + Unpin,
) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take(OUTPUT_LIMIT.saturating_add(1))
        .read_to_end(&mut bytes)
        .await?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > OUTPUT_LIMIT {
        return Err(std::io::Error::other("fleet CLI output exceeded 1 MiB"));
    }
    Ok(bytes)
}

#[tokio::test]
async fn fleet_validate_emits_one_cbor_report_for_the_selected_shard() -> Result<()> {
    let fixture = Fixture::create(&[super::FIRST.to_owned(), super::SECOND.to_owned()], 2)?;
    let output = tokio::time::timeout(
        DEADLINE,
        Command::new(&fixture.binary)
            .env_clear()
            // Winsock and the system resolver need SystemRoot on Windows.
            .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
            .args(["fleet", "validate", "--plan"])
            .arg(&fixture.plan)
            .arg("--catalog")
            .arg(&fixture.catalog)
            .args(["--shard-count", "2", "--shard-index", "1"])
            .kill_on_drop(true)
            .output(),
    )
    .await??;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = crate::decode_report(&output.stdout)?;
    ensure!(
        report.get("valid") == Some(&Value::Bool(true)),
        "validation failed"
    );
    ensure!(
        number(&report, "/target_accounts")? == 2,
        "wrong target count"
    );
    ensure!(
        number(&report, "/selected_accounts")? == 1,
        "wrong shard count"
    );
    ensure!(
        number(&report, "/catalog_bytes")? == std::fs::metadata(&fixture.catalog)?.len(),
        "wrong catalog"
    );
    ensure!(
        number(&report, "/execution/root_stages")? > 0,
        "no collection roots"
    );
    Ok(())
}

pub(super) fn number(report: &Value, pointer: &str) -> Result<u64> {
    report
        .pointer(pointer)
        .and_then(Value::as_u64)
        .with_context(|| format!("report numeric field {pointer} missing: {report}"))
}

pub(super) fn outcome<'a>(report: &'a Value, account: &str) -> Result<&'a str> {
    report
        .get("accounts")
        .and_then(Value::as_array)
        .and_then(|accounts| {
            accounts
                .iter()
                .find(|entry| entry.get("account").and_then(Value::as_str) == Some(account))
        })
        .and_then(|entry| entry.get("outcome"))
        .and_then(Value::as_str)
        .with_context(|| format!("account {account} missing from report"))
}
