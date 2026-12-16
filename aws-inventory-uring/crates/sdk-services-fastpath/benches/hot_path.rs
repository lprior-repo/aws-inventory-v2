#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;

use aws_wire::cbor::CborDecoder;
use aws_wire::creds::{CredentialProvider, Credentials};
use aws_wire::endpoints::{EndpointCache, EndpointResolver, SharedEndpointCache};
use aws_wire::http2::{DEFAULT_HEADER_TABLE_SIZE, HpackEncoder};
use aws_wire::json::{JsonCursor, scan_presence as json_scan_presence, simd_supported};
use aws_wire::sigv4::{EMPTY_PAYLOAD_SHA256, SigV4Scratch, SigV4Signer, SignableRequest};
use aws_wire::xml::{XmlCursor, scan_presence as xml_scan_presence};
use sdk_services_fastpath::generated_dispatch::{
    GENERATED_OP_COUNT, PACKED_OPS, PackedOp, lookup, lookup_packed, str_table_bytes,
};

const SESSION_TOKEN_LEN: usize = 1_140;

#[derive(Clone, Copy, Debug)]
struct Stats {
    samples: usize,
    ops_per_sample: usize,
    min_ns: f64,
    p50_ns: f64,
    p95_ns: f64,
    p99_ns: f64,
    max_ns: f64,
    mean_ns: f64,
}

impl Stats {
    fn from_sample_nanos(mut sample_ns: Vec<f64>, ops_per_sample: usize) -> Result<Self, String> {
        if sample_ns.is_empty() || ops_per_sample == 0 {
            return Err("empty benchmark samples".to_owned());
        }
        sample_ns.sort_by(|a, b| a.total_cmp(b));
        let n = sample_ns.len();
        let sum: f64 = sample_ns.iter().copied().sum();
        let min_ns = *sample_ns.first().ok_or_else(|| "missing min".to_owned())?;
        let max_ns = *sample_ns.last().ok_or_else(|| "missing max".to_owned())?;
        Ok(Self {
            samples: n,
            ops_per_sample,
            min_ns,
            p50_ns: percentile(&sample_ns, 0.50)?,
            p95_ns: percentile(&sample_ns, 0.95)?,
            p99_ns: percentile(&sample_ns, 0.99)?,
            max_ns,
            mean_ns: sum / (n as f64),
        })
    }

    fn ops_per_sec(&self) -> f64 {
        if self.p50_ns <= 0.0 {
            0.0
        } else {
            1_000_000_000.0 / self.p50_ns
        }
    }

    fn mb_per_sec(&self, payload_bytes: usize) -> f64 {
        if self.p50_ns <= 0.0 {
            0.0
        } else {
            ((payload_bytes as f64) * 1_000.0) / self.p50_ns
        }
    }
}

fn percentile(sorted: &[f64], p: f64) -> Result<f64, String> {
    if sorted.is_empty() {
        return Err("empty slice for percentile".to_owned());
    }
    let last = sorted.len().saturating_sub(1);
    let idx = ((last as f64) * p).round() as usize;
    let clamped = idx.min(last);
    sorted
        .get(clamped)
        .copied()
        .ok_or_else(|| "percentile index out of range".to_owned())
}

fn measure_batched<F>(
    warmup_samples: usize,
    samples: usize,
    ops_per_sample: usize,
    mut f: F,
) -> Result<Stats, String>
where
    F: FnMut() -> Result<(), String>,
{
    for _ in 0..warmup_samples {
        for _ in 0..ops_per_sample {
            f()?;
        }
    }
    let mut ns_per_op = Vec::with_capacity(samples);
    let denom = ops_per_sample as f64;
    for _ in 0..samples {
        let start = Instant::now();
        for _ in 0..ops_per_sample {
            f()?;
        }
        let elapsed_ns = start.elapsed().as_nanos() as f64;
        ns_per_op.push(elapsed_ns / denom);
    }
    Stats::from_sample_nanos(ns_per_op, ops_per_sample)
}

fn print_latency(name: &str, s: Stats) {
    println!(
        "{name:<50} | p50: {:>9.1} ns | p95: {:>9.1} ns | p99: {:>9.1} ns | mean: {:>9.1} ns | {:>10.0} ops/s (n={}x{})",
        s.p50_ns,
        s.p95_ns,
        s.p99_ns,
        s.mean_ns,
        s.ops_per_sec(),
        s.samples,
        s.ops_per_sample
    );
}

