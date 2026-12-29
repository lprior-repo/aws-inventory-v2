use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use aws_wire::creds::CredentialProvider;
use aws_wire::endpoints::EndpointResolver;
use aws_wire::pool::OriginPool;
use aws_wire::sigv4::SigV4Signer;
use uring_net::dns::DnsResolver;
use uring_net::pacer::DialGate;
use uring_net::reactor::ReactorConfig;
use uring_net::tls::TlsConfig;

use crate::SdkServiceError;

fn add_saturating(counter: &AtomicU64, amount: u64) {
    let mut value = counter.load(Ordering::Relaxed);
    while let Err(current) = counter.compare_exchange_weak(
        value,
        value.saturating_add(amount),
        Ordering::Relaxed,
        Ordering::Relaxed,
    ) {
        value = current;
    }
}

pub const DEFAULT_MAX_BODY_BYTES: usize = 16_777_216;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

pub const DEFAULT_SHARD_COUNT: usize = 4;

pub const MAX_SHARD_COUNT: usize = 256;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[must_use]
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

#[must_use]
pub fn shard_index_for_host(host: &str, num_shards: usize) -> usize {
    if num_shards <= 1 {
        return 0;
    }
    let count = u64::try_from(num_shards).unwrap_or(1);
    let rem = fnv1a_64(host.as_bytes()).checked_rem(count).unwrap_or(0);
    usize::try_from(rem).unwrap_or(0)
}

#[repr(align(64))]
pub struct CoreShard {
    origin_pool: Mutex<OriginPool>,
    signer: Mutex<SigV4Signer>,
    decode_buf: Mutex<Vec<u8>>,
}

impl CoreShard {
    fn new(dial_gate: Arc<DialGate>, tls_config: Arc<TlsConfig>) -> Self {
        Self {
            origin_pool: Mutex::new(OriginPool::new(dial_gate, tls_config)),
            signer: Mutex::new(SigV4Signer::new()),
            decode_buf: Mutex::new(Vec::new()),
        }
    }

    pub fn origin_pool(&self) -> &Mutex<OriginPool> {
        &self.origin_pool
    }

    pub fn signer(&self) -> &Mutex<SigV4Signer> {
        &self.signer
    }

    pub fn decode_buf(&self) -> &Mutex<Vec<u8>> {
        &self.decode_buf
    }

    pub fn lock_origin_pool(&self) -> Result<MutexGuard<'_, OriginPool>, SdkServiceError> {
        self.origin_pool
            .lock()
            .map_err(|_| SdkServiceError::internal("fast-path origin pool unavailable"))
    }

    pub fn lock_signer(&self) -> Result<MutexGuard<'_, SigV4Signer>, SdkServiceError> {
        self.signer
            .lock()
            .map_err(|_| SdkServiceError::internal("fast-path signer unavailable"))
    }

    pub fn lock_decode_buf(&self) -> Result<MutexGuard<'_, Vec<u8>>, SdkServiceError> {
        self.decode_buf
            .lock()
            .map_err(|_| SdkServiceError::internal("fast-path decode buffer unavailable"))
    }
}

pub struct FastContextOptions {
    pub region: String,
    pub endpoint_url: Option<String>,
    pub timeout: Duration,
    pub max_body_bytes: usize,
    pub reactor_config: ReactorConfig,
    pub dial_gate: Arc<DialGate>,
    pub dns_resolver: Arc<DnsResolver>,
    pub tls_config: Arc<TlsConfig>,
    pub origin_pool: Arc<Mutex<OriginPool>>,
    pub signer: Arc<Mutex<SigV4Signer>>,
    pub endpoint_resolver: Arc<EndpointResolver>,
    pub credential_provider: Arc<CredentialProvider>,
}

struct FastContextShared {
    reactor_config: ReactorConfig,
    dial_gate: Arc<DialGate>,
    dns_resolver: Arc<DnsResolver>,
    tls_config: Arc<TlsConfig>,
    origin_pool: Arc<Mutex<OriginPool>>,
    signer: Arc<Mutex<SigV4Signer>>,
    shards: Box<[CoreShard]>,
    endpoint_resolver: Arc<EndpointResolver>,
    credential_provider: Arc<CredentialProvider>,
    timeout: Duration,
    cancelled: AtomicBool,
    successful_calls: AtomicU64,
    total_successful_latency_ns: AtomicU64,
}

