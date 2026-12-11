use super::{Result, Temp, command, require, run};
use std::{
    env, fs,
    net::TcpListener,
    path::{Path, PathBuf},
};

struct Cluster {
    root: PathBuf,
    scratch: Temp,
    port: u16,
    started: bool,
}

impl Cluster {
    fn pg(&self, name: &str) -> std::process::Command {
        let path = self.root.join("usr/lib/postgresql/18/bin").join(name);
        let mut cmd = command(&self.scratch.0, path, 20);
        cmd.env(
            "LD_LIBRARY_PATH",
            self.root.join("usr/lib/x86_64-linux-gnu"),
        );
        cmd
    }

    fn path(&self, file: &str) -> PathBuf {
        self.scratch.0.join(file)
    }

    fn tls(&self) -> Result {
        let password = run(
            command(&self.scratch.0, "openssl", 15).args(["rand", "-hex", "32"]),
            0,
        )?;
        fs::write(self.path("pw"), password)?;
        run(
            self.pg("initdb").arg("-D").arg(self.path("pg")).args([
                "--no-locale",
                "--encoding=UTF8",
                "-U",
                "model_owner",
                "--auth-local=reject",
                "--auth-host=scram-sha-256",
                "--pwfile=pw",
            ]),
            0,
        )?;
        for args in [
            &[
                "req",
                "-new",
                "-x509",
                "-nodes",
                "-newkey",
                "rsa:2048",
                "-days",
                "1",
                "-keyout",
                "ca.key",
                "-out",
                "ca.crt",
                "-subj",
                "/CN=fixture-ca",
                "-addext",
                "basicConstraints=critical,CA:TRUE",
                "-addext",
                "keyUsage=critical,keyCertSign,cRLSign",
            ][..],
            &[
                "req",
                "-new",
                "-nodes",
                "-newkey",
                "rsa:2048",
                "-keyout",
                "pg/server.key",
                "-out",
                "server.csr",
                "-subj",
                "/CN=127.0.0.1",
            ][..],
        ] {
            run(command(&self.scratch.0, "openssl", 15).args(args), 0)?;
        }
        fs::write(
            self.path("server.ext"),
            "basicConstraints=critical,CA:FALSE\nsubjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n",
        )?;
        run(
            command(&self.scratch.0, "openssl", 15).args([
                "x509",
                "-req",
                "-days",
                "1",
                "-in",
                "server.csr",
                "-CA",
                "ca.crt",
                "-CAkey",
                "ca.key",
                "-CAcreateserial",
                "-out",
                "pg/server.crt",
                "-extfile",
                "server.ext",
            ]),
            0,
        )?;
        // Explicit hostssl-only policy rather than initdb's general host records.
        fs::write(
            self.path("pg/pg_hba.conf"),
            "hostssl all all 127.0.0.1/32 scram-sha-256\n",
        )?;
        Ok(())
    }

    fn start(root: &Path) -> Result<Self> {
        let mut cluster = Self {
            root: fs::canonicalize(root)?,
            scratch: Temp::create("pg-authority-cluster")?,
            port: 0,
            started: false,
        };
        cluster.tls()?;
        let socket = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))?;
        cluster.port = socket.local_addr()?.port();
        drop(socket);
        let flags = format!(
            "-h 127.0.0.1 -p {} -c unix_socket_directories= -c ssl=on -c fsync=on -c synchronous_commit=on",
            cluster.port
        );
        run(
            cluster
                .pg("pg_ctl")
                .arg("-D")
                .arg(cluster.path("pg"))
                .args(["-w", "-t", "10", "-l"])
                .arg(cluster.path("server.log"))
                .args(["-o", &flags, "start"]),
            0,
        )?;
        cluster.started = true;
        Ok(cluster)
    }

    fn stop(&mut self) -> Result<String> {
        let output = run(
            self.pg("pg_ctl")
                .arg("-D")
                .arg(self.path("pg"))
                .args(["-w", "-t", "10", "-m", "fast", "stop"]),
            0,
        )?;
        require(
            !self.path("pg/postmaster.pid").exists() && output.contains("server stopped"),
            "PostgreSQL cleanup failed",
        )?;
        self.started = false;
        Ok(output)
    }

    fn url(&self) -> Result<String> {
        let cert = self.path("ca.crt");
        let cert = cert.to_str().ok_or("certificate path is not UTF-8")?;
        // URI-encode path bytes (including a caller's TMPDIR) rather than inject shell.
        let encoded: String = cert
            .bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
                    char::from(b).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect();
        let password = fs::read_to_string(self.path("pw"))?;
        Ok(format!(
            "postgresql://model_owner:{}@127.0.0.1:{}/postgres?sslmode=verify-full&sslrootcert={encoded}",
            password.trim(),
            self.port
        ))
    }
}

impl Drop for Cluster {
    fn drop(&mut self) {
        if (self.started || self.path("pg/postmaster.pid").exists()) && self.stop().is_err() {
            self.scratch.1 = false;
            eprintln!("PostgreSQL cleanup failed; preserving private fixture directory");
        }
    }
}

pub(crate) fn execute(binary: Option<&Path>, expected: i32) -> Result<String> {
    let root = PathBuf::from(env::var_os("PG18_ROOT").ok_or("set verified PG18_ROOT")?);
    let mut cluster = Cluster::start(&root)?;
    let url = cluster.url()?;
    let receipt = if let Some(binary) = binary {
        let mut cmd = command(&cluster.scratch.0, binary, 40);
        cmd.env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &cluster.scratch.0)
            .env("FORMAL_PG_URL", url);
        run(&mut cmd, expected)
    } else {
        let mut cmd = cluster.pg("psql");
        let password = fs::read_to_string(cluster.path("pw"))?;
        cmd.env_clear().env("PATH", "/usr/bin:/bin").env("HOME", &cluster.scratch.0)
            .env("LD_LIBRARY_PATH", cluster.root.join("usr/lib/x86_64-linux-gnu"))
            .env("PGHOST", "127.0.0.1").env("PGPORT", cluster.port.to_string())
            .env("PGUSER", "model_owner").env("PGDATABASE", "postgres")
            .env("PGPASSWORD", password.trim()).env("PGSSLMODE", "verify-full")
            .env("PGSSLROOTCERT", cluster.path("ca.crt")).args(["-XAtq","-v","ON_ERROR_STOP=1","-c",
          "SELECT 'postgres',current_setting('server_version_num'),current_setting('fsync'),current_setting('synchronous_commit'),CASE WHEN ssl THEN 'true' ELSE 'false' END FROM pg_stat_ssl WHERE pid=pg_backend_pid()"]);
        run(&mut cmd, expected)
    };
    let stopped = cluster.stop();
    let output = format!("{}\n{}", receipt?, stopped?);
    Ok(output)
}