fn print_delta(label: &str, baseline: Stats, optimized: Stats) {
    let pct = ((optimized.p50_ns - baseline.p50_ns) / baseline.p50_ns) * 100.0;
    let speedup = baseline.p50_ns / optimized.p50_ns;
    println!(
        "  => {label}: p50 {:+.1}% ({:.2}x speedup, {:.1} ns -> {:.1} ns; p99 {:.1} ns -> {:.1} ns)",
        pct, speedup, baseline.p50_ns, optimized.p50_ns, baseline.p99_ns, optimized.p99_ns
    );
}

fn print_throughput(name: &str, payload_bytes: usize, s: Stats) {
    let mb_s = s.mb_per_sec(payload_bytes);
    let mib_s = mb_s * (1_000_000.0 / 1_048_576.0);
    println!(
        "{name:<50} | {:>6} B | p50: {:>8.2} us | p95: {:>8.2} us | p99: {:>8.2} us | {:>8.1} MB/s ({:>7.1} MiB/s)",
        payload_bytes,
        s.p50_ns / 1_000.0,
        s.p95_ns / 1_000.0,
        s.p99_ns / 1_000.0,
        mb_s,
        mib_s
    );
}

fn make_session_token(len: usize) -> String {
    let prefix = "IQoJb3JpZ2luX2VjEJ//////////wEaCXVzLWVhc3QtMSJHMEUCIQ";
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=";
    let mut token = String::with_capacity(len);
    token.push_str(prefix);
    let mut idx = 0usize;
    while token.len() < len {
        let b = alphabet.get(idx % alphabet.len()).copied().unwrap_or(b'A');
        token.push(char::from(b));
        idx = idx.wrapping_add(7);
    }
    token.truncate(len);
    token
}

fn make_sts_credentials() -> Credentials {
    Credentials::new(
        "ASIAIOSFODNN7EXAMPLE",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        Some(make_session_token(SESSION_TOKEN_LEN)),
    )
}

fn bench_sigv4() -> Result<(), String> {
    println!(
        "\n=== 1. SigV4 Signing: sign_request (alloc) vs sign_request_into (SigV4Scratch) ==="
    );
    let creds = make_sts_credentials();
    let headers = [("accept", "application/xml")];
    let req_empty = SignableRequest {
        method: "GET",
        host: "ec2.us-east-1.amazonaws.com",
        path: "/",
        query: "Action=DescribeInstances&MaxResults=100&Version=2016-11-15",
        headers: &headers,
        payload: b"",
        region: "us-east-1",
        service: "ec2",
        amz_date: "20261215T060000Z",
        sign_payload_hash_header: false,
    };

    let mut signer = SigV4Signer::new();
    let _ = signer
        .sign_request(&creds, &req_empty)
        .map_err(|e| format!("sigv4 warmup failed: {e}"))?;

    let alloc_empty = measure_batched(50, 1_000, 16, || {
        let signed = signer
            .sign_request(black_box(&creds), black_box(&req_empty))
            .map_err(|e| format!("sigv4 alloc empty failed: {e}"))?;
        black_box(signed);
        Ok(())
    })?;
    print_latency("SigV4Signer::sign_request (warm key, empty)", alloc_empty);

    let mut scratch = SigV4Scratch::new();
    signer
        .sign_request_into(&creds, &req_empty, &mut scratch)
        .map_err(|e| format!("sigv4 scratch warmup failed: {e}"))?;

    let scratch_empty = measure_batched(50, 1_000, 16, || {
        signer
            .sign_request_into(black_box(&creds), black_box(&req_empty), &mut scratch)
            .map_err(|e| format!("sigv4 scratch empty failed: {e}"))?;
        black_box(scratch.authorization());
        Ok(())
    })?;
    print_latency(
        "SigV4Signer::sign_request_into (warm, empty)",
        scratch_empty,
    );
    print_delta(
        "SigV4 empty payload (alloc -> scratch)",
        alloc_empty,
        scratch_empty,
    );

    let post_payload = vec![b'a'; 4_096];
    let post_headers = [
        ("content-type", "application/x-amz-json-1.0"),
        ("x-amz-target", "DynamoDB_20120810.ListTables"),
    ];
    let req_4k = SignableRequest {
        method: "POST",
        host: "dynamodb.us-east-1.amazonaws.com",
        path: "/",
        query: "",
        headers: &post_headers,
        payload: &post_payload,
        region: "us-east-1",
        service: "dynamodb",
        amz_date: "20261215T060000Z",
        sign_payload_hash_header: false,
    };
    let _ = signer
        .sign_request(&creds, &req_4k)
        .map_err(|e| format!("sigv4 4k warmup failed: {e}"))?;
    let alloc_4k = measure_batched(50, 1_000, 8, || {
        let signed = signer
            .sign_request(black_box(&creds), black_box(&req_4k))
            .map_err(|e| format!("sigv4 4k alloc failed: {e}"))?;
        black_box(signed);
        Ok(())
    })?;
    print_latency("SigV4Signer::sign_request (warm key, 4KiB)", alloc_4k);

    let scratch_4k = measure_batched(50, 1_000, 8, || {
        signer
            .sign_request_into(black_box(&creds), black_box(&req_4k), &mut scratch)
            .map_err(|e| format!("sigv4 4k scratch failed: {e}"))?;
        black_box(scratch.authorization());
        Ok(())
    })?;
    print_latency("SigV4Signer::sign_request_into (warm, 4KiB)", scratch_4k);
    print_delta(
        "SigV4 4KiB payload (alloc -> scratch)",
        alloc_4k,
        scratch_4k,
    );

    let mut cold_signer = SigV4Signer::new();
    let cold_empty = measure_batched(20, 400, 4, || {
        cold_signer.key_cache_mut().clear();
        let signed = cold_signer
            .sign_request(black_box(&creds), black_box(&req_empty))
            .map_err(|e| format!("sigv4 cold failed: {e}"))?;
        black_box(signed);
        Ok(())
    })?;
    print_latency("SigV4Signer::sign_request (cold key, empty)", cold_empty);
    print_delta("SigV4 cold key -> warm scratch", cold_empty, scratch_empty);
    Ok(())
}

