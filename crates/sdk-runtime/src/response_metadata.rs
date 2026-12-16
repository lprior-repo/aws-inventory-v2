use std::net::IpAddr;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use http::Uri;

#[derive(Clone, Debug, Default)]
pub struct ResponseBodyEof(Arc<OnceLock<Instant>>);

impl ResponseBodyEof {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_complete(&self) {
        self.0.get_or_init(Instant::now);
    }

    pub fn completed_at(&self) -> Option<Instant> {
        self.0.get().copied()
    }
}

pub fn drops_endpoint_prefix(service: &str, prefix: &str, endpoint: &str) -> bool {
    fixed_prefix(service, prefix) && loopback_https_override(endpoint)
}

fn loopback_https_override(endpoint: &str) -> bool {
    let Ok(uri) = endpoint.parse::<Uri>() else {
        return false;
    };
    uri.scheme_str() == Some("https")
        && uri.authority().is_some_and(|authority| {
            let host = authority.host();
            let literal = host
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
                .unwrap_or(host);
            !authority.as_str().contains('@')
                && (host.eq_ignore_ascii_case("localhost")
                    || literal.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback()))
        })
}

// Only fixed Smithy labels for services in the inventory catalog. Dynamic
// prefixes (notably bucket names) must retain their routing semantics.
fn fixed_prefix(service: &str, prefix: &str) -> bool {
    matches!(
        (service, prefix),
        ("IoTSiteWise", "api." | "data." | "monitor.")
            | ("IoTTwinMaker" | "MWAA" | "WorkSpaces Thin Client", "api.")
            | ("deadline", "management.")
            | ("DevOps Agent", "cp." | "dp.")
            | ("HealthLake", "datatransformation.")
            | (
                "Omics",
                "analytics-" | "control-storage-" | "tags-" | "workflows-"
            )
            | (
                "Location",
                "cp.geofencing."
                    | "cp.maps."
                    | "cp.metadata."
                    | "cp.places."
                    | "cp.routes."
                    | "cp.tracking."
                    | "geofencing."
                    | "metadata."
                    | "tracking."
            )
    )
}

// S3 Control resolves the account subdomain itself, outside EndpointPrefix.
// The signed account header still identifies the account on the emulator.
pub fn local_control_uri(endpoint: &str, request: &str, account: &str) -> Option<String> {
    if account.len() != 12
        || !account.bytes().all(|byte| byte.is_ascii_digit())
        || !loopback_https_override(endpoint)
    {
        return None;
    }
    let base = endpoint.parse::<Uri>().ok()?;
    let mut parts = request.parse::<Uri>().ok()?.into_parts();
    let authority = base.authority()?;
    let suffix = parts
        .authority
        .as_ref()?
        .as_str()
        .strip_prefix(account)?
        .strip_prefix('.')?;
    if parts.scheme != base.scheme().cloned() || suffix != authority.as_str() {
        return None;
    }
    parts.authority = Some(authority.clone());
    Some(Uri::from_parts(parts).ok()?.to_string())
}

#[cfg(test)]
mod loopback_endpoint_tests {
    use super::*;

    proptest::proptest! {
        #[test]
        fn only_valid_accounts_rewrite_and_preserve_the_exact_path(
            account in "[0-9]{10,14}|[a-z]{12}",
            token in "[a-zA-Z0-9_-]{1,32}",
            port in 1024_u16..=65535,
        ) {
            let endpoint = format!("https://127.0.0.1:{port}");
            let path = format!("/jobs/%2F?token={token}%2B");
            let request = format!("https://{account}.127.0.0.1:{port}{path}");
            let expected = (account.len() == 12 && account.parse::<u64>().is_ok())
                .then(|| format!("{endpoint}{path}"));
            proptest::prop_assert_eq!(local_control_uri(&endpoint, &request, &account), expected);
        }
    }

    #[test]
    fn fixed_prefix_requires_the_modeled_service_and_literal() {
        for (service, prefix) in [
            ("IoTSiteWise", "monitor."),
            ("Location", "cp.maps."),
            ("Omics", "workflows-"),
            ("deadline", "management."),
            ("MWAA", "api."),
        ] {
            assert!(fixed_prefix(service, prefix));
            assert!(!fixed_prefix("S3", prefix));
            assert!(!fixed_prefix(service, "bucket."));
        }
    }

    #[test]
    fn control_rewrites_only_the_exact_loopback_origin_and_matching_account() {
        let endpoint = "https://127.0.0.1:8443";
        let request = "https://123456789012.127.0.0.1:8443/jobs?token=%2B";
        let account = "123456789012";
        assert_eq!(
            local_control_uri(endpoint, request, account).as_deref(),
            Some("https://127.0.0.1:8443/jobs?token=%2B")
        );
        assert_eq!(local_control_uri(endpoint, request, "123456789013"), None);
        assert_eq!(
            local_control_uri("https://127.0.0.1:8444", request, account),
            None
        );
        assert_eq!(
            local_control_uri(
                "https://example.org",
                "https://123456789012.example.org/jobs",
                account
            ),
            None
        );
        assert_eq!(
            local_control_uri(endpoint, "http://123456789012.127.0.0.1:8443/jobs", account),
            None
        );
    }

    #[test]
    fn only_explicit_https_loopback_endpoints_qualify() {
        for endpoint in [
            "https://127.0.0.1:8443",
            "https://localhost:8443/path",
            "https://[::1]:8443",
            "https://LOCALHOST",
        ] {
            assert!(loopback_https_override(endpoint), "{endpoint}");
        }
        for endpoint in [
            "https://monitor.iotsitewise.us-east-1.amazonaws.com",
            "https://localhost.example",
            "https://127.1.example",
            "https://10.0.0.1",
            "https://example.com@127.0.0.1",
            "http://127.0.0.1",
            "127.0.0.1",
            "https://[::]",
        ] {
            assert!(!loopback_https_override(endpoint), "{endpoint}");
        }
    }
}
