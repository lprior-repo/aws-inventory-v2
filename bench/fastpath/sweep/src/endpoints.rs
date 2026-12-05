//! Endpoint resolution for the `aws` partition, plus `--endpoint-override`.
//!
//! Regional operations go to `{endpointPrefix}.{region}.amazonaws.com`. A few
//! services are global: IAM, Route 53 and CloudFront have one endpoint signed
//! for us-east-1, and S3 ListBuckets goes to the us-east-1 host. Those run
//! once, under the region name `global`.

use crate::{Error, Result};
use fastpath::OpMeta;

/// Region column value and signing region for global endpoints.
pub const GLOBAL_REGION: &str = "global";
pub const GLOBAL_SIGNING_REGION: &str = "us-east-1";
/// Region used for GetCallerIdentity, which always goes to the regional STS endpoint.
pub const IDENTITY_REGION: &str = "us-east-1";

/// One host a chain talks to. `host` is the real AWS host: it goes into the
/// Host header, the TLS server name and the signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// Value of the `region` column, `global` for global endpoints.
    pub region: String,
    pub host: String,
    pub signing_region: String,
}

/// Global host for an operation, or `None` when the operation is regional.
pub fn global_host(meta: &OpMeta) -> Option<String> {
    match meta.service_endpoint_prefix {
        prefix @ ("iam" | "route53" | "cloudfront") => Some(format!("{prefix}.amazonaws.com")),
        "s3" if meta.operation == "ListBuckets" => {
            Some(format!("s3.{GLOBAL_SIGNING_REGION}.amazonaws.com"))
        }
        _ => None,
    }
}

/// Routes for one operation over `regions`: one global route, or one per region.
pub fn routes(meta: &OpMeta, regions: &[String]) -> Vec<Route> {
    if let Some(host) = global_host(meta) {
        return vec![Route {
            region: GLOBAL_REGION.to_owned(),
            host,
            signing_region: GLOBAL_SIGNING_REGION.to_owned(),
        }];
    }
    regions
        .iter()
        .map(|region| Route {
            region: region.clone(),
            host: format!("{}.{region}.amazonaws.com", meta.service_endpoint_prefix),
            signing_region: region.clone(),
        })
        .collect()
}

/// The route for GetCallerIdentity, always the us-east-1 regional STS endpoint.
pub fn identity_route(meta: &OpMeta) -> Route {
    Route {
        region: IDENTITY_REGION.to_owned(),
        host: format!(
            "{}.{IDENTITY_REGION}.amazonaws.com",
            meta.service_endpoint_prefix
        ),
        signing_region: IDENTITY_REGION.to_owned(),
    }
}

/// Refuses regions outside the `aws` partition. Their endpoints, credentials and
/// signing differ, and this tool only builds `*.amazonaws.com` hosts.
pub fn check_partition(region: &str) -> Result<()> {
    const OTHER: [&str; 4] = ["cn-", "us-gov-", "us-iso", "eusc-"];
    if OTHER.iter().any(|prefix| region.starts_with(prefix)) {
        return Err(Error::Usage(format!(
            "{region} is not in the aws partition; China (cn-), GovCloud (us-gov-), \
             us-iso/us-isob and European Sovereign Cloud (eusc-) regions are not supported"
        )));
    }
    Ok(())
}