fn bench_endpoints() -> Result<(), String> {
    println!(
        "\n=== 2. Endpoint Resolution: EndpointResolver::resolve vs EndpointCache::resolve_cached ==="
    );
    let resolver = EndpointResolver::new();
    let pairs: [(&str, &str); 12] = [
        ("ec2", "us-east-1"),
        ("s3", "us-west-2"),
        ("iam", "us-east-1"),
        ("sts", "eu-west-1"),
        ("dynamodb", "ap-northeast-1"),
        ("lambda", "us-east-2"),
        ("rds", "eu-central-1"),
        ("eks", "us-west-1"),
        ("kms", "ap-southeast-1"),
        ("sqs", "ca-central-1"),
        ("cloudformation", "us-east-1"),
        ("cloudtrail", "eu-west-2"),
    ];

    let mut idx = 0usize;
    let alloc_stats = measure_batched(100, 2_000, 64, || {
        let &(svc, reg) = pairs
            .get(idx % pairs.len())
            .ok_or_else(|| "endpoint pair index".to_owned())?;
        idx = idx.wrapping_add(1);
        let ep = resolver
            .resolve(black_box(svc), black_box(reg))
            .map_err(|e| format!("resolve failed: {e}"))?;
        black_box(ep);
        Ok(())
    })?;
    print_latency("EndpointResolver::resolve (allocating)", alloc_stats);

    let mut cache = EndpointCache::new(EndpointResolver::new());
    for &(svc, reg) in &pairs {
        let _ = cache
            .resolve_cached(svc, reg)
            .map_err(|e| format!("cache warmup failed: {e}"))?;
    }
    idx = 0;
    let cached_stats = measure_batched(100, 2_000, 64, || {
        let &(svc, reg) = pairs
            .get(idx % pairs.len())
            .ok_or_else(|| "endpoint pair index".to_owned())?;
        idx = idx.wrapping_add(1);
        let ep = cache
            .resolve_cached(black_box(svc), black_box(reg))
            .map_err(|e| format!("resolve_cached failed: {e}"))?;
        black_box(ep);
        Ok(())
    })?;
    print_latency("EndpointCache::resolve_cached (local)", cached_stats);
    print_delta(
        "Endpoint (alloc -> EndpointCache)",
        alloc_stats,
        cached_stats,
    );

    let shared_cache = SharedEndpointCache::new(EndpointResolver::new());
    for &(svc, reg) in &pairs {
        let _ = shared_cache
            .resolve_cached(svc, reg)
            .map_err(|e| format!("shared cache warmup failed: {e}"))?;
    }
    idx = 0;
    let shared_stats = measure_batched(100, 2_000, 64, || {
        let &(svc, reg) = pairs
            .get(idx % pairs.len())
            .ok_or_else(|| "endpoint pair index".to_owned())?;
        idx = idx.wrapping_add(1);
        let ep = shared_cache
            .resolve_cached(black_box(svc), black_box(reg))
            .map_err(|e| format!("shared resolve_cached failed: {e}"))?;
        black_box(ep);
        Ok(())
    })?;
    print_latency("SharedEndpointCache::resolve_cached (RwLock)", shared_stats);
    print_delta(
        "Endpoint (alloc -> SharedEndpointCache)",
        alloc_stats,
        shared_stats,
    );

    let s3_stats = measure_batched(100, 2_000, 64, || {
        let ep = resolver
            .resolve_s3(
                black_box("us-east-1"),
                black_box(Some("prod-inventory-bucket-01")),
                None,
            )
            .map_err(|e| format!("resolve_s3 failed: {e}"))?;
        black_box(ep);
        Ok(())
    })?;
    print_latency("EndpointResolver::resolve_s3 (vhost bucket)", s3_stats);
    Ok(())
}