#[derive(Clone)]
pub struct FastContext {
    shared: Arc<FastContextShared>,
    region: Arc<str>,
    base_endpoint_url: Option<Arc<str>>,
    scoped_endpoint_url: Option<Arc<str>>,
    max_body_bytes: usize,
    excluded_members: Arc<[String]>,
}

impl FastContext {
    pub fn new(options: FastContextOptions) -> Result<Self, SdkServiceError> {
        Self::new_with_shards(options, DEFAULT_SHARD_COUNT)
    }

    pub fn new_with_shards(
        options: FastContextOptions,
        num_shards: usize,
    ) -> Result<Self, SdkServiceError> {
        validate_options(&options, num_shards)?;
        let shards = build_shards(num_shards, &options.dial_gate, &options.tls_config)?;
        let shared = Arc::new(FastContextShared {
            reactor_config: options.reactor_config,
            dial_gate: options.dial_gate,
            dns_resolver: options.dns_resolver,
            tls_config: options.tls_config,
            origin_pool: options.origin_pool,
            signer: options.signer,
            shards,
            endpoint_resolver: options.endpoint_resolver,
            credential_provider: options.credential_provider,
            timeout: options.timeout,
            cancelled: AtomicBool::new(false),
            successful_calls: AtomicU64::new(0),
            total_successful_latency_ns: AtomicU64::new(0),
        });
        Ok(Self {
            shared,
            region: Arc::from(options.region),
            base_endpoint_url: options
                .endpoint_url
                .filter(|url| !url.trim().is_empty())
                .map(Arc::from),
            scoped_endpoint_url: None,
            max_body_bytes: options.max_body_bytes,
            excluded_members: Arc::from(Vec::new()),
        })
    }

    pub fn region(&self) -> &str {
        &self.region
    }

    pub fn endpoint_url(&self) -> Option<&str> {
        self.scoped_endpoint_url
            .as_deref()
            .or(self.base_endpoint_url.as_deref())
    }

    pub fn timeout(&self) -> Duration {
        self.shared.timeout
    }

    pub fn max_body_bytes(&self) -> usize {
        self.max_body_bytes
    }

    pub fn excluded_members(&self) -> &[String] {
        &self.excluded_members
    }

    pub fn cancel(&self) {
        self.shared.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.shared.cancelled.load(Ordering::Acquire)
    }

    pub fn reactor_config(&self) -> &ReactorConfig {
        &self.shared.reactor_config
    }

    pub fn dial_gate(&self) -> &Arc<DialGate> {
        &self.shared.dial_gate
    }

    pub fn dns_resolver(&self) -> &Arc<DnsResolver> {
        &self.shared.dns_resolver
    }

    pub fn tls_config(&self) -> &Arc<TlsConfig> {
        &self.shared.tls_config
    }

    pub fn origin_pool(&self) -> &Arc<Mutex<OriginPool>> {
        &self.shared.origin_pool
    }

    pub fn signer(&self) -> &Arc<Mutex<SigV4Signer>> {
        &self.shared.signer
    }

    pub fn shard_count(&self) -> usize {
        self.shared.shards.len()
    }

    pub fn shard_for_host(&self, host: &str) -> &CoreShard {
        let idx = shard_index_for_host(host, self.shared.shards.len());
        match self.shared.shards.get(idx) {
            Some(shard) => shard,
            None =>
            {
                #[allow(clippy::indexing_slicing)]
                &self.shared.shards[0]
            }
        }
    }

    pub fn endpoint_resolver(&self) -> &Arc<EndpointResolver> {
        &self.shared.endpoint_resolver
    }

    pub fn credential_provider(&self) -> &Arc<CredentialProvider> {
        &self.shared.credential_provider
    }