/// A region name that is safe to put in a host name: lower-case letters,
/// digits and hyphens, with at least one hyphen (`eu-west-1`).
pub fn valid_region(name: &str) -> bool {
    name.len() <= 40
        && name.contains('-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `--endpoint-override`: every connection goes to `authority`, while Host,
/// TLS server name and signature keep the real AWS host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Override {
    pub tls: bool,
    /// `host:port`, with brackets around IPv6 literals.
    pub authority: String,
}

impl Override {
    /// Parses `http://host[:port][/]` or `https://host[:port][/]`. Default ports are 80 and 443.
    pub fn parse(url: &str) -> Result<Self> {
        let bad = |why: &str| Error::Endpoint(format!("--endpoint-override {why}"));
        let (tls, rest) = if let Some(rest) = url.strip_prefix("https://") {
            (true, rest)
        } else if let Some(rest) = url.strip_prefix("http://") {
            (false, rest)
        } else {
            return Err(bad("must start with http:// or https://"));
        };
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        if rest.is_empty()
            || rest
                .bytes()
                .any(|b| matches!(b, b'/' | b'@' | b'?' | b'#') || b.is_ascii_whitespace())
        {
            return Err(bad("must be scheme, host and optional port only"));
        }
        let default_port = if tls { 443 } else { 80 };
        Ok(Self {
            tls,
            authority: with_port(rest, default_port)
                .ok_or_else(|| bad("has an invalid host or port"))?,
        })
    }
}

fn with_port(authority: &str, default: u16) -> Option<String> {
    let closing = authority.find(']');
    let colons = authority.matches(':').count();
    let has_port = match (authority.rfind(':'), closing) {
        (Some(colon), Some(close)) => colon > close,
        (Some(colon), None) => {
            if colons > 1 {
                return None; // bare IPv6 literal must be bracketed
            }
            colon > 0
        }
        (None, _) => false,
    };
    if !has_port {
        return Some(format!("{authority}:{default}"));
    }
    let colon = authority.rfind(':')?;
    let port: u16 = authority[colon + 1..].parse().ok()?;
    if port == 0 || colon == 0 {
        return None;
    }
    Some(authority.to_owned())
}

/// Address to connect to for `route`: the override when set, else the real host on 443.
pub fn connect_authority(route: &Route, over: Option<&Override>) -> String {
    match over {
        Some(o) => o.authority.clone(),
        None => format!("{}:443", route.host),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta_for(prefix: &'static str, operation: &'static str) -> OpMeta {
        OpMeta {
            operation,
            service_endpoint_prefix: prefix,
            signing_name: prefix,
            protocol: "awsJson1_1",
            method: "POST",
            path: "/",
            target: None,
            content_type: "application/x-amz-json-1.1",
            paginated: false,
            max_page_size: None,
            table: "t",
            shard: None,
        }
    }

    fn regions() -> Vec<String> {
        vec!["us-east-1".to_owned(), "eu-west-1".to_owned()]
    }

    #[test]
    fn every_generated_op_resolves_to_its_real_host() {
        let regions = regions();
        let mut global = Vec::new();
        for entry in fastpath::ops::ALL {
            let routes = routes(&entry.meta, &regions);
            assert!(!routes.is_empty(), "{}", entry.meta.operation);
            if routes.len() == 1 && routes[0].region == GLOBAL_REGION {
                global.push(entry.meta.operation);
                continue;
            }
            assert_eq!(routes.len(), 2, "{}", entry.meta.operation);
            for (route, region) in routes.iter().zip(&regions) {
                let want = format!(
                    "{}.{region}.amazonaws.com",
                    entry.meta.service_endpoint_prefix
                );
                assert_eq!(route.host, want);
                assert_eq!(&route.signing_region, region);
            }
        }
        global.sort_unstable();
        let mut want = vec![
            "ListBuckets",
            "ListDistributions",
            "ListGroups",
            "ListHostedZones",
            "ListInstanceProfiles",
            "ListPolicies",
            "ListRoles",
            "ListUsers",
        ];
        want.sort_unstable();
        assert_eq!(global, want);
    }

    #[test]
    fn global_services_use_one_endpoint_signed_for_us_east_1() {
        let iam = routes(&meta_for("iam", "ListUsers"), &regions());
        assert_eq!(iam[0].host, "iam.amazonaws.com");
        assert_eq!(iam[0].signing_region, GLOBAL_SIGNING_REGION);
        let r53 = routes(&meta_for("route53", "ListHostedZones"), &regions());
        assert_eq!(r53[0].host, "route53.amazonaws.com");
        let cf = routes(&meta_for("cloudfront", "ListDistributions"), &regions());
        assert_eq!(cf[0].host, "cloudfront.amazonaws.com");
    }

    #[test]
    fn s3_list_buckets_is_global_but_other_s3_ops_are_regional() {
        let list = routes(&meta_for("s3", "ListBuckets"), &regions());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].host, "s3.us-east-1.amazonaws.com");
        let other = routes(&meta_for("s3", "GetBucketLocation"), &regions());
        assert_eq!(other[1].host, "s3.eu-west-1.amazonaws.com");
    }

    #[test]
    fn identity_is_the_us_east_1_sts_endpoint() {
        let route = identity_route(&meta_for("sts", "GetCallerIdentity"));
        assert_eq!(route.host, "sts.us-east-1.amazonaws.com");
        assert_eq!(route.region, "us-east-1");
    }

    #[test]
    fn region_names_must_be_safe_host_labels() {
        assert!(valid_region("us-east-1"));
        assert!(valid_region("ap-southeast-7"));
        assert!(!valid_region("us_east_1"));
        assert!(!valid_region("US-EAST-1"));
        assert!(!valid_region("evil.com"));
        assert!(!valid_region("-us-east-1"));
        assert!(!valid_region("useast1"));
    }

    #[test]
    fn override_accepts_scheme_host_and_port_only() {
        let o = Override::parse("https://127.0.0.1:8443/").unwrap();
        assert!(o.tls);
        assert_eq!(o.authority, "127.0.0.1:8443");
        assert_eq!(
            Override::parse("http://localhost").unwrap().authority,
            "localhost:80"
        );
        assert_eq!(
            Override::parse("https://mock").unwrap().authority,
            "mock:443"
        );
        assert_eq!(
            Override::parse("http://[::1]:9000").unwrap().authority,
            "[::1]:9000"
        );
        assert_eq!(
            Override::parse("http://[::1]").unwrap().authority,
            "[::1]:80"
        );
        for bad in [
            "ftp://x",
            "127.0.0.1:9000",
            "http://",
            "http://host/path",
            "http://user@host",
            "http://host:0",
            "http://host:99999",
            "http://::1",
            "http://host name",
        ] {
            assert!(Override::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn connect_target_is_override_or_real_host() {
        let route = Route {
            region: "us-east-1".into(),
            host: "ec2.us-east-1.amazonaws.com".into(),
            signing_region: "us-east-1".into(),
        };
        assert_eq!(
            connect_authority(&route, None),
            "ec2.us-east-1.amazonaws.com:443"
        );
        let over = Override::parse("http://127.0.0.1:7000").unwrap();
        assert_eq!(connect_authority(&route, Some(&over)), "127.0.0.1:7000");
    }
}