fn bench_credentials() -> Result<(), String> {
    println!("\n=== 3. Credential Provider: get (clone 1,140-byte token) vs get_arc (Arc) ===");
    let creds = make_sts_credentials();
    let token_bytes = creds.session_token.as_ref().map_or(0, String::len);
    let provider = CredentialProvider::static_creds(creds);

    let clone_stats = measure_batched(100, 2_000, 64, || {
        let c = provider
            .get()
            .map_err(|e| format!("creds get failed: {e}"))?;
        black_box(c);
        Ok(())
    })?;
    print_latency("CredentialProvider::get (clone 1,140B token)", clone_stats);

    let arc_stats = measure_batched(100, 2_000, 64, || {
        let c = provider
            .get_arc()
            .map_err(|e| format!("creds get_arc failed: {e}"))?;
        black_box(c);
        Ok(())
    })?;
    print_latency("CredentialProvider::get_arc (Arc refcount)", arc_stats);
    print_delta("Credentials (get clone -> get_arc)", clone_stats, arc_stats);
    println!("  session_token_len = {} bytes", token_bytes);
    Ok(())
}

fn bench_generated_dispatch() -> Result<(), String> {
    println!(
        "\n=== 4. Generated Dispatch Lookup (all {} operations, PackedOp={}B, STR_TABLE={}B) ===",
        GENERATED_OP_COUNT,
        std::mem::size_of::<PackedOp>(),
        str_table_bytes()
    );
    let mut keys: Vec<(&'static str, &'static str)> = PACKED_OPS
        .iter()
        .map(|op| (op.service(), op.operation()))
        .collect();
    if keys.len() != GENERATED_OP_COUNT {
        return Err(format!(
            "expected {} ops, found {}",
            GENERATED_OP_COUNT,
            keys.len()
        ));
    }

    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut i = keys.len();
    while i > 1 {
        i -= 1;
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let j = ((state >> 33) as usize) % (i + 1);
        keys.swap(i, j);
    }

    for &(svc, op) in &keys {
        if lookup(svc, op).is_none() {
            return Err(format!("missing dispatch entry for {svc}::{op}"));
        }
    }

    let sweep_stats = measure_batched(20, 500, 1, || {
        let mut hits = 0usize;
        for &(svc, op) in &keys {
            if let Some(entry) = lookup(black_box(svc), black_box(op)) {
                hits = hits.wrapping_add(entry.uri.len());
            }
        }
        black_box(hits);
        Ok(())
    })?;
    let per_op_sweep = Stats {
        samples: sweep_stats.samples,
        ops_per_sample: GENERATED_OP_COUNT,
        min_ns: sweep_stats.min_ns / (GENERATED_OP_COUNT as f64),
        p50_ns: sweep_stats.p50_ns / (GENERATED_OP_COUNT as f64),
        p95_ns: sweep_stats.p95_ns / (GENERATED_OP_COUNT as f64),
        p99_ns: sweep_stats.p99_ns / (GENERATED_OP_COUNT as f64),
        max_ns: sweep_stats.max_ns / (GENERATED_OP_COUNT as f64),
        mean_ns: sweep_stats.mean_ns / (GENERATED_OP_COUNT as f64),
    };
    print_latency("generated_dispatch::lookup (2,417-op sweep)", per_op_sweep);

    let mut cursor = 0usize;
    let batch_stats = measure_batched(100, 4_000, 16, || {
        let &(svc, op) = keys
            .get(cursor % keys.len())
            .ok_or_else(|| "dispatch key index".to_owned())?;
        cursor = cursor.wrapping_add(1);
        let entry = lookup(black_box(svc), black_box(op));
        black_box(entry);
        Ok(())
    })?;
    print_latency("generated_dispatch::lookup (16-op batches)", batch_stats);

    cursor = 0;
    let packed_stats = measure_batched(100, 4_000, 16, || {
        let &(svc, op) = keys
            .get(cursor % keys.len())
            .ok_or_else(|| "dispatch key index".to_owned())?;
        cursor = cursor.wrapping_add(1);
        let entry = lookup_packed(black_box(svc), black_box(op));
        black_box(entry);
        Ok(())
    })?;
    print_latency("generated_dispatch::lookup_packed (16-op)", packed_stats);
    Ok(())
}

