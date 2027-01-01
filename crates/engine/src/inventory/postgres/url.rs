use crate::inventory::StoreError;
use sqlx::{
    ConnectOptions,
    postgres::{PgConnectOptions, PgSslMode},
};
use std::fmt;
use std::net::IpAddr;

#[derive(Clone)]
pub struct DatabaseUrl(String);

impl DatabaseUrl {
    pub fn parse(value: &str) -> Result<Self, StoreError> {
        if value.len() > 8_192
            || !(value.starts_with("postgres://") || value.starts_with("postgresql://"))
        {
            return Err(StoreError::Invalid("invalid PostgreSQL database URL"));
        }
        parse_options(value)?;
        Ok(Self(value.to_owned()))
    }

    pub(super) fn options(&self) -> Result<PgConnectOptions, StoreError> {
        parse_options(&self.0)
    }
}

impl fmt::Display for DatabaseUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("postgresql://***")
    }
}

impl fmt::Debug for DatabaseUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("DatabaseUrl(postgresql://***)")
    }
}

fn parse_options(value: &str) -> Result<PgConnectOptions, StoreError> {
    const INVALID: StoreError = StoreError::Invalid("invalid PostgreSQL database URL");
    let url = value.parse().map_err(|_| INVALID)?;
    let options = PgConnectOptions::from_url(&url).map_err(|_| INVALID)?;
    let override_address = url
        .query_pairs()
        .filter(|(key, _)| key == "hostaddr")
        .try_fold(None, |_, (_, value)| {
            value.parse::<IpAddr>().map(Some).map_err(|_| INVALID)
        })?;
    let override_address = match override_address {
        Some(address) => Some(address),
        None => std::env::var("PGHOSTADDR")
            .ok()
            .filter(|v| !v.is_empty())
            .map(|v| v.parse::<IpAddr>().map_err(|_| INVALID))
            .transpose()?,
    };
    validate_transport(&options, override_address)?;
    Ok(options)
}

fn validate_transport(
    options: &PgConnectOptions,
    override_address: Option<IpAddr>,
) -> Result<(), StoreError> {
    let host = options.get_host();
    if options.get_socket().is_some()
        || host.starts_with('/')
        || matches!(
            options.get_ssl_mode(),
            PgSslMode::VerifyCa | PgSslMode::VerifyFull
        )
    {
        return Ok(());
    }
    if is_loopback(host) && override_address.is_none_or(|ip| ip.is_loopback()) {
        return Ok(());
    }
    Err(StoreError::Invalid(
        "remote PostgreSQL connections require certificate verification (use sslmode=verify-full)",
    ))
}

fn is_loopback(host: &str) -> bool {
    let ip = match host.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Some(inner) => inner,
        None => host,
    };
    host.eq_ignore_ascii_case("localhost")
        || ip
            .parse::<IpAddr>()
            .is_ok_and(|item_ip| item_ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::DatabaseUrl;

    #[test]
    fn remote_connections_require_tls_but_local_transports_can_use_plaintext() {
        for url in [
            "postgres://db.example/inventory?sslmode=require",
            "postgres://localhost/inventory?hostaddr=invalid",
            "postgres://db.example/inventory?sslmode=disable",
            "postgres://db.example/inventory?sslmode=prefer",
            "postgres://localhost/inventory?host=db.example&sslmode=allow",
            "postgres://localhost/inventory?host%61ddr=192.0.2.1&sslmode=disable",
            "postgres://[2001:db8::1]/inventory?sslmode=require&ssl-mode=prefer",
        ] {
            assert!(DatabaseUrl::parse(url).is_err());
        }
        for url in [
            "postgres://127.0.0.1/inventory?sslmode=disable&hostaddr=127.0.0.1",
            "postgres://localhost/inventory?sslmode=disable&hostaddr=127.0.0.1",
            "postgres://[::1]/inventory?sslmode=disable&hostaddr=::1",
            "postgres://localhost/inventory?host=/tmp&sslmode=disable",
            "postgres://db.example/inventory?sslmode=verify-ca",
            "postgres://db.example/inventory?sslmode=verify-full",
        ] {
            assert!(DatabaseUrl::parse(url).is_ok());
        }
    }
}
