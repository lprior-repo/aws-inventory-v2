
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub const GLOBAL_REGION: &str = "global";

pub const MAX_CACHED_ENDPOINTS: usize = 8_192;

const MAX_SERVICE_LEN: usize = 64;
const MAX_REGION_LEN: usize = 40;
const MAX_CACHE_KEY_LEN: usize = MAX_SERVICE_LEN
    .saturating_add(1)
    .saturating_add(MAX_REGION_LEN);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Partition {
    Aws,
    AwsCn,
    AwsUsGov,
}

impl Partition {
    pub fn from_region(region: &str) -> Self {
        if region.starts_with("cn-") {
            Self::AwsCn
        } else if region.starts_with("us-gov-") {
            Self::AwsUsGov
        } else {
            Self::Aws
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Aws => "aws",
            Self::AwsCn => "aws-cn",
            Self::AwsUsGov => "aws-us-gov",
        }
    }

    pub const fn dns_suffix(self) -> &'static str {
        match self {
            Self::Aws => "amazonaws.com",
            Self::AwsCn => "amazonaws.com.cn",
            Self::AwsUsGov => "amazonaws.com",
        }
    }

    pub const fn global_signing_region(self) -> &'static str {
        match self {
            Self::Aws => "us-east-1",
            Self::AwsCn => "cn-northwest-1",
            Self::AwsUsGov => "us-gov-west-1",
        }
    }
}

impl fmt::Display for Partition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum S3AddressingStyle {
    VirtualHosted,
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EndpointError {
    InvalidRegion(String),
    InvalidService(String),
    InvalidOverride(String),
    InvalidBucket(String),
}

impl fmt::Display for EndpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRegion(r) => write!(f, "invalid AWS region: {r}"),
            Self::InvalidService(s) => write!(f, "invalid AWS service endpoint prefix: {s}"),
            Self::InvalidOverride(msg) => write!(f, "invalid endpoint override: {msg}"),
            Self::InvalidBucket(b) => write!(f, "invalid S3 bucket name: {b}"),
        }
    }
}

impl std::error::Error for EndpointError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndpointOverride {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path_prefix: String,
}

impl EndpointOverride {
    pub fn parse(url: &str) -> Result<Self, EndpointError> {
        let (scheme, default_port, rest) = if let Some(r) = url.strip_prefix("https://") {
            ("https".to_owned(), 443u16, r)
        } else if let Some(r) = url.strip_prefix("http://") {
            ("http".to_owned(), 80u16, r)
        } else {
            return Err(EndpointError::InvalidOverride(
                "must start with http:// or https://".to_owned(),
            ));
        };

        if rest.is_empty()
            || rest
                .bytes()
                .any(|b| matches!(b, b'@' | b'?' | b'#') || b.is_ascii_whitespace())
        {
            return Err(EndpointError::InvalidOverride(
                "must contain scheme, host, optional port, and optional path only".to_owned(),
            ));
        }

        let (authority, raw_path) = match rest.find('/').and_then(|idx| rest.split_at_checked(idx))
        {
            Some(parts) => parts,
            None => (rest, ""),
        };

        if authority.is_empty() {
            return Err(EndpointError::InvalidOverride(
                "missing host in override URL".to_owned(),
            ));
        }

        let (host, port) = parse_authority(authority, default_port)?;
        let path_prefix = raw_path.trim_end_matches('/').to_owned();

        Ok(Self {
            scheme,
            host,
            port,
            path_prefix,
        })
    }

    pub fn is_tls(&self) -> bool {
        self.scheme == "https"
    }