fn bench_hpack_security_token() -> Result<(), String> {
    println!("\n=== 5. HPACK Dynamic x-amz-security-token Wire Bytes (100 requests) ===");
    let token = make_session_token(SESSION_TOKEN_LEN);
    let auth = "AWS4-HMAC-SHA256 Credential=ASIAIOSFODNN7EXAMPLE/20261215/us-east-1/ec2/aws4_request, SignedHeaders=accept;host;x-amz-date;x-amz-security-token, Signature=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let headers: [(&str, &str); 7] = [
        ("authorization", auth),
        ("x-amz-date", "20261215T060000Z"),
        ("x-amz-security-token", token.as_str()),
        ("x-amz-content-sha256", EMPTY_PAYLOAD_SHA256),
        ("accept", "application/xml"),
        (
            "amz-sdk-invocation-id",
            "550e8400-e29b-41d4-a716-446655440000",
        ),
        ("amz-sdk-request", "attempt=1; max=3"),
    ];

    let mut enc_on = HpackEncoder::with_compress_session_token(DEFAULT_HEADER_TABLE_SIZE, true);
    let mut enc_off = HpackEncoder::with_compress_session_token(DEFAULT_HEADER_TABLE_SIZE, false);
    let mut buf = Vec::with_capacity(2_048);

    let mut req1_on = 0usize;
    let mut req2_to_100_on_total = 0usize;
    let mut req2_on = 0usize;
    let mut total_on = 0usize;

    let mut req1_off = 0usize;
    let mut total_off = 0usize;

    for req_idx in 1usize..=100 {
        buf.clear();
        enc_on
            .encode_request_headers(
                "GET",
                "https",
                "ec2.us-east-1.amazonaws.com",
                "/?Action=DescribeInstances&Version=2016-11-15",
                &headers,
                &mut buf,
            )
            .map_err(|e| format!("hpack on failed: {e}"))?;
        let n_on = buf.len();
        total_on = total_on.saturating_add(n_on);
        if req_idx == 1 {
            req1_on = n_on;
        } else {
            if req_idx == 2 {
                req2_on = n_on;
            }
            req2_to_100_on_total = req2_to_100_on_total.saturating_add(n_on);
        }

        buf.clear();
        enc_off
            .encode_request_headers(
                "GET",
                "https",
                "ec2.us-east-1.amazonaws.com",
                "/?Action=DescribeInstances&Version=2016-11-15",
                &headers,
                &mut buf,
            )
            .map_err(|e| format!("hpack off failed: {e}"))?;
        let n_off = buf.len();
        total_off = total_off.saturating_add(n_off);
        if req_idx == 1 {
            req1_off = n_off;
        }
    }

    let steady_reduction_pct = ((req1_on as f64 - req2_on as f64) / (req1_on as f64)) * 100.0;
    let cumulative_reduction_pct =
        ((total_off as f64 - total_on as f64) / (total_off as f64)) * 100.0;

    println!(
        "  compress=true  | req 1: {:>4} B | req 2..100: {:>4} B/req ({:>6} B for 99 reqs) | 100-req total: {:>6} B",
        req1_on, req2_on, req2_to_100_on_total, total_on
    );
    println!(
        "  compress=false | req 1: {:>4} B | req 2..100: {:>4} B/req | 100-req total: {:>6} B",
        req1_off,
        (total_off.saturating_sub(req1_off)) / 99,
        total_off
    );
    println!(
        "  steady-state per-request wire reduction (req 1 -> req 2..100): {:.2}% ({} B -> {} B, -{} B/req)",
        steady_reduction_pct,
        req1_on,
        req2_on,
        req1_on.saturating_sub(req2_on)
    );
    println!(
        "  100-request cumulative wire reduction (compress=false -> true): {:.2}% ({} B -> {} B, -{} B)",
        cumulative_reduction_pct,
        total_off,
        total_on,
        total_off.saturating_sub(total_on)
    );

    let encode_stats = measure_batched(100, 2_000, 32, || {
        buf.clear();
        enc_on
            .encode_request_headers(
                black_box("GET"),
                black_box("https"),
                black_box("ec2.us-east-1.amazonaws.com"),
                black_box("/?Action=DescribeInstances&Version=2016-11-15"),
                black_box(&headers),
                &mut buf,
            )
            .map_err(|e| format!("hpack encode failed: {e}"))?;
        black_box(buf.len());
        Ok(())
    })?;
    print_latency("HpackEncoder::encode_request_headers (warm)", encode_stats);
    Ok(())
}

