use std::io::Write;
use std::net::{Ipv4Addr, TcpListener};
use std::os::unix::{fs::PermissionsExt, process::ExitStatusExt};
use std::path::Path;
use std::process::ExitCode;

use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair, KeyUsagePurpose};
use sqlx::{ConnectOptions, postgres::PgConnection};
use tokio::process::Command;
use tokio::signal::unix::{SignalKind, signal};

use super::{bounded, database};
use crate::HarnessError;

pub(super) async fn run(program: &str, args: &[String]) -> Result<ExitCode, HarnessError> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let stopped = async {
        tokio::select! {
            code = interrupt.recv() => code.map_or(1, |()| 130),
            code = terminate.recv() => code.map_or(1, |()| 143),
        }
    };
    tokio::pin!(stopped);
    let requested_port = match std::env::var("INVENTORY_TEST_PG_PORT") {
        Err(std::env::VarError::NotPresent) => None,
        value => Some(
            value
                .ok()
                .and_then(|item_value| item_value.parse::<u16>().ok())
                .filter(|port| *port >= 1024)
                .ok_or_else(|| {
                    HarnessError::invalid("INVENTORY_TEST_PG_PORT must be 1024–65535")
                })?,
        ),
    };
    let statements = match std::env::var("INVENTORY_TEST_PG_STAT_STATEMENTS").as_deref() {
        Ok("1") => true,
        Ok("0") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            return Err(HarnessError::invalid(
                "INVENTORY_TEST_PG_STAT_STATEMENTS must be 0 or 1",
            ));
        }
    };
    let root = tempfile::Builder::new()
        .prefix("inventory-pg-tls.")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let data = root.path().join("data");
    let password = uuid::Uuid::new_v4().simple().to_string();
    initialize(root.path(), &data, &password, statements).await?;
    let mut attempts = 0_u8;
    let (port, start) = loop {
        let port = match requested_port {
            Some(port) => port,
            None => TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
                .local_addr()?
                .port(),
        };
        let log = root.path().join(format!("postgres-{attempts}.log"));
        let start = checked(pg_ctl(&data).env("LC_ALL", "C").arg("-l").arg(&log).args([
            "-o",
            &format!("-p {port} -c max_locks_per_transaction=1024"),
            "start",
        ]))
        .await;
        if requested_port.is_some()
            || start.is_ok()
            || attempts >= 3
            || data.join("postmaster.pid").try_exists()?
            || !std::fs::read_to_string(&log)
                .is_ok_and(|text| text.contains("Address already in use"))
        {
            break (port, start);
        }
        attempts = attempts.saturating_add(1);
    };
    let mut url = url::Url::parse(&format!("postgres://inventory@127.0.0.1:{port}/postgres"))
        .map_err(|error| HarnessError::invalid(error.to_string()))?;
    url.set_password(Some(&password))
        .map_err(|()| HarnessError::invalid("cannot set fixture database password"))?;
    let ca = root.path().join("ca.pem");
    let inner_ca = ca
        .to_str()
        .ok_or_else(|| HarnessError::invalid("fixture CA path must be UTF-8"))?;
    url.query_pairs_mut()
        .append_pair("hostaddr", "127.0.0.1")
        .append_pair("sslmode", "verify-full")
        .append_pair("sslrootcert", inner_ca);

    let result = async {
        start?;
        tokio::select! {
            biased;
            code = &mut stopped => return Ok(ExitCode::from(code)),
            ready = ready_database(&mut url, statements) => ready?,
        }
        let mut child = Command::new(program)
            .args(args)
            .env_remove("PGSERVICE")
            .env("PGHOST", "127.0.0.1")
            .env("PGHOSTADDR", "127.0.0.1")
            .env("PGPORT", port.to_string())
            .env("PGUSER", "inventory")
            .env("PGDATABASE", "inventory_test")
            .env("PGSSLMODE", "verify-full")
            .env("PGSSLROOTCERT", inner_ca)
            .env("PGPASSWORD", password)
            .env("INVENTORY_POSTGRES_URL", url.as_str())
            .spawn()?;
        let code = tokio::select! {
            biased;
            code = &mut stopped => {
                child.kill().await?;
                code
            }
            status = child.wait() => {
                let resolved_status = status?;
                resolved_status
                    .code()
                    .or_else(|| resolved_status.signal().and_then(|signal| 128_i32.checked_add(signal)))
                    .and_then(|code| u8::try_from(code).ok())
                    .unwrap_or(1)
            }
        };
        Ok(ExitCode::from(code))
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
