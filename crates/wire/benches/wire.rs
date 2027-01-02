use criterion::{Criterion, criterion_group, criterion_main};
use http::Method;
use inventory_core::catalog::Catalog;
use inventory_core::record::{Key, MemberExclusions, Value};
use inventory_wire::decode::{self, DecodeContext};
use inventory_wire::encode::{self, UNKNOWN_MEMBER};
use inventory_wire::ir::{OperationIr, ServiceIr};
use inventory_wire::{Services, request};
use std::collections::BTreeMap;
use std::error::Error;

type BenchResult<T> = Result<T, Box<dyn Error>>;

fn catalog_bytes() -> BenchResult<Vec<u8>> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    Ok(std::fs::read(path)?)
}

fn fail(error: Box<dyn Error>) -> ! {
    eprintln!("wire benchmark setup failed: {error}");
    std::process::exit(1)
}

fn bench(c: &mut Criterion) {
    if let Err(error) = run(c) {
        fail(error);
    }
}

fn run(c: &mut Criterion) -> BenchResult<()> {
    let bytes = catalog_bytes()?;
    let catalog = Catalog::borrow(&bytes)?;
    let services = Services::new(catalog)?;
    let runtime = inventory_core::catalog::runtime::RuntimeCatalog::from_bytes(&bytes)?;
    c.bench_function("services/index_validated_catalog", |b| {
        b.iter(|| std::hint::black_box(Services::from_runtime(&runtime)))
    });
    c.bench_function("services/compile_validated_ec2_dynamodb_s3", |b| {
        b.iter(|| {
            if let Err(error) = compile_representative(&runtime) {
                fail(error);
            }
        })
    });
    let warm = services.call("dynamodb", "ListTables")?;
    if warm.service.name.as_ref() != "dynamodb" || warm.operation.name.as_ref() != "ListTables" {
        return Err("warmed service lookup returned a different operation".into());
    }
    c.bench_function("services/call_warmed_dynamodb_list_tables", |b| {
        b.iter(|| std::hint::black_box(services.call("dynamodb", "ListTables")))
    });
    check_cold_call(&bytes)?;
    c.bench_function("services/call_cold_compile_dynamodb_list_tables", |b| {
        b.iter(|| std::hint::black_box(cold_call(&bytes)))
    });
    bench_requests(c, &services)?;
    bench_decoders(c, &services)?;
    Ok(())
}

fn compile_representative(
    runtime: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
) -> BenchResult<()> {
    let services = Services::from_runtime(runtime)?;
    for name in ["ec2", "dynamodb", "s3"] {
        std::hint::black_box(services.get(name)?);
    }
    Ok(())
}

fn check_cold_call(bytes: &[u8]) -> BenchResult<()> {
    let catalog = Catalog::borrow(bytes)?;
    let services = Services::new(catalog)?;
    let call = services.call("dynamodb", "ListTables")?;
    if call.service.name.as_ref() != "dynamodb" || call.operation.name.as_ref() != "ListTables" {
        return Err("cold service compilation returned a different operation".into());
    }
    Ok(())
}

fn cold_call(bytes: &[u8]) -> BenchResult<()> {
    let catalog = Catalog::borrow(bytes)?;
    let services = Services::new(catalog)?;
    std::hint::black_box(services.call("dynamodb", "ListTables"))?;
    Ok(())
}

fn input_value(
    service: &ServiceIr,
    operation: &OperationIr,
    fields: &[(&str, Value)],
) -> BenchResult<Value> {
    let shape = service.shape(operation.input)?;
    let entries = fields
        .iter()
        .map(|(name, value)| {
            let (_, member) = shape
                .member_by_name(name)
                .ok_or("request input member missing")?;
            Ok((Key::Field(member.field), value.clone()))
        })
        .collect::<BenchResult<BTreeMap<_, _>>>()?;
    Ok(Value::Map(entries))
}

