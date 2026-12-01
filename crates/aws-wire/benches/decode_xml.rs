//! XML response decode throughput, allocation and peak-memory baseline.
//!
//! Small bodies: the Smithy awsQuery, ec2Query and restXml success fixtures.
//! Large bodies: real-model DescribeInstances (700 and 2,000 instances),
//! ListRoles (1,000 roles) and ListObjectVersions (1,000 interleaved entries).
//! Each large body decodes in its own child process so its peak RSS starts
//! from a clean baseline.

#[path = "decode_xml/large.rs"]
mod large;
#[path = "../tests/response_xml_fixtures/model.rs"]
mod model;
#[path = "../tests/protocol_fixtures/load.rs"]
mod protocol_fixtures;

use aws_wire::{
    request::Protocol,
    response::{DecodeLimits, ResponseContext},
};
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use inventory_core::catalog::{Catalog, Operation, Service};
use serde_json::Value as Json;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, env, error::Error, fs, hint::black_box, process::Command, time::Instant};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const ITERATIONS: usize = 200;
const LARGE_CASE_ENV: &str = "DECODE_XML_LARGE_CASE";
const LARGE_CATALOG_ENV: &str = "DECODE_XML_LARGE_CATALOG";

struct Suite {
    name: &'static str,
    protocol_id: &'static str,
    protocol: Protocol,
    fixture: &'static str,
}

const SUITES: [Suite; 3] = [
    Suite {
        name: "awsQuery",
        protocol_id: "aws.protocols#awsQuery",
        protocol: Protocol::AwsQuery,
        fixture: "awsQuery.json",
    },
    Suite {
        name: "ec2Query",
        protocol_id: "aws.protocols#ec2Query",
        protocol: Protocol::Ec2Query,
        fixture: "ec2Query.json",
    },
    Suite {
        name: "restXml",
        protocol_id: "aws.protocols#restXml",
        protocol: Protocol::RestXml,
        fixture: "restXml.json",
    },
];

#[derive(Default)]
struct Totals {
    decodes: usize,
    nanos: u128,
    allocations: usize,
    bytes: usize,
}

fn main() -> Result<(), Box<dyn Error>> {
    if let (Ok(index), Ok(catalog)) = (env::var(LARGE_CASE_ENV), env::var(LARGE_CATALOG_ENV)) {
        return run_large(index.parse()?, &catalog);
    }
    let mut grand = Totals::default();
    for suite in &SUITES {
        let totals = run_suite(suite)?;
        report(suite.name, &totals);
        grand.decodes = grand.decodes.saturating_add(totals.decodes);
        grand.nanos = grand.nanos.saturating_add(totals.nanos);
        grand.allocations = grand.allocations.saturating_add(totals.allocations);
        grand.bytes = grand.bytes.saturating_add(totals.bytes);
    }
    report("total", &grand);
    for (index, case) in large::cases().into_iter().enumerate() {
        let fixture: Json = serde_json::from_str(&fs::read_to_string(case.model)?)?;
        let catalog = model::compile_service(&fixture, case.service_id)?;
        let path = env::temp_dir().join(format!("decode-xml-large-{index}.catalog"));
        fs::write(&path, &catalog)?;
        let status = Command::new(env::current_exe()?)
            .env(LARGE_CASE_ENV, index.to_string())
            .env(LARGE_CATALOG_ENV, &path)
            .status()?;
        fs::remove_file(&path)?;
        if !status.success() {
            return Err(format!("large case {index} failed: {status}").into());
        }
    }
    Ok(())
}

/// Formats `numerator / denominator` with one decimal place, in integer
/// arithmetic so the bench stays clear of float `as` casts.
fn per_one_decimal(numerator: u128, denominator: u128) -> String {
    let tenths = numerator
        .saturating_mul(10)
        .checked_div(denominator)
        .unwrap_or(0);
    format!("{}.{}", tenths / 10, tenths % 10)
}

fn report(name: &str, totals: &Totals) {
    let decodes = u128::try_from(totals.decodes.max(1)).unwrap_or(u128::MAX);
    let nanos_per = totals.nanos.checked_div(decodes).unwrap_or(0);
    println!(
        "{name:<10} decodes={:<6} ns/decode={nanos_per:<10} allocs/decode={:<8} bytes/decode={}",
        totals.decodes,
        per_one_decimal(
            u128::try_from(totals.allocations).unwrap_or(u128::MAX),
            decodes
        ),
        u128::from(u64::try_from(totals.bytes).unwrap_or(u64::MAX))
            .checked_div(decodes)
            .unwrap_or(0),
    );
}

fn run_suite(suite: &Suite) -> Result<Totals, Box<dyn Error>> {
    let fixture: Json = serde_json::from_str(&protocol_fixtures::load(suite.fixture)?)?;
    let shapes = fixture
        .get("shapes")
        .and_then(Json::as_object)
        .ok_or("fixture shapes")?;
    let mut totals = Totals::default();
    for (service_id, shape) in shapes {
        if shape["type"] != "service" || shape["traits"].get(suite.protocol_id).is_none() {
            continue;
        }
        let bytes = model::compile_service(&fixture, service_id)?;
        let catalog = Catalog::borrow(&bytes)?;
        let service_name = service_id.rsplit('#').next().ok_or("service name")?;
        let service = catalog
            .service(&service_name.replace('.', "-"))?
            .ok_or("compiled service exists")?;
        for target in shape["operations"].as_array().into_iter().flatten() {
            let target = target["target"].as_str().ok_or("operation target")?;
            let operation = find_operation(service, target.rsplit('#').next().ok_or("op")?)?;
            for case in response_cases(shapes, target) {
                if case["code"].as_u64().unwrap_or(200) >= 300 || case["appliesTo"] == "server" {
                    continue;
                }
                bench_case(suite, service, operation, case, &mut totals)?;
            }
        }
    }
    Ok(totals)
}

