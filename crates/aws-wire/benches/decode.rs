use aws_wire::{
    request::Protocol,
    response::{self, DecodeLimits, ResponseContext},
};
use base64::Engine as _;
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use http::{HeaderMap, StatusCode};
use inventory_core::catalog::Catalog;
use serde_json::Value;
use std::error::Error;

#[path = "../src/response/json/fixture_catalog.rs"]
mod fixture_catalog;

struct Suite {
    name: &'static str,
    file: &'static str,
    protocol_id: &'static str,
    protocol: Protocol,
    cbor: bool,
}

struct Sample {
    catalog_bytes: Vec<u8>,
    service_name: String,
    operation_name: String,
    protocol: Protocol,
    body: Vec<u8>,
}
struct JsonOperation<'a> {
    service: inventory_core::catalog::Service<'a>,
    operation: inventory_core::catalog::Operation<'a>,
    operation_name: &'a str,
    catalog_bytes: &'a [u8],
    service_name: &'a str,
}

const SUITES: [Suite; 7] = [
    Suite {
        name: "aws-json-1.0",
        file: "awsJson1_0.json",
        protocol_id: "aws.protocols#awsJson1_0",
        protocol: Protocol::AwsJson10,
        cbor: false,
    },
    Suite {
        name: "aws-json-1.1",
        file: "awsJson1_1.json",
        protocol_id: "aws.protocols#awsJson1_1",
        protocol: Protocol::AwsJson11,
        cbor: false,
    },
    Suite {
        name: "rest-json-1",
        file: "restJson1.json",
        protocol_id: "aws.protocols#restJson1",
        protocol: Protocol::RestJson1,
        cbor: false,
    },
    Suite {
        name: "rpc-v2-cbor",
        file: "rpcv2Cbor.json",
        protocol_id: "smithy.protocols#rpcv2Cbor",
        protocol: Protocol::RpcV2Cbor,
        cbor: true,
    },
    Suite {
        name: "aws-query",
        file: "awsQuery.json",
        protocol_id: "aws.protocols#awsQuery",
        protocol: Protocol::AwsQuery,
        cbor: false,
    },
    Suite {
        name: "ec2-query",
        file: "ec2Query.json",
        protocol_id: "aws.protocols#ec2Query",
        protocol: Protocol::Ec2Query,
        cbor: false,
    },
    Suite {
        name: "rest-xml",
        file: "restXml.json",
        protocol_id: "aws.protocols#restXml",
        protocol: Protocol::RestXml,
        cbor: false,
    },
];

fn samples(suite: &Suite) -> Result<Vec<Sample>, Box<dyn Error>> {
    let path = format!(
        "{}/tests/fixtures/protocol-tests/{}",
        env!("CARGO_MANIFEST_DIR"),
        suite.file
    );
    let source = std::fs::read_to_string(path)?;
    let fixture: Value = serde_json::from_str(&source)?;
    let shapes = fixture
        .get("shapes")
        .and_then(Value::as_object)
        .ok_or("fixture shapes")?;
    if suite.cbor {
        return cbor_samples(suite, &fixture, shapes);
    }
    let mut candidates = Vec::new();
    for (service_id, service_shape) in shapes {
        if service_shape["type"] != "service"
            || service_shape["traits"].get(suite.protocol_id).is_none()
        {
            continue;
        }
        let catalog_bytes = fixture_catalog::compile_service(&fixture, service_id)?;
        let catalog = Catalog::borrow(&catalog_bytes)?;
        let service_name = service_id
            .rsplit('#')
            .next()
            .ok_or("service name")?
            .replace('.', "-");
        let service = catalog.service(&service_name)?.ok_or("fixture service")?;
        let references = service_shape["operations"]
            .as_array()
            .ok_or("service operations")?;
        for reference in references {
            collect_operation_samples(
                suite,
                shapes,
                reference["target"].as_str().ok_or("operation target")?,
                service,
                &catalog_bytes,
                &service_name,
                &mut candidates,
            )?;
        }
        if candidates.len() >= 3 {
            break;
        }
    }
    pick_samples(suite, candidates)
}
fn pick_samples(suite: &Suite, mut candidates: Vec<Sample>) -> Result<Vec<Sample>, Box<dyn Error>> {
    candidates.sort_by_key(|sample| sample.body.len());
    if candidates.len() < 3 {
        return Err(format!(
            "{} fixture has fewer than three captured successful response bodies",
            suite.name
        )
        .into());
    }
    let count = candidates.len();
    let last = count.checked_sub(1).ok_or("sample count")?;
    Ok([0, count / 2, last]
        .into_iter()
        .filter_map(|index| candidates.get(index))
        .map(|sample| Sample {
            catalog_bytes: sample.catalog_bytes.clone(),
            service_name: sample.service_name.clone(),
            operation_name: sample.operation_name.clone(),
            protocol: sample.protocol,
            body: sample.body.clone(),
        })
        .collect())
}
fn cbor_samples(
    suite: &Suite,
    fixture: &Value,
    shapes: &serde_json::Map<String, Value>,
) -> Result<Vec<Sample>, Box<dyn Error>> {
    let mut candidates = Vec::new();
    for shape in shapes.values() {
        if shape["type"] == "operation" {
            collect_cbor_operation(suite, fixture, shape, &mut candidates)?;
        }
    }
    pick_samples(suite, candidates)
}