fn expected_fields(
    service: &ServiceIr,
    operation: &OperationIr,
    fields: &[(&str, Value)],
) -> BenchResult<BTreeMap<Key, Value>> {
    let shape = service.shape(operation.output)?;
    fields
        .iter()
        .map(|(name, value)| {
            let (_, member) = shape
                .member_by_name(name)
                .ok_or("response member missing")?;
            Ok((Key::Field(member.field), value.clone()))
        })
        .collect()
}

struct RequestCase<'a> {
    name: &'a str,
    operation_name: &'a str,
    endpoint: &'a str,
    fields: &'a [(&'a str, Value)],
    method: Method,
}

fn benchmark_request(
    c: &mut Criterion,
    services: &Services<'_>,
    case: &RequestCase<'_>,
    body_check: impl Fn(&[u8]) -> BenchResult<()>,
) -> BenchResult<()> {
    let RequestCase {
        name,
        operation_name,
        endpoint,
        fields,
        method,
    } = case;
    let call = services.call(name, operation_name)?;
    let input = input_value(call.service, call.operation, fields)?;
    let Value::Map(map_input) = input else {
        return Err("benchmark input is not a map".into());
    };
    let members = encode::members(
        call.service.shape(call.operation.input)?,
        &map_input,
        UNKNOWN_MEMBER,
    )?;
    let request = request::build(call.service, call.operation, &members, endpoint)?;
    if request.method() != method || request.uri().host().is_none() {
        return Err(format!("{name}.{operation_name} request metadata differs").into());
    }
    body_check(request.body().as_ref())?;
    c.bench_function(&format!("request/{name}/{operation_name}"), |b| {
        b.iter(|| {
            std::hint::black_box(request::build(
                call.service,
                call.operation,
                &members,
                endpoint,
            ))
        })
    });
    Ok(())
}

fn bench_requests(c: &mut Criterion, services: &Services<'_>) -> BenchResult<()> {
    benchmark_ec2_request(c, services)?;
    benchmark_cloudwatch_request(c, services)?;
    benchmark_dynamodb_request(c, services)
}

fn benchmark_ec2_request(c: &mut Criterion, services: &Services<'_>) -> BenchResult<()> {
    benchmark_request(
        c,
        services,
        &RequestCase {
            name: "ec2",
            operation_name: "DescribeInstances",
            endpoint: "https://ec2.us-east-1.amazonaws.com",
            fields: &[("MaxResults", Value::Int(50))],
            method: Method::POST,
        },
        |body| {
            let resolved_body = std::str::from_utf8(body)?;
            if resolved_body.contains("Action=DescribeInstances")
                && resolved_body.contains("Version=2016-11-15")
                && resolved_body.contains("MaxResults=50")
            {
                return Ok(());
            }
            Err("EC2 query request body did not match its protocol fields".into())
        },
    )
}

fn benchmark_cloudwatch_request(c: &mut Criterion, services: &Services<'_>) -> BenchResult<()> {
    benchmark_request(
        c,
        services,
        &RequestCase {
            name: "cloudwatch",
            operation_name: "ListMetrics",
            endpoint: "https://monitoring.us-east-1.amazonaws.com",
            fields: &[
                ("Namespace", Value::Text("AWS/EC2".into())),
                ("MetricName", Value::Text("CPUUtilization".into())),
            ],
            method: Method::POST,
        },
        |body| {
            let mut decoder = minicbor::Decoder::new(body);
            let mut fields = BTreeMap::new();
            if decoder.map()?.is_some() {
                return Err("CloudWatch requires a streaming structure".into());
            }
            while decoder.datatype()? != minicbor::data::Type::Break {
                fields.insert(decoder.str()?, decoder.str()?);
            }
            decoder.skip()?;
            if decoder.position() != body.len()
                || fields
                    != BTreeMap::from([("Namespace", "AWS/EC2"), ("MetricName", "CPUUtilization")])
            {
                return Err("CloudWatch CBOR request body differed from its input".into());
            }
            Ok(())
        },
    )
}