fn build_realistic_ec2_xml(instances: usize) -> Result<Vec<u8>, String> {
    let mut xml = String::with_capacity(instances.saturating_mul(1_100));
    xml.push_str(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <DescribeInstancesResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\">\
         <requestId>8f7724cf-496f-496e-8fe3-example00001</requestId>\
         <reservationSet>",
    );
    for i in 0..instances {
        write!(
            xml,
            "<item>\
             <reservationId>r-0a1b2c3d4e5f{:05x}</reservationId>\
             <ownerId>123456789012</ownerId>\
             <instancesSet><item>\
             <instanceId>i-0987654321ab{:05x}</instanceId>\
             <imageId>ami-0c55b159cbfafe1f0</imageId>\
             <instanceState><code>16</code><name>running</name></instanceState>\
             <privateDnsName>ip-10-0-{}-{}.ec2.internal</privateDnsName>\
             <instanceType>c7g.2xlarge</instanceType>\
             <launchTime>2026-12-01T14:22:11.000Z</launchTime>\
             <placement><availabilityZone>us-east-1a</availabilityZone><tenancy>default</tenancy></placement>\
             <subnetId>subnet-0123456789abcdef0</subnetId>\
             <vpcId>vpc-0fedcba9876543210</vpcId>\
             <privateIpAddress>10.0.{}.{}</privateIpAddress>\
             <architecture>arm64</architecture>\
             <ebsOptimized>true</ebsOptimized>\
             <tagSet>\
             <item><key>Name</key><value>prod-worker-{:03} &amp; fleet</value></item>\
             <item><key>Environment</key><value>production</value></item>\
             <item><key>Owner</key><value>platform-infra</value></item>\
             </tagSet>\
             </item></instancesSet>\
             </item>",
            i,
            i,
            (i / 250) % 255,
            (i % 250) + 1,
            (i / 250) % 255,
            (i % 250) + 1,
            i
        )
        .map_err(|e| format!("xml fmt: {e}"))?;
    }
    xml.push_str(
        "</reservationSet><nextToken>eyJNYXJrZXIiOiI0MCJ9</nextToken></DescribeInstancesResponse>",
    );
    Ok(xml.into_bytes())
}

fn parse_ec2_xml<const SIMD: bool>(xml: &[u8], scratch: &mut Vec<u8>) -> Result<usize, String> {
    let mut c: XmlCursor<'_, SIMD> = XmlCursor::new(xml);
    let root = c.root().map_err(|e| format!("xml root: {e}"))?;
    let mut count = 0usize;
    loop {
        let lt = c.lt().map_err(|e| format!("xml lt: {e}"))?;
        if c.is_close(lt) {
            c.close_tag(lt, root)
                .map_err(|e| format!("xml close root: {e}"))?;
            break;
        }
        let child = c.open(lt).map_err(|e| format!("xml open: {e}"))?;
        if c.local_name(child) == b"reservationSet" && !child.empty {
            loop {
                let rlt = c.lt().map_err(|e| format!("xml rlt: {e}"))?;
                if c.is_close(rlt) {
                    c.close_tag(rlt, child)
                        .map_err(|e| format!("xml close res: {e}"))?;
                    break;
                }
                let res_item = c.open(rlt).map_err(|e| format!("xml open item: {e}"))?;
                loop {
                    let ilt = c.lt().map_err(|e| format!("xml ilt: {e}"))?;
                    if c.is_close(ilt) {
                        c.close_tag(ilt, res_item)
                            .map_err(|e| format!("xml close res_item: {e}"))?;
                        break;
                    }
                    let field = c.open(ilt).map_err(|e| format!("xml field: {e}"))?;
                    if c.local_name(field) == b"reservationId" {
                        let span = c.text(field).map_err(|e| format!("xml text: {e}"))?;
                        scratch.clear();
                        c.json_str(scratch, span)
                            .map_err(|e| format!("xml json_str: {e}"))?;
                        count = count.saturating_add(1);
                    } else if !field.empty {
                        c.skip(field).map_err(|e| format!("xml skip: {e}"))?;
                    }
                }
            }
        } else if !child.empty {
            c.skip(child).map_err(|e| format!("xml skip child: {e}"))?;
        }
    }
    Ok(count)
}