fn find_operation<'a>(service: Service<'a>, name: &str) -> Result<Operation<'a>, Box<dyn Error>> {
    for entry in service.operations()? {
        let entry = entry?;
        if entry.name()? == name {
            return Ok(entry);
        }
    }
    Err("compiled catalog operation".into())
}

fn response_cases<'a>(shapes: &'a serde_json::Map<String, Json>, id: &str) -> &'a [Json] {
    shapes
        .get(id)
        .and_then(|shape| shape.get("traits"))
        .and_then(|traits| traits.get("smithy.test#httpResponseTests"))
        .and_then(Json::as_array)
        .map_or(&[], Vec::as_slice)
}

fn bench_case(
    suite: &Suite,
    service: Service<'_>,
    operation: Operation<'_>,
    case: &Json,
    totals: &mut Totals,
) -> Result<(), Box<dyn Error>> {
    let headers = headers(case)?;
    let body = case["body"].as_str().unwrap_or("").as_bytes();
    let context = ResponseContext {
        service,
        operation,
        protocol: suite.protocol,
        body,
        headers: &headers,
        status: StatusCode::OK,
        limits: DecodeLimits::default(),
    };
    aws_wire::response::decode(context)?;
    let region = Region::new(GLOBAL);
    let start = Instant::now();
    for _ in 0..ITERATIONS {
        black_box(aws_wire::response::decode(black_box(context))?);
    }
    let elapsed = start.elapsed();
    let stats = region.change();
    totals.decodes = totals.decodes.saturating_add(ITERATIONS);
    totals.nanos = totals.nanos.saturating_add(elapsed.as_nanos());
    totals.allocations = totals.allocations.saturating_add(stats.allocations);
    totals.bytes = totals.bytes.saturating_add(stats.bytes_allocated);
    Ok(())
}

fn headers(case: &Json) -> Result<HeaderMap, Box<dyn Error>> {
    let mut headers = HeaderMap::new();
    if let Some(values) = case["headers"].as_object() {
        for (name, value) in values {
            let header_name = HeaderName::from_bytes(name.as_bytes())?;
            let header_value =
                HeaderValue::from_str(value.as_str().ok_or("fixture header string")?)?;
            headers.append(header_name, header_value);
        }
    }
    Ok(headers)
}

/// Decodes one large body and reports throughput, allocation volume and peak
/// RSS growth. Runs in its own process; the catalog is compiled by the parent
/// so the child's RSS baseline excludes compile garbage.
fn run_large(index: usize, catalog_path: &str) -> Result<(), Box<dyn Error>> {
    let cases = large::cases();
    let case = cases.get(index).ok_or("large case index")?;
    let bytes = fs::read(catalog_path)?;
    let catalog = Catalog::borrow(&bytes)?;
    let service_name = case.service_id.rsplit('#').next().ok_or("service name")?;
    let service = catalog
        .service(&service_name.replace('.', "-"))?
        .ok_or("compiled service exists")?;
    let operation = find_operation(service, case.operation)?;
    let headers = HeaderMap::new();
    let context = ResponseContext {
        service,
        operation,
        protocol: case.protocol,
        body: case.body.as_bytes(),
        headers: &headers,
        status: StatusCode::OK,
        limits: DecodeLimits::default(),
    };

    reset_peak_rss()?;
    let baseline_kb = status_kb("VmRSS:")?;
    let region = Region::new(GLOBAL);
    black_box(aws_wire::response::decode(context)?);
    let first = region.change();
    let peak_growth_kb = status_kb("VmHWM:")?.saturating_sub(baseline_kb);

    let start = Instant::now();
    for _ in 0..case.iterations {
        black_box(aws_wire::response::decode(black_box(context))?);
    }
    let elapsed = start.elapsed();
    let iterations = u128::try_from(case.iterations)?;
    let decoded_bytes = u128::try_from(case.body.len())?.saturating_mul(iterations);
    let mb_per_s = decoded_bytes
        .checked_div(elapsed.as_micros().max(1))
        .unwrap_or(0);
    let ns_per = elapsed.as_nanos().checked_div(iterations).unwrap_or(0);
    println!(
        "{:<24} body={:>8} B decodes={:<4} MB/s={mb_per_s:<6} ns/decode={ns_per:<12} allocs/decode={:<8} bytes/decode={:<10} peak_rss_growth={peak_growth_kb} KiB",
        case.name,
        case.body.len(),
        case.iterations,
        first.allocations,
        first.bytes_allocated,
    );
    Ok(())
}

fn reset_peak_rss() -> Result<(), Box<dyn Error>> {
    fs::write("/proc/self/clear_refs", "5")?;
    Ok(())
}

fn status_kb(field: &str) -> Result<usize, Box<dyn Error>> {
    let status = fs::read_to_string("/proc/self/status")?;
    let line = status
        .lines()
        .find(|line| line.starts_with(field))
        .ok_or("proc status field")?;
    Ok(line
        .split_whitespace()
        .nth(1)
        .ok_or("proc status value")?
        .parse()?)
}
