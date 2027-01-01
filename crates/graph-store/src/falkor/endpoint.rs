use crate::GraphError;
use redis::{Client, ConnectionAddr};
use std::net::IpAddr;

pub(super) fn connect(endpoint: &str) -> Result<(Client, String), GraphError> {
    if endpoint.chars().any(char::is_control) || endpoint.len() > 4096 {
        return Err(invalid_endpoint());
    }
    let client = Client::open(endpoint).map_err(|_| invalid_endpoint())?;
    let info = client.get_connection_info();
    let db = info.redis_settings().db();
    let explicit_zero = db == 0
        && endpoint
            .split(['?', '#'])
            .next()
            .is_some_and(|path| path.ends_with("/0"));
    let mut identity = match info.addr() {
        ConnectionAddr::Tcp(host, port) if loopback(host) => identity("redis", host, *port, db),
        ConnectionAddr::TcpTls {
            host,
            port,
            insecure: false,
            ..
        } => identity("rediss", host, *port, db),
        ConnectionAddr::Unix(path) => {
            let inner_path = path
                .to_str()
                .filter(|s| !s.chars().any(char::is_control))
                .ok_or_else(invalid_endpoint)?;
            format!("redis+unix://{inner_path}?db={db}")
        }
        _ => {
            return Err(unverified_tls());
        }
    };
    if explicit_zero
        && matches!(
            info.addr(),
            ConnectionAddr::Tcp(..) | ConnectionAddr::TcpTls { .. }
        )
    {
        identity.push_str("/0");
    }
    Ok((client, identity))
}

fn invalid_endpoint() -> GraphError {
    GraphError::Command("invalid graph endpoint".into())
}
fn unverified_tls() -> GraphError {
    GraphError::Command("remote graph endpoints require verified TLS (rediss://)".into())
}

fn loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn identity(scheme: &str, host: &str, port: u16, db: i64) -> String {
    let parsed_host = match host.parse::<IpAddr>() {
        Ok(IpAddr::V6(addr)) => format!("[{addr}]"),
        _ => host.to_ascii_lowercase(),
    };
    let base = format!("{scheme}://{parsed_host}:{port}");
    if db == 0 {
        base
    } else {
        format!("{base}/{db}")
    }
}

#[cfg(test)]
mod tests {
    use super::super::FalkorDb;
    use crate::GraphBackend;

    #[test]
    fn destination_only_identifies_protocol_host_port_database_and_graph()
    -> Result<(), crate::GraphError> {
        for (input, expected) in [
            (
                "redis://user:sample@127.0.0.1:6379/0",
                "redis://127.0.0.1:6379/0",
            ),
            ("redis://localhost/1", "redis://localhost:6379/1"),
            ("redis://[::1]:9998/", "redis://[::1]:9998"),
            (
                "rediss://user:sample@graph.example.test:9999/4",
                "rediss://graph.example.test:9999/4",
            ),
        ] {
            let client = FalkorDb::connect(input, "topology")?;
            assert_eq!(client.target_identity(), Some((expected, "topology")));
        }
        Ok(())
    }

    #[test]
    fn invalid_and_unverified_remote_endpoints_fail_without_echoing_input() {
        for endpoint in [
            "redis://user:sample@graph.example.test:6380/",
            "rediss://user:sample@graph.example.test:6380/#insecure",
            "redis://user:sample@localhost.example.test/",
            "bad://user:sample@host",
        ] {
            let result = FalkorDb::connect(endpoint, "topology");
            assert!(result.is_err_and(|error| !error.to_string().contains("sample")));
        }
    }
}

#[cfg(test)]
mod invariant_tests;
