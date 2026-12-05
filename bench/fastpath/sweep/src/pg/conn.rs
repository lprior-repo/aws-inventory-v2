//! PostgreSQL connection security: `sslmode` parsing, TLS configuration and the
//! connect helper. The URL is never logged; errors name the option, not the value.

use crate::{Error, Result};
use rustls::RootCertStore;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio_postgres::config::SslMode;
use tokio_postgres::{Client, Config, Connection, NoTls};

/// Connect timeout applied to URLs that do not set `connect_timeout`.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Maps a driver error to the sweep error. A server error keeps its SQLSTATE, message,
/// and detail or hint, which name the table or column at fault.
pub(crate) fn db(e: tokio_postgres::Error) -> Error {
    let text = match e.as_db_error() {
        Some(server) => {
            let mut text = format!("{} {}", server.code().code(), server.message());
            if let Some(detail) = server.detail() {
                text.push_str(&format!(" ({detail})"));
            }
            if let Some(hint) = server.hint() {
                text.push_str(&format!(" hint: {hint}"));
            }
            text
        }
        None => e.to_string(),
    };
    Error::Database(text)
}

/// How the connection is secured, from `sslmode` in the URL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SslChoice {
    /// `sslmode=disable`: plaintext.
    Disable,
    /// `sslmode=require`: encrypted, server certificate not verified.
    Require,
    /// `sslmode=verify-full`: encrypted, certificate and host name verified.
    VerifyFull,
}

/// Parses the URL. `sslmode` must be present and one of `disable`, `require`
/// or `verify-full`. tokio-postgres only knows the first two, so `verify-full`
/// is rewritten to `require` for parsing, and the real check happens in our TLS config.
/// Idle time before TCP keepalive probes start on every PostgreSQL connection.
const KEEPALIVE_IDLE: std::time::Duration = std::time::Duration::from_secs(30);

pub fn parse_url(url: &str) -> Result<(Config, SslChoice)> {
    let (rewritten, choice) = match split_sslmode(url)? {
        Some(found) => found,
        None => (url.to_owned(), implicit_choice(url)?),
    };
    let mut config: Config = rewritten
        .parse()
        .map_err(|_| Error::Database("invalid database URL".into()))?;
    // A silent network path is noticed within a few probes, not at the next query.
    config.keepalives(true).keepalives_idle(KEEPALIVE_IDLE);
    config.ssl_mode(match choice {
        SslChoice::Disable => SslMode::Disable,
        SslChoice::Require | SslChoice::VerifyFull => SslMode::Require,
    });
    if config.get_connect_timeout().is_none() {
        config.connect_timeout(CONNECT_TIMEOUT);
    }
    Ok((config, choice))
}

/// Without `sslmode`, a local socket or a loopback host means `disable`. Any other
/// host needs an explicit `sslmode`.
fn implicit_choice(url: &str) -> Result<SslChoice> {
    let host = connection_host(url);
    let local = match host.as_deref() {
        None => true,
        Some(h) => {
            h.starts_with('/')
                || h.eq_ignore_ascii_case("localhost")
                || h.starts_with("127.")
                || h == "::1"
                || h == "[::1]"
        }
    };
    if local {
        Ok(SslChoice::Disable)
    } else {
        Err(Error::Database(
            "the database URL has no sslmode and its host is not a local socket or loopback address; \
             set sslmode=disable, sslmode=require or sslmode=verify-full explicitly"
                .into(),
        ))
    }
}

/// The host a URL or keyword string connects to: an explicit `host=` (query or
/// keyword) wins over the URL authority. `None` when no host is given at all.
fn connection_host(url: &str) -> Option<String> {
    let query_host = url
        .split(['?', '&', ' '])
        .find_map(|part| part.strip_prefix("host="))
        .or_else(|| {
            url.split_whitespace()
                .find_map(|part| part.strip_prefix("host="))
        })
        .map(str::to_owned);
    if let Some(host) = query_host {
        return Some(host);
    }
    let rest = url
        .strip_prefix("postgres://")
        .or_else(|| url.strip_prefix("postgresql://"))?;
    let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let hostport = authority.rsplit('@').next().unwrap_or("");
    let host = if let Some(bracketed) = hostport.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("").to_owned()
    } else {
        hostport.split(':').next().unwrap_or("").to_owned()
    };
    Some(host)
}

/// Finds the first `sslmode=` in a URL (after `?`, `&` or whitespace, or at the start)
/// and returns the URL with its value replaced by a value tokio-postgres accepts.
/// `None` when the URL has no `sslmode`.
fn split_sslmode(url: &str) -> Result<Option<(String, SslChoice)>> {
    const KEY: &str = "sslmode=";
    let bad = |v: &str| {
        Error::Database(format!(
            "unsupported sslmode {v:?}; use sslmode=disable, sslmode=require or sslmode=verify-full"
        ))
    };
    let Some(start) = url.match_indices(KEY).map(|(i, _)| i).find(|&i| {
        url[..i]
            .chars()
            .next_back()
            .is_none_or(|c| matches!(c, '?' | '&') || c.is_whitespace())
    }) else {
        return Ok(None);
    };
    let value_start = start + KEY.len();
    let value_len = url[value_start..]
        .find(|c: char| c == '&' || c.is_whitespace())
        .unwrap_or(url.len() - value_start);
    let value = &url[value_start..value_start + value_len];
    let (replacement, choice) = match value {
        "disable" => ("disable", SslChoice::Disable),
        "require" => ("require", SslChoice::Require),
        "verify-full" => ("require", SslChoice::VerifyFull),
        other => return Err(bad(other)),
    };
    let rewritten = format!(
        "{}{}{}",
        &url[..value_start],
        replacement,
        &url[value_start + value_len..]
    );
    Ok(Some((rewritten, choice)))
}

