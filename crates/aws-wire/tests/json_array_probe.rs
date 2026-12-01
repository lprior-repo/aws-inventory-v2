#[path = "../src/response/json/fixture_catalog.rs"]
mod fixture_catalog;

use aws_wire::{
    request::Protocol,
    response::{self, DecodeError, DecodeLimits, ResponseContext},
};
use http::{HeaderMap, StatusCode};
use inventory_core::{
    catalog::{Catalog, Operation, Service},
    record::{KeyRef, Record, Time, Value, ValueRef},
};
use std::{hint::black_box, time::Instant};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const MODEL: &str = r#"{"smithy":"2.0","shapes":{
"n#ArrayProbe":{"type":"service","version":"1","operations":[{"target":"n#ReadArrays"}],"traits":{"aws.api#service":{"sdkId":"ArrayProbe","endpointPrefix":"array-probe"},"aws.protocols#awsJson1_1":{}}},
"n#ReadArrays":{"type":"operation","output":{"target":"n#Output"}},
"n#Output":{"type":"structure","members":{"Values":{"target":"n#Values"},"Objects":{"target":"n#Objects"},"Dates":{"target":"n#Dates"},"Epochs":{"target":"n#Epochs"},"Matrix":{"target":"n#Matrix"},"Sparse":{"target":"n#Sparse"},"Document":{"target":"smithy.api#Document"}}},
"n#Values":{"type":"list","member":{"target":"smithy.api#String"}},
"n#Objects":{"type":"list","member":{"target":"n#Item"}},
"n#Item":{"type":"structure","members":{"Name":{"target":"smithy.api#String"},"Count":{"target":"smithy.api#Integer"}}},
"n#Dates":{"type":"list","member":{"target":"smithy.api#Timestamp","traits":{"smithy.api#timestampFormat":"date-time"}}},
"n#Epochs":{"type":"list","member":{"target":"smithy.api#Timestamp","traits":{"smithy.api#timestampFormat":"epoch-seconds"}}},
"n#Matrix":{"type":"list","member":{"target":"n#Values"}},
"n#Sparse":{"type":"list","member":{"target":"smithy.api#String"},"traits":{"smithy.api#sparse":{}}}
}}"#;

struct Fixture<'a> {
    catalog: Catalog<'a>,
    service: Service<'a>,
    operation: Operation<'a>,
    headers: HeaderMap,
}

impl<'a> Fixture<'a> {
    fn open(bytes: &'a [u8]) -> TestResult<Self> {
        let catalog = Catalog::borrow(bytes)?;
        let service = catalog.service("ArrayProbe")?.ok_or("missing service")?;
        let operation = service.operations()?.next().ok_or("missing operation")??;
        Ok(Self {
            catalog,
            service,
            operation,
            headers: HeaderMap::new(),
        })
    }

    fn context<'b>(&'b self, body: &'b [u8], limits: DecodeLimits) -> ResponseContext<'b> {
        ResponseContext {
            service: self.service,
            operation: self.operation,
            protocol: Protocol::AwsJson11,
            body,
            headers: &self.headers,
            status: StatusCode::OK,
            limits,
        }
    }

    fn field<'b>(&self, record: &'b Record, name: &str) -> TestResult<ValueRef<'b>> {
        for entry in record.root().iter()? {
            let (key, value) = entry?;
            if let KeyRef::Field(id) = key
                && self.catalog.field_name(id)? == name
            {
                return Ok(value);
            }
        }
        Err("missing output field".into())
    }
}

fn catalog_bytes() -> TestResult<Vec<u8>> {
    fixture_catalog::compile_service(&serde_json::from_str(MODEL)?, "n#ArrayProbe")
}

#[test]
#[ignore = "optimized JSON array decode microbenchmark"]
fn json_array_decode_benchmark() -> TestResult {
    let bytes = catalog_bytes()?;
    let fixture = Fixture::open(&bytes)?;
    for count in [1_usize, 100, 1_000, 10_000] {
        let values: Vec<_> = (0..count)
            .map(|index| format!("resource-{index:05}"))
            .collect();
        let body = serde_json::to_vec(&serde_json::json!({"Values": values}))?;
        measure(&fixture, &body, "strings", "Values", count)?;
    }
    for count in [1_usize, 100, 1_000] {
        let values: Vec<_> = (0..count)
            .map(
                |index| serde_json::json!({"Name": format!("resource-{index:05}"), "Count": index}),
            )
            .collect();
        let body = serde_json::to_vec(&serde_json::json!({"Objects": values}))?;
        measure(&fixture, &body, "structures", "Objects", count)?;
    }
    Ok(())
}