fn collect_cbor_operation(
    suite: &Suite,
    fixture: &Value,
    shape: &Value,
    candidates: &mut Vec<Sample>,
) -> Result<(), Box<dyn Error>> {
    let cases = shape
        .get("traits")
        .and_then(|traits| traits.get("smithy.test#httpResponseTests"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    if !cases
        .clone()
        .any(|case| case["protocol"] == suite.protocol_id)
    {
        return Ok(());
    }
    let catalog_bytes = compile_cbor_operation(fixture, shape)?;
    let catalog = Catalog::borrow(&catalog_bytes)?;
    let service_name = "DecodeBenchService";
    let service = catalog.service(service_name)?.ok_or("fixture service")?;
    let operation = service
        .operations()?
        .find_map(|entry| match entry {
            Ok(candidate) if candidate.name().ok() == Some("DecodeBenchOperation") => {
                Some(Ok(candidate))
            }
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .transpose()?
        .ok_or("fixture operation")?;
    collect_cbor_responses(suite, cases, service, operation, &catalog_bytes, candidates)
}

fn collect_cbor_responses<'a>(
    suite: &Suite,
    cases: impl Iterator<Item = &'a Value>,
    service: inventory_core::catalog::Service<'_>,
    operation: inventory_core::catalog::Operation<'_>,
    catalog_bytes: &[u8],
    candidates: &mut Vec<Sample>,
) -> Result<(), Box<dyn Error>> {
    for case in cases {
        if case["protocol"] != suite.protocol_id
            || case["appliesTo"] == "server"
            || case["code"]
                .as_u64()
                .is_some_and(|code| !(200..300).contains(&code))
        {
            continue;
        }
        let Some(text) = case["body"].as_str() else {
            continue;
        };
        let body = base64::engine::general_purpose::STANDARD.decode(text)?;
        if body.is_empty() {
            continue;
        }
        let headers = HeaderMap::new();
        let context = ResponseContext {
            service,
            operation,
            protocol: suite.protocol,
            body: &body,
            headers: &headers,
            status: StatusCode::OK,
            limits: DecodeLimits::default(),
        };
        if response::decode(context).is_ok() {
            candidates.push(Sample {
                catalog_bytes: catalog_bytes.to_vec(),
                service_name: "DecodeBenchService".to_owned(),
                operation_name: "DecodeBenchOperation".to_owned(),
                protocol: suite.protocol,
                body,
            });
        }
    }
    Ok(())
}

fn compile_cbor_operation(
    fixture: &Value,
    source_operation: &Value,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut model = fixture.clone();
    let shapes = model
        .get_mut("shapes")
        .and_then(Value::as_object_mut)
        .ok_or("fixture shapes")?;
    let mut operation = source_operation.clone();
    if let Some(fields) = operation.as_object_mut() {
        fields.remove("traits");
        fields.remove("errors");
    }
    shapes.insert("decode.bench#DecodeBenchOperation".to_owned(), operation);
    shapes.insert(
        "decode.bench#DecodeBenchService".to_owned(),
        serde_json::json!({
            "operations": [{"target": "decode.bench#DecodeBenchOperation"}],
            "traits": {"smithy.protocols#rpcv2Cbor": {}},
            "type": "service",
            "version": "2025-06-20"
        }),
    );
    fixture_catalog::compile_service(&model, "decode.bench#DecodeBenchService")
}

fn collect_operation_samples(
    suite: &Suite,
    shapes: &serde_json::Map<String, Value>,
    operation_id: &str,
    service: inventory_core::catalog::Service<'_>,
    catalog_bytes: &[u8],
    service_name: &str,
    candidates: &mut Vec<Sample>,
) -> Result<(), Box<dyn Error>> {
    let operation_name = operation_id.rsplit('#').next().ok_or("operation name")?;
    let operation = service
        .operations()?
        .find_map(|entry| match entry {
            Ok(candidate) if candidate.name().ok() == Some(operation_name) => Some(Ok(candidate)),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .transpose()?
        .ok_or("fixture operation")?;
    let cases = shapes
        .get(operation_id)
        .and_then(|shape| shape.get("traits"))
        .and_then(|traits| traits.get("smithy.test#httpResponseTests"))
        .and_then(Value::as_array)
        .map(Vec::as_slice);
    collect_json_responses(
        suite,
        cases,
        JsonOperation {
            service,
            operation,
            operation_name,
            catalog_bytes,
            service_name,
        },
        candidates,
    )
}
fn collect_json_responses(
    suite: &Suite,
    cases: Option<&[Value]>,
    operation: JsonOperation<'_>,
    candidates: &mut Vec<Sample>,
) -> Result<(), Box<dyn Error>> {
    for case in cases.into_iter().flatten() {
        if case["appliesTo"] == "server"
            || case["code"]
                .as_u64()
                .is_some_and(|code| !(200..300).contains(&code))
        {
            continue;
        }
        let Some(body) = case["body"].as_str().map(str::as_bytes) else {
            continue;
        };
        if body.is_empty() {
            continue;
        }
        let headers = HeaderMap::new();
        let context = ResponseContext {
            service: operation.service,
            operation: operation.operation,
            protocol: suite.protocol,
            body,
            headers: &headers,
            status: StatusCode::OK,
            limits: DecodeLimits::default(),
        };
        if response::decode(context).is_ok() {
            candidates.push(Sample {
                catalog_bytes: operation.catalog_bytes.to_vec(),
                service_name: operation.service_name.to_owned(),
                operation_name: operation.operation_name.to_owned(),
                protocol: suite.protocol,
                body: body.to_vec(),
            });
        }
    }
    Ok(())
}

fn bench_decode(criterion: &mut Criterion) {
    for suite in &SUITES {
        if let Err(error) = bench_suite(criterion, suite) {
            eprintln!("skipping {}: {error}", suite.name);
        }
    }
}

fn bench_suite(criterion: &mut Criterion, suite: &Suite) -> Result<(), Box<dyn Error>> {
    let samples = match samples(suite) {
        Ok(samples) => samples,
        Err(error) => {
            eprintln!("skipping {}: {error}", suite.name);
            return Ok(());
        }
    };
    let mut group = criterion.benchmark_group("response-decode");
    for (size, sample) in ["small", "medium", "large"].into_iter().zip(samples) {
        let Ok(catalog) = Catalog::borrow(&sample.catalog_bytes) else {
            eprintln!("skipping {} {size}: invalid catalog", suite.name);
            continue;
        };
        let Ok(Some(service)) = catalog.service(&sample.service_name) else {
            eprintln!("skipping {} {size}: missing service", suite.name);
            continue;
        };
        let Ok(operation) = service.operations().and_then(|mut operations| {
            operations
                .find_map(|entry| match entry {
                    Ok(candidate)
                        if candidate.name().ok() == Some(sample.operation_name.as_str()) =>
                    {
                        Some(Ok(candidate))
                    }
                    Ok(_) => None,
                    Err(error) => Some(Err(error)),
                })
                .transpose()?
                .ok_or(inventory_core::catalog::CatalogError::Reference)
        }) else {
            eprintln!("skipping {} {size}: missing operation", suite.name);
            continue;
        };
        let headers = HeaderMap::new();
        let context = ResponseContext {
            service,
            operation,
            protocol: sample.protocol,
            body: &sample.body,
            headers: &headers,
            status: StatusCode::OK,
            limits: DecodeLimits::default(),
        };
        group.throughput(Throughput::Bytes(u64::try_from(sample.body.len())?));
        group.bench_with_input(
            BenchmarkId::new(suite.name, format!("{size}-{}B", sample.body.len())),
            &sample,
            |bencher, _sample| {
                bencher
                    .iter(|| std::hint::black_box(response::decode(std::hint::black_box(context))));
            },
        );
    }
    group.finish();
    Ok(())
}

criterion_group!(benches, bench_decode);
criterion_main!(benches);