    pub fn with_scope(
        &self,
        region: impl Into<String>,
        endpoint_url: Option<String>,
    ) -> Result<Self, SdkServiceError> {
        let region = region.into();
        if region.trim().is_empty() {
            return Err(SdkServiceError::invalid_config(
                "AWS region must be non-empty",
            ));
        }
        Ok(Self {
            shared: Arc::clone(&self.shared),
            region: Arc::from(region),
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: endpoint_url
                .filter(|url| !url.trim().is_empty())
                .map(Arc::from),
            max_body_bytes: self.max_body_bytes,
            excluded_members: Arc::clone(&self.excluded_members),
        })
    }

    pub fn with_call_scope(
        &self,
        region: impl AsRef<str>,
        endpoint_url: &str,
        excluded_members: Vec<String>,
        max_body_bytes: usize,
    ) -> Result<Self, SdkServiceError> {
        if max_body_bytes == 0 {
            return Err(SdkServiceError::invalid_config(
                "maximum response body must be non-zero",
            ));
        }
        let region_str = region.as_ref();
        if region_str.trim().is_empty() {
            return Err(SdkServiceError::invalid_config(
                "AWS region must be non-empty",
            ));
        }
        Ok(Self {
            shared: Arc::clone(&self.shared),
            region: Arc::from(region_str),
            base_endpoint_url: self.base_endpoint_url.clone(),
            scoped_endpoint_url: (!endpoint_url.trim().is_empty()).then(|| Arc::from(endpoint_url)),
            max_body_bytes,
            excluded_members: Arc::from(excluded_members),
        })
    }

    pub fn with_max_body_bytes(&self, max_body_bytes: usize) -> Result<Self, SdkServiceError> {
        if max_body_bytes == 0 {
            return Err(SdkServiceError::invalid_config(
                "maximum response body must be non-zero",
            ));
        }
        Ok(Self {
            max_body_bytes,
            ..self.clone()
        })
    }

    pub fn record_successful_api_latency(&self, elapsed: Duration) {
        let elapsed_ns = u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX);
        add_saturating(&self.shared.successful_calls, 1);
        add_saturating(&self.shared.total_successful_latency_ns, elapsed_ns);
    }

    pub fn total_successful_latency_ns(&self) -> u64 {
        self.shared
            .total_successful_latency_ns
            .load(Ordering::Relaxed)
    }
}

fn validate_options(
    options: &FastContextOptions,
    num_shards: usize,
) -> Result<(), SdkServiceError> {
    if options.region.trim().is_empty() {
        return Err(SdkServiceError::invalid_config(
            "AWS region must be non-empty",
        ));
    }
    if options.max_body_bytes == 0 {
        return Err(SdkServiceError::invalid_config(
            "maximum response body must be non-zero",
        ));
    }
    if options.timeout.is_zero() {
        return Err(SdkServiceError::invalid_config(
            "operation timeout must be non-zero",
        ));
    }
    if num_shards == 0 || num_shards > MAX_SHARD_COUNT {
        return Err(SdkServiceError::invalid_config(
            "shard count must be between 1 and 256",
        ));
    }
    Ok(())
}