/// TLS configuration for a database connection. `None` for `disable`.
///
/// `require` encrypts without checking the server certificate or host name, so
/// the caller prints a warning. `verify-full` uses `pg_ca_file` or the system roots.
pub async fn tls_for(
    choice: SslChoice,
    pg_ca_file: Option<&Path>,
) -> Result<Option<Arc<rustls::ClientConfig>>> {
    if choice == SslChoice::Disable {
        return Ok(None);
    }
    let ca = pg_ca_file.map(Path::to_path_buf);
    tokio::task::spawn_blocking(move || build_tls(choice, ca.as_deref()))
        .await
        .map_err(|_| Error::Database("TLS setup panicked".into()))?
        .map(Some)
}

fn build_tls(choice: SslChoice, ca: Option<&Path>) -> Result<Arc<rustls::ClientConfig>> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let builder = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .map_err(|e| Error::Database(format!("TLS setup: {e}")))?;
    let cfg = match choice {
        SslChoice::Disable => {
            return Err(Error::Database("TLS requested for sslmode=disable".into()));
        }
        SslChoice::Require => builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoCertificateCheck { provider }))
            .with_no_client_auth(),
        SslChoice::VerifyFull => {
            let mut roots = RootCertStore::empty();
            match ca {
                Some(path) => {
                    let pem = std::fs::read(path).map_err(|e| {
                        Error::Database(format!("cannot read {}: {}", path.display(), e.kind()))
                    })?;
                    let certs = <rustls::pki_types::CertificateDer<'_> as rustls::pki_types::pem::PemObject>::pem_slice_iter(&pem)
                        .collect::<std::result::Result<Vec<_>, _>>()
                        .map_err(|_| Error::Database(format!("{} is not a PEM certificate file", path.display())))?;
                    let (added, _) = roots.add_parsable_certificates(certs);
                    if added == 0 {
                        return Err(Error::Database(format!(
                            "{} holds no certificates",
                            path.display()
                        )));
                    }
                }
                None => {
                    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
                    if roots.is_empty() {
                        return Err(Error::Database(
                            "sslmode=verify-full found no system roots; pass --pg-ca-file".into(),
                        ));
                    }
                }
            }
            builder.with_root_certificates(roots).with_no_client_auth()
        }
    };
    Ok(Arc::new(cfg))
}

/// Accepts any server certificate. Handshake signatures are still checked.
#[derive(Debug)]
struct NoCertificateCheck {
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl rustls::client::danger::ServerCertVerifier for NoCertificateCheck {
    fn verify_server_cert(
        &self,
        _end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> std::result::Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Opens a connection with the given security. The connection task runs in the
/// background and ends when the client drops.
pub async fn connect(
    config: &Config,
    choice: SslChoice,
    tls: Option<Arc<rustls::ClientConfig>>,
) -> Result<Client> {
    if choice == SslChoice::Disable {
        let (client, connection) = config.connect(NoTls).await.map_err(db)?;
        spawn_connection(connection);
        return Ok(client);
    }
    let cfg = tls.ok_or_else(|| Error::Database("TLS configuration missing".into()))?;
    let connector = tokio_postgres_rustls::MakeRustlsConnect::new((*cfg).clone());
    let (client, connection) = config.connect(connector).await.map_err(db)?;
    spawn_connection(connection);
    Ok(client)
}

fn spawn_connection<S, T>(connection: Connection<S, T>)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        // The client reports a closed connection on its next call; nothing else to do here.
        let _ = connection.await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sslmode_is_required_and_mapped() {
        let (_, c) = split_sslmode("postgres://u@h/db?sslmode=disable")
            .unwrap()
            .unwrap();
        assert_eq!(c, SslChoice::Disable);
        let (rewritten, c) = split_sslmode(
            "postgres://u@h/db?application_name=x&sslmode=verify-full&connect_timeout=5",
        )
        .unwrap()
        .unwrap();
        assert_eq!(c, SslChoice::VerifyFull);
        assert_eq!(
            rewritten,
            "postgres://u@h/db?application_name=x&sslmode=require&connect_timeout=5"
        );
        let (_, c) = split_sslmode("host=/tmp user=u sslmode=require")
            .unwrap()
            .unwrap();
        assert_eq!(c, SslChoice::Require);
        let err = split_sslmode("postgres://u@h/db?sslmode=prefer")
            .err()
            .unwrap();
        assert!(err.to_string().contains("prefer"), "{err}");
    }

    #[test]
    fn a_missing_sslmode_is_disable_only_for_local_hosts() {
        assert_eq!(
            implicit_choice("postgres://u@localhost/db").unwrap(),
            SslChoice::Disable
        );
        assert_eq!(
            implicit_choice("postgres://u@127.0.0.1:5432/db").unwrap(),
            SslChoice::Disable
        );
        assert_eq!(
            implicit_choice("postgres://u@[::1]/db").unwrap(),
            SslChoice::Disable
        );
        assert_eq!(
            implicit_choice("postgres://u@/db?host=/var/run/postgresql").unwrap(),
            SslChoice::Disable
        );
        assert_eq!(
            implicit_choice("host=/tmp user=u").unwrap(),
            SslChoice::Disable
        );
        let remote = implicit_choice("postgres://u@db.example.com/db")
            .err()
            .unwrap();
        assert!(remote.to_string().contains("sslmode"), "{remote}");
        assert!(parse_url("postgres://u@db.example.com/db").is_err());
        let (_, choice) = parse_url("postgres://u@localhost/db").unwrap();
        assert_eq!(choice, SslChoice::Disable);
    }
}