fn measure(
    fixture: &Fixture<'_>,
    body: &[u8],
    label: &str,
    field: &str,
    count: usize,
) -> TestResult {
    let context = fixture.context(body, DecodeLimits::default());
    let record = response::decode(context)?;
    let ValueRef::List(values) = fixture.field(&record, field)? else {
        return Err("benchmark output is not a list".into());
    };
    assert_eq!(values.count()?, count);
    let iterations = 50_000_usize
        .checked_div(count)
        .ok_or("empty benchmark")?
        .clamp(4, 1_000);
    for _ in 0..3 {
        black_box(response::decode(black_box(context))?);
    }
    let mut samples = Vec::new();
    for _ in 0..9 {
        let started = Instant::now();
        for _ in 0..iterations {
            black_box(response::decode(black_box(context))?);
        }
        samples.push(started.elapsed().as_nanos());
    }
    println!(
        "JSON_ARRAY_PROBE workload={label} count={count} body_bytes={} iterations={iterations} sample_ns={samples:?}",
        body.len()
    );
    Ok(())
}

#[test]
fn array_frames_keep_nested_targets_and_member_timestamp_formats() -> TestResult {
    let bytes = catalog_bytes()?;
    let fixture = Fixture::open(&bytes)?;
    let body = br#"{"Dates":["1970-01-01T00:00:01Z","1970-01-01T00:00:02.5Z"],"Epochs":[1,2.5],"Matrix":[["a","b"],[],["c"]],"Document":[null,[1],{"nested":["x"]}]}"#;
    let record = response::decode(fixture.context(body, DecodeLimits::default()))?;
    for field in ["Dates", "Epochs"] {
        let ValueRef::List(values) = fixture.field(&record, field)? else {
            return Err("timestamps are not a list".into());
        };
        let values = values
            .iter()?
            .map(|value| value?.to_value())
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(
            values,
            vec![
                Value::Time(Time::new(1, 0)?),
                Value::Time(Time::new(2, 500_000_000)?)
            ]
        );
    }
    let ValueRef::List(rows) = fixture.field(&record, "Matrix")? else {
        return Err("matrix is not a list".into());
    };
    let mut actual = Vec::new();
    for row in rows.iter()? {
        let ValueRef::List(values) = row? else {
            return Err("matrix row is not a list".into());
        };
        actual.push(
            values
                .iter()?
                .map(|value| value?.to_value())
                .collect::<Result<Vec<_>, _>>()?,
        );
    }
    assert_eq!(
        actual,
        vec![
            vec![Value::Text("a".into()), Value::Text("b".into())],
            vec![],
            vec![Value::Text("c".into())]
        ]
    );
    let ValueRef::List(document) = fixture.field(&record, "Document")? else {
        return Err("document is not a list".into());
    };
    assert_eq!(document.count()?, 3);
    assert!(matches!(document.get(0)?, Some(ValueRef::Null)));
    Ok(())
}

#[test]
fn array_frames_keep_sparse_null_and_presence_semantics() -> TestResult {
    let bytes = catalog_bytes()?;
    let fixture = Fixture::open(&bytes)?;
    let body = br#"{"Values":[null,"value"],"Sparse":[null,"value"]}"#;
    for (limits, count) in [
        (DecodeLimits::default(), 1),
        (DecodeLimits::default().preserve_raw_values(), 2),
    ] {
        let record = response::decode(fixture.context(body, limits))?;
        for (field, expected) in [("Values", count), ("Sparse", 2)] {
            let ValueRef::List(values) = fixture.field(&record, field)? else {
                return Err("output is not a list".into());
            };
            assert_eq!(values.count()?, expected);
        }
    }
    assert!(
        response::decode(fixture.context(body, DecodeLimits::default().preserve_field_presence()))
            .is_err()
    );
    let sparse = br#"{"Sparse":[null,"value"],"Values":[]}"#;
    assert!(
        response::decode(
            fixture.context(sparse, DecodeLimits::default().preserve_field_presence())
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn array_frames_keep_unknown_value_validation_and_node_depth_bounds() -> TestResult {
    let bytes = catalog_bytes()?;
    let fixture = Fixture::open(&bytes)?;
    let malformed = br#"{"unknown":[[1,]],"Values":[]}"#;
    assert!(response::decode(fixture.context(malformed, DecodeLimits::default())).is_err());
    let body = br#"{"unknown":[[1,2]],"Values":["value"]}"#;
    assert!(response::decode(fixture.context(body, DecodeLimits::default())).is_ok());
    for limits in [
        DecodeLimits::new(1_024, 3, 32)?,
        DecodeLimits::new(1_024, 100, 1)?,
    ] {
        assert!(matches!(
            response::decode(fixture.context(body, limits)),
            Err(DecodeError::Limit(_))
        ));
    }
    Ok(())
}

#[path = "json_array_probe/controls.rs"]
mod controls;