fn build_shards(
    num_shards: usize,
    dial_gate: &Arc<DialGate>,
    tls_config: &Arc<TlsConfig>,
) -> Result<Box<[CoreShard]>, SdkServiceError> {
    let bounded = num_shards.min(MAX_SHARD_COUNT);
    let mut shards = Vec::new();
    shards
        .try_reserve_exact(bounded)
        .map_err(|_| SdkServiceError::internal("failed to allocate core shards"))?;
    for _ in 0..bounded {
        shards.push(CoreShard::new(
            Arc::clone(dial_gate),
            Arc::clone(tls_config),
        ));
    }
    Ok(shards.into_boxed_slice())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use aws_wire::creds::Credentials;

    use super::*;

    fn test_options() -> FastContextOptions {
        let dial_gate = Arc::new(DialGate::new());
        let tls_config = Arc::new(TlsConfig::default_from_env().expect("tls config"));
        let origin_pool = Arc::new(Mutex::new(OriginPool::new(
            Arc::clone(&dial_gate),
            Arc::clone(&tls_config),
        )));
        FastContextOptions {
            region: "us-east-1".to_owned(),
            endpoint_url: None,
            timeout: DEFAULT_TIMEOUT,
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
            reactor_config: ReactorConfig::default(),
            dial_gate,
            dns_resolver: Arc::new(DnsResolver::from_system()),
            tls_config,
            origin_pool,
            signer: Arc::new(Mutex::new(SigV4Signer::new())),
            endpoint_resolver: Arc::new(EndpointResolver::new()),
            credential_provider: Arc::new(CredentialProvider::from_static(Credentials::new(
                "AKIAIOSFODNN7EXAMPLE",
                "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
                None,
            ))),
        }
    }

    #[test]
    fn scoped_options_preserve_base_endpoint_and_reject_blank_region() -> Result<(), SdkServiceError>
    {
        let mut options = test_options();
        options.endpoint_url = Some("http://127.0.0.1:9000".to_owned());
        let context = FastContext::new(options)?;
        assert!(context.with_scope(" ", None).is_err());
        assert_eq!(
            context
                .with_scope("us-east-2", Some(" ".to_owned()))?
                .endpoint_url(),
            context.endpoint_url()
        );
        assert_eq!(
            context
                .with_call_scope("us-east-2", " ", Vec::new(), 1)?
                .endpoint_url(),
            context.endpoint_url()
        );
        Ok(())
    }

    #[test]
    fn shard_for_host_is_deterministic_and_distributes_across_shards() {
        let ctx = FastContext::new(test_options()).expect("default FastContext");
        assert_eq!(ctx.shard_count(), DEFAULT_SHARD_COUNT);

        let host = "ec2.us-east-1.amazonaws.com";
        let first_ptr = std::ptr::from_ref(ctx.shard_for_host(host));
        let second_ptr = std::ptr::from_ref(ctx.shard_for_host(host));
        assert_eq!(first_ptr, second_ptr);

        let hosts = [
            "ec2.us-east-1.amazonaws.com",
            "iam.amazonaws.com",
            "s3.us-east-1.amazonaws.com",
            "sts.us-east-1.amazonaws.com",
            "api.sagemaker.us-east-1.amazonaws.com",
            "rds.us-west-2.amazonaws.com",
            "lambda.eu-west-1.amazonaws.com",
            "dynamodb.ap-northeast-1.amazonaws.com",
            "kms.us-east-2.amazonaws.com",
            "sqs.us-west-1.amazonaws.com",
        ];
        let distinct_shards: HashSet<usize> = hosts
            .iter()
            .map(|h| std::ptr::from_ref(ctx.shard_for_host(h)) as usize)
            .collect();
        assert!(
            distinct_shards.len() >= 2,
            "expected hosts to hash across multiple shards, got {}",
            distinct_shards.len()
        );
    }

    #[test]
    fn shard_owns_reusable_decode_buffer_and_rejects_invalid_shard_counts()
    -> Result<(), SdkServiceError> {
        assert!(FastContext::new_with_shards(test_options(), 0).is_err());
        assert!(FastContext::new_with_shards(test_options(), MAX_SHARD_COUNT + 1).is_err());

        let ctx = FastContext::new_with_shards(test_options(), 8).expect("8 shards");
        assert_eq!(ctx.shard_count(), 8);

        let shard = ctx.shard_for_host("sts.us-east-1.amazonaws.com");
        {
            let mut buf = shard.lock_decode_buf()?;
            buf.extend_from_slice(b"{\"ok\":true}");
        }
        {
            let buf = shard.lock_decode_buf()?;
            assert_eq!(buf.as_slice(), b"{\"ok\":true}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod audit_fixes {
    use super::*;

    #[test]
    fn successful_latency_never_wraps() {
        let counter = AtomicU64::new(u64::MAX.saturating_sub(1));
        add_saturating(&counter, 2);
        add_saturating(&counter, 1);
        assert_eq!(counter.load(Ordering::Relaxed), u64::MAX);
    }
}
