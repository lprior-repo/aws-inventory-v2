use std::io::Write;
use std::net::{Ipv4Addr, TcpListener};
use std::os::unix::{fs::PermissionsExt, process::ExitStatusExt};
use std::path::Path;
use std::process::ExitCode;

use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair, KeyUsagePurpose};
use sqlx::{ConnectOptions, postgres::PgConnection};
use tokio::process::Command;
use tokio::signal::unix::{SignalKind, signal};

use super::{bounded, database, ADMIN_URL_FILE};
use crate::HarnessError;

fn fixture_options() -> Result<(Option<u16>, bool), HarnessError> {
    let port = std::env::var_os("INVENTORY_TEST_PG_PORT")
        .map(|value| {
            let invalid = || HarnessError::invalid("INVENTORY_TEST_PG_PORT must be 1024–65535");
            let text = value.to_str().ok_or_else(invalid)?;
            let port = text.parse::<u16>().map_err(|_| invalid())?;
            if port < 1024 {
                return Err(invalid());
            }
            Ok(port)
        })
        .transpose()?;
    let statements = match std::env::var("INVENTORY_TEST_PG_STAT_STATEMENTS").as_deref() {
        Ok("1") => true,
        Ok("0") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            return Err(HarnessError::invalid(
                "INVENTORY_TEST_PG_STAT_STATEMENTS must be 0 or 1",
            ));
        }
    };
    Ok((port, statements))
}

pub(super) async fn run(program: &str, args: &[String]) -> Result<ExitCode, HarnessError> {
    let mut command = Command::new(program);
    command.args(args);
    run_fixture_command(command).await
}

pub async fn run_fixture_command(mut command: Command) -> Result<ExitCode, HarnessError> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let stopped = async {
        tokio::select! {
            code = interrupt.recv() => code.map_or(1, |()| 130),
            code = terminate.recv() => code.map_or(1, |()| 143),
        }
    };
    tokio::pin!(stopped);
    let (requested_port, statements) = fixture_options()?;
    let root = tempfile::Builder::new()
        .prefix("inventory-pg-tls.")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let data = root.path().join("data");
    let password = uuid::Uuid::new_v4().simple().to_string();
    initialize(root.path(), &data, &password, statements).await?;
    let admin_dir = tempfile::Builder::new()
        .prefix("inventory-pg-admin.")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let result = async {
        let port = start_server(root.path(), &data, requested_port).await?;
        let (mut url, ca) = fixture_address(root.path(), &password, port)?;
        configure_fixture(&mut command, port, &ca, &password);
        tokio::select! {
            biased;
            code = &mut stopped => return Ok(ExitCode::from(code)),
            ready = ready_database(&mut url, statements) => ready?,
        }
        write_admin_url_file(&admin_dir, &url)?;
        command.env("TMPDIR", admin_dir.path());
        command.env("INVENTORY_POSTGRES_URL", url.as_str());
        run_child(&mut command, stopped).await
    }
    .await;
    if data.join("postmaster.pid").try_exists()?
        && let Err(error) = checked(pg_ctl(&data).args(["-m", "fast", "stop"])).await
    {
        let retained = root.keep();
        eprintln!(
            "fixture shutdown failed; private diagnostics retained at {}: {error}",
            retained.display()
        );
        return result.and(Err(error));
    }
    result
}

pub(super) fn write_admin_url_file(dir: &tempfile::TempDir, url: &url::Url) -> Result<(), HarnessError> {
    let path = dir.path().join(ADMIN_URL_FILE);
    std::fs::write(&path, url.as_str())?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    Ok(())
}

fn configure_fixture(command: &mut Command, port: u16, ca: &Path, password: &str) {
    command
        .env_remove("PGSERVICE")
        .env("PGHOST", "127.0.0.1")
        .env("PGHOSTADDR", "127.0.0.1")
        .env("PGPORT", port.to_string())
        .env("PGUSER", "inventory")
        .env("PGDATABASE", "inventory_test")
        .env("PGSSLMODE", "verify-full")
        .env("PGSSLROOTCERT", ca)
        .env("PGPASSWORD", password);
}

async fn run_child(
    command: &mut Command,
    stopped: impl Future<Output = u8>,
) -> Result<ExitCode, HarnessError> {
    let mut child = command.spawn()?;
    let code = tokio::select! {
        biased;
        code = stopped => {
            child.kill().await?;
            code
        }
        status = child.wait() => {
            let resolved = status?;
            let exit = resolved.code().or_else(|| resolved.signal().and_then(|signal| 128_i32.checked_add(signal)));
            let Some(value) = exit else { return Ok(ExitCode::FAILURE) };
            u8::try_from(value).map_err(|_| HarnessError::invalid("fixture child exit code out of range"))?
        }
    };
    Ok(ExitCode::from(code))
}

fn server_options(port: u16) -> String {
    format!("-p {port} -c max_connections=200 -c max_locks_per_transaction=1024")
}

async fn start_server(
    root: &Path,
    data: &Path,
    requested_port: Option<u16>,
) -> Result<u16, HarnessError> {
    const MAX_ATTEMPTS: u8 = 4;
    for attempt in 1..=MAX_ATTEMPTS {
        let port = match requested_port {
            Some(port) => port,
            None => TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
                .local_addr()?
                .port(),
        };
        let log = root.join(format!("postgres-{attempt}.log"));
        let start = checked(pg_ctl(data).env("LC_ALL", "C").arg("-l").arg(&log).args([
            "-o",
            &server_options(port),
            "start",
        ]))
        .await;
        let Err(error) = start else { return Ok(port) };
        if requested_port.is_some()
            || attempt == MAX_ATTEMPTS
            || data.join("postmaster.pid").try_exists()?
            || !std::fs::read_to_string(&log)
                .is_ok_and(|text| text.contains("Address already in use"))
        {
            return Err(error);
        }
    }
    Err(HarnessError::invalid(
        "fixture startup exhausted its attempt budget",
    ))
}