    pub fn host_header(&self) -> String {
        let is_default = (self.scheme == "https" && self.port == 443)
            || (self.scheme == "http" && self.port == 80);
        if is_default {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

fn parse_authority(authority: &str, default_port: u16) -> Result<(String, u16), EndpointError> {
    if authority.starts_with('[') {
        let Some(after_idx) = authority.find(']').and_then(|end| end.checked_add(1)) else {
            return Err(EndpointError::InvalidOverride(
                "unclosed IPv6 literal".to_owned(),
            ));
        };
        let Some((host_part, after)) = authority.split_at_checked(after_idx) else {
            return Err(EndpointError::InvalidOverride(
                "malformed IPv6 authority".to_owned(),
            ));
        };
        if after.is_empty() {
            Ok((host_part.to_owned(), default_port))
        } else if let Some(p_str) = after.strip_prefix(':') {
            Ok((host_part.to_owned(), parse_port(p_str)?))
        } else {
            Err(EndpointError::InvalidOverride(
                "malformed IPv6 authority".to_owned(),
            ))
        }
    } else if let Some((h, p_str)) = authority.rsplit_once(':') {
        if h.is_empty() {
            return Err(EndpointError::InvalidOverride("empty host".to_owned()));
        }
        Ok((h.to_owned(), parse_port(p_str)?))
    } else {
        Ok((authority.to_owned(), default_port))
    }
}

fn parse_port(s: &str) -> Result<u16, EndpointError> {
    let port = s
        .parse::<u16>()
        .map_err(|_| EndpointError::InvalidOverride(format!("invalid port: {s}")))?;
    if port == 0 {
        return Err(EndpointError::InvalidOverride(
            "port must be non-zero".to_owned(),
        ));
    }
    Ok(port)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedEndpoint {
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub path_prefix: String,
    pub signing_region: String,
    pub signing_service: String,
    pub partition: Partition,
    pub is_global: bool,
}

impl ResolvedEndpoint {
    pub fn is_tls(&self) -> bool {
        self.scheme == "https"
    }

    pub fn host_header(&self) -> String {
        let is_default = (self.scheme == "https" && self.port == 443)
            || (self.scheme == "http" && self.port == 80);
        if is_default {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }

    pub fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub fn url(&self) -> String {
        format!(
            "{}://{}{}",
            self.scheme,
            self.host_header(),
            self.path_prefix
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedEndpoint {
    pub endpoint: ResolvedEndpoint,
    pub host_header: Box<str>,
    pub authority: Box<str>,
}

impl CachedEndpoint {
    pub fn from_resolved(endpoint: ResolvedEndpoint) -> Self {
        let host_header = endpoint.host_header().into_boxed_str();
        let authority = endpoint.authority().into_boxed_str();
        Self {
            endpoint,
            host_header,
            authority,
        }
    }

    #[inline]
    pub fn host_header(&self) -> &str {
        &self.host_header
    }

    #[inline]
    pub fn authority(&self) -> &str {
        &self.authority
    }
}

#[derive(Clone, Debug)]
pub struct EndpointCache {
    resolver: EndpointResolver,
    entries: HashMap<Arc<str>, Arc<CachedEndpoint>>,
    order: VecDeque<Arc<str>>,
    max_entries: usize,
}

impl EndpointCache {
    pub fn new(resolver: EndpointResolver) -> Self {
        Self::with_max_entries(resolver, MAX_CACHED_ENDPOINTS)
    }

    pub fn with_max_entries(resolver: EndpointResolver, max_entries: usize) -> Self {
        Self {
            resolver,
            entries: HashMap::new(),
            order: VecDeque::new(),
            max_entries: max_entries.min(MAX_CACHED_ENDPOINTS),
        }
    }

    pub fn resolver(&self) -> &EndpointResolver {
        &self.resolver
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }

    pub fn get_cached(&self, service: &str, region: &str) -> Option<Arc<CachedEndpoint>> {
        let mut key_buf = [0u8; MAX_CACHE_KEY_LEN];
        let key = format_cache_key(service, region, &mut key_buf)?;
        self.entries.get(key).map(Arc::clone)
    }

    pub fn resolve_cached(
        &mut self,
        service: &str,
        region: &str,
    ) -> Result<Arc<CachedEndpoint>, EndpointError> {
        let mut key_buf = [0u8; MAX_CACHE_KEY_LEN];
        if let Some(key) = format_cache_key(service, region, &mut key_buf) {
            if let Some(cached) = self.entries.get(key) {
                return Ok(Arc::clone(cached));
            }
            let resolved = self.resolver.resolve(service, region)?;
            let cached = Arc::new(CachedEndpoint::from_resolved(resolved));
            if self.max_entries > 0 {
                if self.entries.len() >= self.max_entries {
                    if let Some(oldest) = self.order.pop_front() {
                        let _ = self.entries.remove(oldest.as_ref());
                    }
                }
                let owned_key: Arc<str> = Arc::from(key);
                self.order.push_back(Arc::clone(&owned_key));
                let _ = self.entries.insert(owned_key, Arc::clone(&cached));
            }
            return Ok(cached);
        }

        let resolved = self.resolver.resolve(service, region)?;
        Ok(Arc::new(CachedEndpoint::from_resolved(resolved)))
    }
}

impl Default for EndpointCache {
    fn default() -> Self {
        Self::new(EndpointResolver::new())
    }
}

#[derive(Clone, Debug)]
pub struct SharedEndpointCache {
    inner: Arc<RwLock<EndpointCache>>,
}

impl SharedEndpointCache {
    pub fn new(resolver: EndpointResolver) -> Self {
        Self {
            inner: Arc::new(RwLock::new(EndpointCache::new(resolver))),
        }
    }

    pub fn with_max_entries(resolver: EndpointResolver, max_entries: usize) -> Self {
        Self {
            inner: Arc::new(RwLock::new(EndpointCache::with_max_entries(
                resolver,
                max_entries,
            ))),
        }
    }

    pub fn resolve_cached(
        &self,
        service: &str,
        region: &str,
    ) -> Result<Arc<CachedEndpoint>, EndpointError> {
        {
            let guard = self.read_guard();
            if let Some(hit) = guard.get_cached(service, region) {
                return Ok(hit);
            }
        }
        let mut guard = self.write_guard();
        guard.resolve_cached(service, region)
    }

    pub fn len(&self) -> usize {
        self.read_guard().len()
    }

    pub fn is_empty(&self) -> bool {
        self.read_guard().is_empty()
    }

    pub fn max_entries(&self) -> usize {
        self.read_guard().max_entries()
    }

    pub fn clear(&self) {
        self.write_guard().clear();
    }

    fn read_guard(&self) -> RwLockReadGuard<'_, EndpointCache> {
        match self.inner.read() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn write_guard(&self) -> RwLockWriteGuard<'_, EndpointCache> {
        match self.inner.write() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

impl Default for SharedEndpointCache {
    fn default() -> Self {
        Self::new(EndpointResolver::new())
    }
}

fn format_cache_key<'a>(
    service: &str,
    region: &str,
    buf: &'a mut [u8; MAX_CACHE_KEY_LEN],
) -> Option<&'a str> {
    let s_bytes = service.as_bytes();
    let r_bytes = region.as_bytes();
    if s_bytes.len() > MAX_SERVICE_LEN
        || r_bytes.len() > MAX_REGION_LEN
        || s_bytes.contains(&b'|')
        || r_bytes.contains(&b'|')
    {
        return None;
    }
    let sep_idx = s_bytes.len();
    let r_start = sep_idx.checked_add(1)?;
    let total_len = r_start.checked_add(r_bytes.len())?;

    buf.get_mut(..sep_idx)?.copy_from_slice(s_bytes);
    *buf.get_mut(sep_idx)? = b'|';
    buf.get_mut(r_start..total_len)?.copy_from_slice(r_bytes);

    let key_bytes = buf.get(..total_len)?;
    std::str::from_utf8(key_bytes).ok()
}

#[derive(Clone, Debug, Default)]
pub struct EndpointResolver {
    override_endpoint: Option<EndpointOverride>,
    s3_force_path_style: bool,
    sts_regional_endpoints: bool,
}

impl EndpointResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_endpoint_override(mut self, url: &str) -> Result<Self, EndpointError> {
        self.override_endpoint = Some(EndpointOverride::parse(url)?);
        Ok(self)
    }

    pub fn with_s3_force_path_style(mut self, force: bool) -> Self {
        self.s3_force_path_style = force;
        self
    }

    pub fn with_sts_regional_endpoints(mut self, regional: bool) -> Self {
        self.sts_regional_endpoints = regional;
        self
    }

    pub fn is_global_service(service: &str) -> bool {
        matches!(
            service,
            "iam" | "route53" | "cloudfront" | "waf" | "sts" | "organizations"
        )
    }

    pub fn resolve(&self, service: &str, region: &str) -> Result<ResolvedEndpoint, EndpointError> {
        validate_service(service)?;
        if region != GLOBAL_REGION && !valid_region(region) {
            return Err(EndpointError::InvalidRegion(region.to_owned()));
        }

        let partition = Partition::from_region(region);
        let signing_service = signing_service_name(service).to_owned();

        let (host, signing_region, is_global) = if let Some((global_host, sign_region)) =
            self.global_endpoint(service, region, partition)
        {
            (global_host, sign_region, true)
        } else {
            let effective_region = if region == GLOBAL_REGION {
                partition.global_signing_region()
            } else {
                region
            };
            let host = format!("{service}.{effective_region}.{}", partition.dns_suffix());
            (host, effective_region.to_owned(), false)
        };

        Ok(self.apply_override(ResolvedEndpoint {
            scheme: "https".to_owned(),
            host,
            port: 443,
            path_prefix: String::new(),
            signing_region,
            signing_service,
            partition,
            is_global,
        }))
    }

    pub fn resolve_s3(
        &self,
        region: &str,
        bucket: Option<&str>,
        style: Option<S3AddressingStyle>,
    ) -> Result<ResolvedEndpoint, EndpointError> {
        if region != GLOBAL_REGION && !valid_region(region) {
            return Err(EndpointError::InvalidRegion(region.to_owned()));
        }
        let partition = Partition::from_region(region);
        let effective_region = if region == GLOBAL_REGION {
            partition.global_signing_region()
        } else {
            region
        };
        let base_host = format!("s3.{effective_region}.{}", partition.dns_suffix());

        let Some(bucket_name) = bucket else {
            return Ok(self.apply_override(ResolvedEndpoint {
                scheme: "https".to_owned(),
                host: base_host,
                port: 443,
                path_prefix: String::new(),
                signing_region: effective_region.to_owned(),
                signing_service: "s3".to_owned(),
                partition,
                is_global: region == GLOBAL_REGION,
            }));
        };

        if bucket_name.is_empty() || bucket_name.contains('/') || bucket_name.contains('\\') {
            return Err(EndpointError::InvalidBucket(bucket_name.to_owned()));
        }

        let requested_style = style.unwrap_or(if self.s3_force_path_style {
            S3AddressingStyle::Path
        } else {
            S3AddressingStyle::VirtualHosted
        });

        let use_virtual = matches!(requested_style, S3AddressingStyle::VirtualHosted)
            && !self.s3_force_path_style
            && self.override_endpoint.is_none()
            && is_virtual_host_compatible_bucket(bucket_name);

        let (host, path_prefix) = if use_virtual {
            (format!("{bucket_name}.{base_host}"), String::new())
        } else {
            (base_host, format!("/{bucket_name}"))
        };

        Ok(self.apply_override(ResolvedEndpoint {
            scheme: "https".to_owned(),
            host,
            port: 443,
            path_prefix,
            signing_region: effective_region.to_owned(),
            signing_service: "s3".to_owned(),
            partition,
            is_global: false,
        }))
    }

    fn global_endpoint(
        &self,
        service: &str,
        region: &str,
        partition: Partition,
    ) -> Option<(String, String)> {
        match partition {
            Partition::Aws => match service {
                "iam" => Some(("iam.amazonaws.com".to_owned(), "us-east-1".to_owned())),
                "route53" => Some(("route53.amazonaws.com".to_owned(), "us-east-1".to_owned())),
                "cloudfront" => Some((
                    "cloudfront.amazonaws.com".to_owned(),
                    "us-east-1".to_owned(),
                )),
                "waf" => Some(("waf.amazonaws.com".to_owned(), "us-east-1".to_owned())),
                "organizations" => Some((
                    "organizations.us-east-1.amazonaws.com".to_owned(),
                    "us-east-1".to_owned(),
                )),
                "sts" if region == GLOBAL_REGION || !self.sts_regional_endpoints => {
                    Some(("sts.amazonaws.com".to_owned(), "us-east-1".to_owned()))
                }
                _ => None,
            },
            Partition::AwsUsGov => match service {
                "iam" => Some((
                    "iam.us-gov.amazonaws.com".to_owned(),
                    "us-gov-west-1".to_owned(),
                )),
                "route53" => Some((
                    "route53.us-gov.amazonaws.com".to_owned(),
                    "us-gov-west-1".to_owned(),
                )),
                "organizations" => Some((
                    "organizations.us-gov-west-1.amazonaws.com".to_owned(),
                    "us-gov-west-1".to_owned(),
                )),
                "sts" if region == GLOBAL_REGION => Some((
                    "sts.us-gov-west-1.amazonaws.com".to_owned(),
                    "us-gov-west-1".to_owned(),
                )),
                _ => None,
            },
            Partition::AwsCn => match service {
                "iam" => Some((
                    "iam.cn-north-1.amazonaws.com.cn".to_owned(),
                    "cn-north-1".to_owned(),
                )),
                "route53" => Some((
                    "route53.cn-northwest-1.amazonaws.com.cn".to_owned(),
                    "cn-northwest-1".to_owned(),
                )),
                "cloudfront" => Some((
                    "cloudfront.cn-northwest-1.amazonaws.com.cn".to_owned(),
                    "cn-northwest-1".to_owned(),
                )),
                "organizations" => Some((
                    "organizations.cn-northwest-1.amazonaws.com.cn".to_owned(),
                    "cn-northwest-1".to_owned(),
                )),
                "sts" if region == GLOBAL_REGION => Some((
                    "sts.cn-northwest-1.amazonaws.com.cn".to_owned(),
                    "cn-northwest-1".to_owned(),
                )),
                _ => None,
            },
        }
    }

    fn apply_override(&self, mut ep: ResolvedEndpoint) -> ResolvedEndpoint {
        if let Some(ov) = &self.override_endpoint {
            ep.scheme = ov.scheme.clone();
            ep.host = ov.host.clone();
            ep.port = ov.port;
            if !ov.path_prefix.is_empty() {
                if ep.path_prefix.is_empty() {
                    ep.path_prefix = ov.path_prefix.clone();
                } else {
                    ep.path_prefix = format!("{}{}", ov.path_prefix, ep.path_prefix);
                }
            }
        }
        ep
    }
}

pub fn valid_region(region: &str) -> bool {
    !region.is_empty()
        && region.len() <= MAX_REGION_LEN
        && region.contains('-')
        && !region.starts_with('-')
        && !region.ends_with('-')
        && region
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn validate_service(service: &str) -> Result<(), EndpointError> {
    if service.is_empty()
        || service.len() > MAX_SERVICE_LEN
        || service.starts_with('-')
        || service.ends_with('-')
        || !service
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
    {
        return Err(EndpointError::InvalidService(service.to_owned()));
    }
    Ok(())
}

fn signing_service_name(service: &str) -> &str {
    match service {
        "api.ecr" => "ecr",
        "runtime.sagemaker" => "sagemaker",
        "monitoring" => "monitoring",
        other => other,
    }
}

pub fn is_virtual_host_compatible_bucket(bucket: &str) -> bool {
    if !(3..=63).contains(&bucket.len()) {
        return false;
    }
    if bucket.contains('.') {
        return false;
    }
    let bytes = bucket.as_bytes();
    let first_ok = bytes
        .first()
        .map(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        .unwrap_or(false);
    let last_ok = bytes
        .last()
        .map(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        .unwrap_or(false);
    first_ok
        && last_ok
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_regional_endpoints() {
        let resolver = EndpointResolver::new();
        let ec2 = resolver.resolve("ec2", "us-west-2").unwrap();
        assert_eq!(ec2.host, "ec2.us-west-2.amazonaws.com");
        assert_eq!(ec2.signing_region, "us-west-2");
        assert_eq!(ec2.signing_service, "ec2");
        assert_eq!(ec2.partition, Partition::Aws);
        assert!(!ec2.is_global);
        assert_eq!(ec2.url(), "https://ec2.us-west-2.amazonaws.com");
    }

    #[test]
    fn resolves_global_services_in_aws_partition() {
        let resolver = EndpointResolver::new();

        for (service, expected_host) in [
            ("iam", "iam.amazonaws.com"),
            ("route53", "route53.amazonaws.com"),
            ("cloudfront", "cloudfront.amazonaws.com"),
            ("waf", "waf.amazonaws.com"),
            ("sts", "sts.amazonaws.com"),
            ("organizations", "organizations.us-east-1.amazonaws.com"),
        ] {
            assert!(EndpointResolver::is_global_service(service));
            let ep = resolver.resolve(service, "eu-central-1").unwrap();
            assert_eq!(ep.host, expected_host, "service={service}");
            assert_eq!(ep.signing_region, "us-east-1", "service={service}");
            assert!(ep.is_global, "service={service}");
        }
    }

    #[test]
    fn resolves_regional_sts_when_enabled() {
        let resolver = EndpointResolver::new().with_sts_regional_endpoints(true);
        let ep = resolver.resolve("sts", "ap-southeast-1").unwrap();
        assert_eq!(ep.host, "sts.ap-southeast-1.amazonaws.com");
        assert_eq!(ep.signing_region, "ap-southeast-1");
        assert!(!ep.is_global);

        let global_sts = resolver.resolve("sts", GLOBAL_REGION).unwrap();
        assert_eq!(global_sts.host, "sts.amazonaws.com");
        assert_eq!(global_sts.signing_region, "us-east-1");
        assert!(global_sts.is_global);
    }

    #[test]
    fn resolves_govcloud_and_china_partitions() {
        let resolver = EndpointResolver::new();

        let gov_ec2 = resolver.resolve("ec2", "us-gov-west-1").unwrap();
        assert_eq!(gov_ec2.partition, Partition::AwsUsGov);
        assert_eq!(gov_ec2.host, "ec2.us-gov-west-1.amazonaws.com");
        assert_eq!(gov_ec2.signing_region, "us-gov-west-1");

        let gov_iam = resolver.resolve("iam", "us-gov-east-1").unwrap();
        assert_eq!(gov_iam.partition, Partition::AwsUsGov);
        assert_eq!(gov_iam.host, "iam.us-gov.amazonaws.com");
        assert_eq!(gov_iam.signing_region, "us-gov-west-1");
        assert!(gov_iam.is_global);

        let cn_ec2 = resolver.resolve("ec2", "cn-north-1").unwrap();
        assert_eq!(cn_ec2.partition, Partition::AwsCn);
        assert_eq!(cn_ec2.host, "ec2.cn-north-1.amazonaws.com.cn");
        assert_eq!(cn_ec2.signing_region, "cn-north-1");

        let cn_iam = resolver.resolve("iam", "cn-northwest-1").unwrap();
        assert_eq!(cn_iam.partition, Partition::AwsCn);
        assert_eq!(cn_iam.host, "iam.cn-north-1.amazonaws.com.cn");
        assert_eq!(cn_iam.signing_region, "cn-north-1");
        assert!(cn_iam.is_global);
    }

    #[test]
    fn resolves_s3_virtual_hosted_and_path_style() {
        let resolver = EndpointResolver::new();

        let vh = resolver
            .resolve_s3("us-east-1", Some("my-inventory-bucket"), None)
            .unwrap();
        assert_eq!(vh.host, "my-inventory-bucket.s3.us-east-1.amazonaws.com");
        assert_eq!(vh.path_prefix, "");

        let dotted = resolver
            .resolve_s3("us-east-1", Some("my.dotted.bucket"), None)
            .unwrap();
        assert_eq!(dotted.host, "s3.us-east-1.amazonaws.com");
        assert_eq!(dotted.path_prefix, "/my.dotted.bucket");

        let forced_path = resolver
            .resolve_s3(
                "cn-northwest-1",
                Some("my-bucket"),
                Some(S3AddressingStyle::Path),
            )
            .unwrap();
        assert_eq!(forced_path.host, "s3.cn-northwest-1.amazonaws.com.cn");
        assert_eq!(forced_path.path_prefix, "/my-bucket");
        assert_eq!(forced_path.partition, Partition::AwsCn);
    }

    #[test]
    fn applies_custom_endpoint_override() {
        let resolver = EndpointResolver::new()
            .with_endpoint_override("http://127.0.0.1:4566")
            .unwrap();

        let ec2 = resolver.resolve("ec2", "us-east-1").unwrap();
        assert_eq!(ec2.scheme, "http");
        assert_eq!(ec2.host, "127.0.0.1");
        assert_eq!(ec2.port, 4566);
        assert_eq!(ec2.signing_region, "us-east-1");
        assert_eq!(ec2.signing_service, "ec2");
        assert_eq!(ec2.url(), "http://127.0.0.1:4566");

        let s3 = resolver
            .resolve_s3("us-east-1", Some("test-bucket"), None)
            .unwrap();
        assert_eq!(s3.url(), "http://127.0.0.1:4566/test-bucket");
    }

    #[test]
    fn endpoint_cache_hits_return_ptr_eq_and_precomputed_fields() {
        let resolver = EndpointResolver::new();
        let expected = resolver.resolve("ec2", "us-west-2").unwrap();
        let mut cache = EndpointCache::new(resolver);

        let first = cache.resolve_cached("ec2", "us-west-2").unwrap();
        let second = cache.resolve_cached("ec2", "us-west-2").unwrap();

        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(first.endpoint, expected);
        assert_eq!(first.host_header(), "ec2.us-west-2.amazonaws.com");
        assert_eq!(first.authority(), "ec2.us-west-2.amazonaws.com:443");
        assert_eq!(cache.len(), 1);

        assert!(cache.resolve_cached("bad|svc", "us-west-2").is_err());
        assert!(cache.resolve_cached("ec2", "invalid_region").is_err());
        assert_eq!(cache.len(), 1);

        let override_resolver = EndpointResolver::new()
            .with_endpoint_override("http://127.0.0.1:4566")
            .unwrap();
        let mut override_cache = EndpointCache::new(override_resolver);
        let ov_first = override_cache.resolve_cached("ec2", "us-east-1").unwrap();
        let ov_second = override_cache.resolve_cached("ec2", "us-east-1").unwrap();
        assert!(Arc::ptr_eq(&ov_first, &ov_second));
        assert_eq!(ov_first.host_header(), "127.0.0.1:4566");
        assert_eq!(ov_first.authority(), "127.0.0.1:4566");
    }

    #[test]
    fn endpoint_cache_respects_max_cached_endpoints() {
        let mut cache = EndpointCache::new(EndpointResolver::new());
        assert_eq!(cache.max_entries(), MAX_CACHED_ENDPOINTS);

        let oldest = cache.resolve_cached("svc-0", "us-east-1").unwrap();
        let mut retained = Arc::clone(&oldest);

        for i in 1..MAX_CACHED_ENDPOINTS {
            let service = format!("svc-{i}");
            let entry = cache.resolve_cached(&service, "us-east-1").unwrap();
            if i == MAX_CACHED_ENDPOINTS - 1 {
                retained = entry;
            }
        }
        assert_eq!(cache.len(), MAX_CACHED_ENDPOINTS);

        for i in MAX_CACHED_ENDPOINTS..(MAX_CACHED_ENDPOINTS + 64) {
            let service = format!("svc-{i}");
            let _ = cache.resolve_cached(&service, "us-east-1").unwrap();
            assert!(cache.len() <= MAX_CACHED_ENDPOINTS);
        }
        assert_eq!(cache.len(), MAX_CACHED_ENDPOINTS);

        let retained_again = cache
            .resolve_cached(&format!("svc-{}", MAX_CACHED_ENDPOINTS - 1), "us-east-1")
            .unwrap();
        assert!(Arc::ptr_eq(&retained, &retained_again));

        let oldest_again = cache.resolve_cached("svc-0", "us-east-1").unwrap();
        assert!(!Arc::ptr_eq(&oldest, &oldest_again));
        assert_eq!(cache.len(), MAX_CACHED_ENDPOINTS);

        let clamped = EndpointCache::with_max_entries(
            EndpointResolver::new(),
            MAX_CACHED_ENDPOINTS.saturating_add(100),
        );
        assert_eq!(clamped.max_entries(), MAX_CACHED_ENDPOINTS);

        let mut zero_cap = EndpointCache::with_max_entries(EndpointResolver::new(), 0);
        let a = zero_cap.resolve_cached("ec2", "us-east-1").unwrap();
        let b = zero_cap.resolve_cached("ec2", "us-east-1").unwrap();
        assert!(!Arc::ptr_eq(&a, &b));
        assert!(zero_cap.is_empty());
    }

    #[test]
    fn shared_endpoint_cache_hits_return_ptr_eq_across_clones() {
        let cache = SharedEndpointCache::new(EndpointResolver::new());
        let cloned = cache.clone();

        let first = cache.resolve_cached("s3", "eu-west-1").unwrap();
        let second = cloned.resolve_cached("s3", "eu-west-1").unwrap();

        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(first.host_header(), "s3.eu-west-1.amazonaws.com");
        assert_eq!(first.authority(), "s3.eu-west-1.amazonaws.com:443");
        assert_eq!(cache.len(), 1);
    }
}