fn build_realistic_lambda_json(functions: usize) -> Result<Vec<u8>, String> {
    let mut out = String::with_capacity(functions.saturating_mul(650));
    out.push_str("{\"Functions\":[");
    for i in 0..functions {
        if i > 0 {
            out.push(',');
        }
        write!(
            out,
            "{{\"FunctionName\":\"inv-collector-fn-{i:03}\",\
             \"FunctionArn\":\"arn:aws:lambda:us-east-1:123456789012:function:inv-collector-fn-{i:03}\",\
             \"Runtime\":\"provided.al2023\",\
             \"Role\":\"arn:aws:iam::123456789012:role/lambda-inventory-exec\",\
             \"Handler\":\"bootstrap\",\
             \"CodeSize\":4194304,\
             \"Description\":\"Inventory sweep collector worker #{i} for AWS resources\",\
             \"Timeout\":30,\
             \"MemorySize\":512,\
             \"LastModified\":\"2026-12-10T18:45:12.123+0000\",\
             \"CodeSha256\":\"47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=\",\
             \"Version\":\"$LATEST\",\
             \"Architectures\":[\"arm64\"],\
             \"EphemeralStorage\":{{\"Size\":512}},\
             \"PackageType\":\"Zip\"}}"
        )
        .map_err(|e| format!("json fmt: {e}"))?;
    }
    out.push_str("],\"NextMarker\":\"eyJGdW5jdGlvbk5hbWUiOiJpbnYtY29sbGVjdG9yLWZuLTA4MCJ9\"}");
    Ok(out.into_bytes())
}

fn parse_lambda_json<const SIMD: bool>(body: &[u8]) -> Result<usize, String> {
    let mut c: JsonCursor<'_, SIMD> = JsonCursor::new(body);
    c.expect(b'{').map_err(|e| format!("json open: {e}"))?;
    let mut count = 0usize;
    if !c.try_close(b'}').map_err(|e| format!("json close: {e}"))? {
        loop {
            let key = c.key().map_err(|e| format!("json key: {e}"))?;
            if key == b"Functions" {
                c.expect(b'[').map_err(|e| format!("json arr: {e}"))?;
                if !c
                    .try_close(b']')
                    .map_err(|e| format!("json arr close: {e}"))?
                {
                    loop {
                        let span = c.capture().map_err(|e| format!("json capture: {e}"))?;
                        black_box(span);
                        count = count.saturating_add(1);
                        if !c
                            .comma_or_close(b']')
                            .map_err(|e| format!("json arr next: {e}"))?
                        {
                            break;
                        }
                    }
                }
            } else {
                c.skip().map_err(|e| format!("json skip: {e}"))?;
            }
            if !c
                .comma_or_close(b'}')
                .map_err(|e| format!("json obj next: {e}"))?
            {
                break;
            }
        }
    }
    c.finish().map_err(|e| format!("json finish: {e}"))?;
    Ok(count)
}

fn cbor_push_head(out: &mut Vec<u8>, major: u8, val: u64) {
    let mt = major << 5;
    if val < 24 {
        out.push(mt | (val as u8));
    } else if val <= u8::MAX as u64 {
        out.push(mt | 24);
        out.push(val as u8);
    } else if val <= u16::MAX as u64 {
        out.push(mt | 25);
        out.extend_from_slice(&(val as u16).to_be_bytes());
    } else if val <= u32::MAX as u64 {
        out.push(mt | 26);
        out.extend_from_slice(&(val as u32).to_be_bytes());
    } else {
        out.push(mt | 27);
        out.extend_from_slice(&val.to_be_bytes());
    }
}