fn fixture_address(
    root: &Path,
    password: &str,
    port: u16,
) -> Result<(url::Url, std::path::PathBuf), HarnessError> {
    let mut url = url::Url::parse(&format!("postgres://inventory@127.0.0.1:{port}/postgres"))
        .map_err(|error| HarnessError::invalid(error.to_string()))?;
    url.set_password(Some(password))
        .map_err(|()| HarnessError::invalid("cannot set fixture database password"))?;
    let ca = root.join("ca.pem");
    let inner_ca = ca
        .to_str()
        .ok_or_else(|| HarnessError::invalid("fixture CA path must be UTF-8"))?;
    url.query_pairs_mut()
        .append_pair("hostaddr", "127.0.0.1")
        .append_pair("sslmode", "verify-full")
        .append_pair("sslrootcert", inner_ca);

    Ok((url, ca))
}

async fn ready_database(url: &mut url::Url, statements: bool) -> Result<(), HarnessError> {
    bounded(async {
        let mut connection: PgConnection = database::options(url.as_str())?.connect().await?;
        let (version, tls): (i32, bool) = sqlx::query_as(
            "SELECT current_setting('server_version_num')::integer, ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()",
        )
        .fetch_one(&mut connection)
        .await?;
        if version < 180_000 || !tls {
            return Err(HarnessError::invalid("fixture requires PostgreSQL 18+ over TLS"));
        }
        sqlx::query("CREATE DATABASE inventory_test").execute(&mut connection).await?;
        url.set_path("/inventory_test");
        if statements {
            let mut resolved_connection = database::options(url.as_str())?.connect().await?;
            sqlx::query("CREATE EXTENSION pg_stat_statements").execute(&mut resolved_connection).await?;
        }
        Ok(())
    }).await
}

async fn initialize(
    root: &Path,
    data: &Path,
    password: &str,
    statements: bool,
) -> Result<(), HarnessError> {
    let mut pwfile = tempfile::NamedTempFile::new_in(root)?;
    writeln!(pwfile, "{password}")?;
    checked(
        Command::new("initdb")
            .arg("-D")
            .arg(data)
            .args([
                "--username=inventory",
                "--auth-local=reject",
                "--auth-host=scram-sha-256",
                "--locale=C",
                "--encoding=UTF8",
                "--no-instructions",
                "--pwfile",
            ])
            .arg(pwfile.path()),
    )
    .await?;
    drop(pwfile);
    certificates(root, data)
        .map_err(|error| HarnessError::invalid(format!("fixture TLS: {error}")))?;
    std::fs::write(
        data.join("pg_hba.conf"),
        "hostssl all all 127.0.0.1/32 scram-sha-256\n",
    )?;
    let preload = if statements {
        "shared_preload_libraries = 'pg_stat_statements'\npg_stat_statements.max = 60000\n"
    } else {
        ""
    };
    std::fs::write(
        data.join("postgresql.auto.conf"),
        format!(
            "listen_addresses = '127.0.0.1'\nunix_socket_directories = ''\nssl = on\nfsync = on\nfull_page_writes = on\nsynchronous_commit = on\n{preload}"
        ),
    )?;
    Ok(())
}

fn certificates(root: &Path, data: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut ca = CertificateParams::default();
    ca.distinguished_name
        .push(DnType::CommonName, "Inventory fixture CA");
    ca.key_usages.push(KeyUsagePurpose::KeyCertSign);
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca_key = KeyPair::generate()?;
    std::fs::write(root.join("ca.pem"), ca.self_signed(&ca_key)?.pem())?;
    let issuer = Issuer::from_params(&ca, &ca_key);
    let key = KeyPair::generate()?;
    let mut params = CertificateParams::new(vec![Ipv4Addr::LOCALHOST.to_string()])?;
    params
        .distinguished_name
        .push(DnType::CommonName, "Inventory fixture");
    let leaf = params.signed_by(&key, &issuer)?;
    std::fs::write(data.join("server.crt"), leaf.pem())?;
    let mut private_key = tempfile::NamedTempFile::new_in(data)?;
    private_key.write_all(key.serialize_pem().as_bytes())?;
    private_key.persist(data.join("server.key"))?;
    Ok(())
}

fn pg_ctl(data: &Path) -> Command {
    let mut command = Command::new("pg_ctl");
    command
        .process_group(0)
        .arg("-D")
        .arg(data)
        .args(["-w", "-t", "20"]);
    command
}

async fn checked(command: &mut Command) -> Result<(), HarnessError> {
    let program = command
        .as_std()
        .get_program()
        .to_string_lossy()
        .into_owned();
    let output = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        command.kill_on_drop(true).output(),
    )
    .await
    .map_err(|_| HarnessError::invalid(format!("{program} timed out")))?
    .map_err(|error| HarnessError::invalid(format!("{program}: {error}")))?;
    if !output.status.success() {
        return Err(HarnessError::invalid(format!(
            "{program}: {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn fixture_uses_the_same_connection_and_lock_limits_as_compose() {
        let options = super::server_options(5432);
        let compose = include_str!("../../compose.yaml");
        for setting in ["max_connections=200", "max_locks_per_transaction=1024"] {
            assert!(options.split_ascii_whitespace().any(|arg| arg == setting));
            assert!(
                compose
                    .lines()
                    .any(|line| line.trim().strip_prefix("- ") == Some(setting))
            );
        }
    }
}