fn benchmark_dynamodb_request(c: &mut Criterion, services: &Services<'_>) -> BenchResult<()> {
    benchmark_request(
        c,
        services,
        &RequestCase {
            name: "dynamodb",
            operation_name: "ListTables",
            endpoint: "https://dynamodb.us-east-1.amazonaws.com",
            fields: &[
                ("Limit", Value::Int(100)),
                ("ExclusiveStartTableName", Value::Text("inventory".into())),
            ],
            method: Method::POST,
        },
        |body| {
            let actual: serde_json::Value = serde_json::from_slice(body)?;
            let expected = serde_json::json!({
                "Limit": 100,
                "ExclusiveStartTableName": "inventory"
            });
            if actual == expected {
                return Ok(());
            }
            Err("DynamoDB JSON request body did not match its input".into())
        },
    )
}

fn bench_decoders(c: &mut Criterion, services: &Services<'_>) -> BenchResult<()> {
    benchmark_json_decode(c, services)?;
    benchmark_xml_decode(c, services)?;
    benchmark_cbor_decode(c, services)
}

fn benchmark_json_decode(c: &mut Criterion, services: &Services<'_>) -> BenchResult<()> {
    let call = services.call("dynamodb", "ListTables")?;
    let body = br#"{"TableNames":["inventory","events"],"LastEvaluatedTableName":"events"}"#;
    let context = DecodeContext::new(call.service, MemberExclusions::default());
    let expected = expected_fields(
        call.service,
        call.operation,
        &[
            (
                "TableNames",
                Value::List(vec![
                    Value::Text("inventory".into()),
                    Value::Text("events".into()),
                ]),
            ),
            ("LastEvaluatedTableName", Value::Text("events".into())),
        ],
    )?;
    if decode::json::decode_root(&context, call.operation, body)? != expected {
        return Err("DynamoDB JSON decoder returned an unexpected record".into());
    }
    c.bench_function("decode/json/dynamodb_list_tables", |b| {
        b.iter(|| {
            std::hint::black_box(decode::json::decode_root(
                &context,
                call.operation,
                std::hint::black_box(body),
            ))
        })
    });
    Ok(())
}

fn benchmark_xml_decode(c: &mut Criterion, services: &Services<'_>) -> BenchResult<()> {
    let call = services.call("ec2", "DescribeInstances")?;
    let body = b"<DescribeInstancesResponse><reservationSet/></DescribeInstancesResponse>";
    let context = DecodeContext::new(call.service, MemberExclusions::default());
    let expected = expected_fields(
        call.service,
        call.operation,
        &[("Reservations", Value::List(Vec::new()))],
    )?;
    if decode::xml::decode_root(&context, call.operation, body)? != expected {
        return Err("EC2 XML decoder returned an unexpected record".into());
    }
    c.bench_function("decode/xml/ec2_describe_instances", |b| {
        b.iter(|| {
            std::hint::black_box(decode::xml::decode_root(
                &context,
                call.operation,
                std::hint::black_box(body),
            ))
        })
    });
    Ok(())
}

fn benchmark_cbor_decode(c: &mut Criterion, services: &Services<'_>) -> BenchResult<()> {
    let call = services.call("cloudwatch", "ListMetrics")?;
    let body = b"\xa1\x67Metrics\x80";
    let context = DecodeContext::new(call.service, MemberExclusions::default());
    let expected = expected_fields(
        call.service,
        call.operation,
        &[("Metrics", Value::List(Vec::new()))],
    )?;
    if decode::cbor::decode_root(&context, call.operation, body)? != expected {
        return Err("CloudWatch CBOR decoder returned an unexpected record".into());
    }
    c.bench_function("decode/cbor/cloudwatch_list_metrics", |b| {
        b.iter(|| {
            std::hint::black_box(decode::cbor::decode_root(
                &context,
                call.operation,
                std::hint::black_box(body),
            ))
        })
    });
    Ok(())
}

criterion_group!(benches, bench);
criterion_main!(benches);