fn cbor_push_text(out: &mut Vec<u8>, s: &str) {
    cbor_push_head(out, 3, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
}

fn build_realistic_cloudwatch_cbor(metrics: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(metrics.saturating_mul(200));
    cbor_push_head(&mut out, 5, 2);
    cbor_push_text(&mut out, "Metrics");
    cbor_push_head(&mut out, 4, metrics as u64);
    let mut id_buf = String::with_capacity(32);
    for i in 0..metrics {
        cbor_push_head(&mut out, 5, 4);
        cbor_push_text(&mut out, "Namespace");
        cbor_push_text(&mut out, "AWS/EC2");
        cbor_push_text(&mut out, "MetricName");
        cbor_push_text(&mut out, "CPUUtilization");
        cbor_push_text(&mut out, "Dimensions");
        cbor_push_head(&mut out, 4, 2);
        cbor_push_head(&mut out, 5, 2);
        cbor_push_text(&mut out, "Name");
        cbor_push_text(&mut out, "InstanceId");
        cbor_push_text(&mut out, "Value");
        id_buf.clear();
        write!(id_buf, "i-0987654321ab{:05x}", i).map_err(|e| format!("cbor fmt: {e}"))?;
        cbor_push_text(&mut out, &id_buf);
        cbor_push_head(&mut out, 5, 2);
        cbor_push_text(&mut out, "Name");
        cbor_push_text(&mut out, "AutoScalingGroupName");
        cbor_push_text(&mut out, "Value");
        cbor_push_text(&mut out, "prod-inventory-workers-asg");
        cbor_push_text(&mut out, "SampleCount");
        cbor_push_head(&mut out, 0, (i as u64).saturating_add(100));
    }
    cbor_push_text(&mut out, "NextToken");
    cbor_push_text(&mut out, "eyJNZXRyaWNNYXJrZXIiOiIyNTAifQ==");
    Ok(out)
}

fn bench_parsers() -> Result<(), String> {
    let has_simd = simd_supported();
    println!(
        "\n=== 6. Wire Parsers Throughput (XmlCursor / JsonCursor / CborDecoder, SIMD={}) ===",
        has_simd
    );

    let xml_payload = build_realistic_ec2_xml(50)?;
    let mut scratch = Vec::with_capacity(128);
    let xml_scalar = measure_batched(30, 500, 4, || {
        let n = parse_ec2_xml::<false>(black_box(&xml_payload), &mut scratch)?;
        black_box(n);
        Ok(())
    })?;
    print_throughput(
        "XmlCursor<false> (EC2 DescribeInstances)",
        xml_payload.len(),
        xml_scalar,
    );

    if has_simd {
        let xml_simd = measure_batched(30, 500, 4, || {
            let n = parse_ec2_xml::<true>(black_box(&xml_payload), &mut scratch)?;
            black_box(n);
            Ok(())
        })?;
        print_throughput(
            "XmlCursor<true>  (EC2 DescribeInstances)",
            xml_payload.len(),
            xml_simd,
        );
    }

    let xml_members: [&[u8]; 3] = [b"requestId", b"reservationSet", b"nextToken"];
    let xml_pres = measure_batched(30, 500, 4, || {
        let mask = xml_scan_presence(black_box(&xml_payload), black_box(&xml_members), false)
            .map_err(|e| format!("xml presence: {e}"))?;
        black_box(mask);
        Ok(())
    })?;
    print_throughput(
        "xml::scan_presence (EC2 DescribeInstances)",
        xml_payload.len(),
        xml_pres,
    );

    let json_payload = build_realistic_lambda_json(80)?;
    let json_scalar = measure_batched(30, 500, 4, || {
        let n = parse_lambda_json::<false>(black_box(&json_payload))?;
        black_box(n);
        Ok(())
    })?;
    print_throughput(
        "JsonCursor<false> (Lambda ListFunctions)",
        json_payload.len(),
        json_scalar,
    );

    if has_simd {
        let json_simd = measure_batched(30, 500, 4, || {
            let n = parse_lambda_json::<true>(black_box(&json_payload))?;
            black_box(n);
            Ok(())
        })?;
        print_throughput(
            "JsonCursor<true>  (Lambda ListFunctions)",
            json_payload.len(),
            json_simd,
        );
    }

    let json_members: [&[u8]; 2] = [b"Functions", b"NextMarker"];
    let json_pres = measure_batched(30, 500, 4, || {
        let mask = json_scan_presence(black_box(&json_payload), black_box(&json_members))
            .map_err(|e| format!("json presence: {e}"))?;
        black_box(mask);
        Ok(())
    })?;
    print_throughput(
        "json::scan_presence (Lambda ListFunctions)",
        json_payload.len(),
        json_pres,
    );

    let cbor_payload = build_realistic_cloudwatch_cbor(260)?;
    let cbor_members: [&[u8]; 2] = [b"Metrics", b"NextToken"];
    let mut jsonb_out = Vec::with_capacity(cbor_payload.len().saturating_mul(2));
    let cbor_jsonb = measure_batched(30, 400, 2, || {
        jsonb_out.clear();
        let mut dec = CborDecoder::new(black_box(&cbor_payload));
        let mask = dec
            .root_map_to_jsonb(&mut jsonb_out, black_box(&cbor_members))
            .map_err(|e| format!("cbor jsonb: {e}"))?;
        black_box((mask, jsonb_out.len()));
        Ok(())
    })?;
    print_throughput(
        "CborDecoder::root_map_to_jsonb (CW Metrics)",
        cbor_payload.len(),
        cbor_jsonb,
    );

    let cbor_fields = measure_batched(30, 400, 2, || {
        let mut dec = CborDecoder::new(black_box(&cbor_payload));
        let res = dec
            .decode_root_fields(black_box(&cbor_members))
            .map_err(|e| format!("cbor fields: {e}"))?;
        black_box(res.0.len());
        Ok(())
    })?;
    print_throughput(
        "CborDecoder::decode_root_fields (CW Metrics)",
        cbor_payload.len(),
        cbor_fields,
    );

    Ok(())
}

fn run() -> Result<(), String> {
    println!("aws-inventory-uring hot_path release microbenchmarks");
    println!("====================================================");
    bench_sigv4()?;
    bench_endpoints()?;
    bench_credentials()?;
    bench_generated_dispatch()?;
    bench_hpack_security_token()?;
    bench_parsers()?;
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("benchmark error: {err}");
            ExitCode::FAILURE
        }
    }
}
