#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate decode errors with `?`"
)]

mod bodies;
mod model;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::LazyLock;

use http::HeaderMap;
use http::header::HeaderValue;
use inventory_core::catalog::Catalog;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_core::record::{FieldId, Key, MemberExclusions, Time, Value};

use super::{decode_payload, decode_root};
use crate::Services;
use crate::decode::{DecodeContext, rest};
use crate::ir::{ServiceIr, ShapeIr, ShapeKind};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

type Case = (&'static str, &'static str, &'static str);

#[derive(Default)]
struct Report(usize);

impl Report {
    fn check(&mut self, label: &str, actual: &str, expected: &str) {
        if actual != expected {
            self.0 = self.0.saturating_add(1);
            eprintln!("MISMATCH {label}\n  actual:   {actual}\n  expected: {expected}");
        }
    }

    fn contains(&mut self, label: &str, actual: &str, fragment: &str) {
        if !actual.contains(fragment) {
            self.0 = self.0.saturating_add(1);
            eprintln!("MISSING {label}\n  actual:   {actual}\n  fragment: {fragment}");
        }
    }

    fn finish(self) -> TestResult<()> {
        if self.0 == 0 {
            return Ok(());
        }
        Err(format!("{} mismatched cases", self.0).into())
    }
}

fn render(service: &ServiceIr, shape: &ShapeIr, value: &Value, out: &mut String) -> TestResult<()> {
    match (&shape.kind, value) {
        (ShapeKind::Structure | ShapeKind::Union, Value::Map(fields)) => {
            render_fields(service, shape, fields, out)?;
        }
        (ShapeKind::List(list), Value::List(items)) => {
            let target = service.shape(list.element.target)?;
            render_list(service, target, items, out)?;
        }
        (ShapeKind::Map(map), Value::Map(entries)) => {
            let target = service.shape(map.value.target)?;
            render_map(service, target, entries, out)?;
        }
        _ => render_scalar(shape, value, out)?,
    }
    Ok(())
}

fn render_list(
    service: &ServiceIr,
    target: &ShapeIr,
    items: &[Value],
    out: &mut String,
) -> TestResult<()> {
    out.push('[');
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        render(service, target, item, out)?;
    }
    out.push(']');
    Ok(())
}

fn render_map(
    service: &ServiceIr,
    target: &ShapeIr,
    entries: &BTreeMap<Key, Value>,
    out: &mut String,
) -> TestResult<()> {
    out.push('<');
    for (index, (key, item)) in entries.iter().enumerate() {
        let Key::Name(name) = key else {
            return Err("field key inside a map".into());
        };
        if index > 0 {
            out.push(',');
        }
        write!(out, "{name}:")?;
        render(service, target, item, out)?;
    }
    out.push('>');
    Ok(())
}

fn render_scalar(shape: &ShapeIr, value: &Value, out: &mut String) -> TestResult<()> {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => write!(out, "{flag}")?,
        Value::Int(number) => write!(out, "{number}")?,
        Value::Float(number) => write!(out, "f{}", number.to_f64())?,
        Value::Text(text) => write!(out, "{text:?}")?,
        Value::Bytes(bytes) => write!(out, "b{bytes:?}")?,
        Value::Time(time) => write!(out, "t{}.{}", time.seconds(), time.nanoseconds())?,
        Value::List(_) | Value::Map(_) => {
            return Err(format!("{} holds {value:?}", shape.name).into());
        }
    }
    Ok(())
}

fn render_fields(
    service: &ServiceIr,
    shape: &ShapeIr,
    fields: &BTreeMap<Key, Value>,
    out: &mut String,
) -> TestResult<()> {
    let mut named = Vec::new();
    for (key, value) in fields {
        let Key::Field(field) = key else {
            return Err("name key inside a structure".into());
        };
        let (_, member) = shape
            .member_by_field(*field)
            .ok_or("field outside the shape")?;
        let mut text = String::new();
        render(service, service.shape(member.target)?, value, &mut text)?;
        named.push((member.name.as_ref(), text));
    }
    named.sort_unstable();
    out.push('{');
    for (index, (name, text)) in named.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        write!(out, "{name}={text}")?;
    }
    out.push('}');
    Ok(())
}

fn find_shape<'a>(service: &'a ServiceIr, name: &str) -> TestResult<&'a ShapeIr> {
    let qualified = format!("#{name}");
    service
        .shapes
        .iter()
        .find(|shape| shape.name.as_ref() == name || shape.name.ends_with(&qualified))
        .ok_or_else(|| format!("shape {name} absent").into())
}

fn root(context: &DecodeContext<'_>, operation: &str, body: &str) -> TestResult<String> {
    let inner_operation = context
        .service
        .operation(operation)
        .ok_or_else(|| format!("operation {operation} absent"))?;
    let shape = context.service.shape(inner_operation.output)?;
    match decode_root(context, inner_operation, body.as_bytes()) {
        Ok(fields) => {
            let mut out = String::new();
            render_fields(context.service, shape, &fields, &mut out)?;
            Ok(out)
        }
        Err(error) => Ok(format!("ERR {error}")),
    }
}

fn payload(
    context: &DecodeContext<'_>,
    holder: &str,
    member: &str,
    body: &str,
) -> TestResult<String> {
    let resolved_holder = find_shape(context.service, holder)?;
    let (_, inner_member) = resolved_holder
        .member_by_name(member)
        .ok_or_else(|| format!("member {member} absent"))?;
    let target = context.service.shape(inner_member.target)?;
    Ok(
        match decode_payload(context, inner_member, body.as_bytes()) {
            Ok(Some(value)) => {
                let mut out = String::new();
                render(context.service, target, &value, &mut out)?;
                out
            }
            Ok(None) => "NONE".to_owned(),
            Err(error) => format!("ERR {error}"),
        },
    )
}

fn excluding(fields: &[u32]) -> TestResult<MemberExclusions> {
    let mut excluded = Vec::new();
    for field in fields {
        excluded.push(FieldId::new(*field)?);
    }
    Ok(MemberExclusions::new(excluded)?)
}

fn run(service: &ServiceIr, excluded: &[u32], cases: &[Case]) -> TestResult<()> {
    let context = DecodeContext::new(service, excluding(excluded)?);
    let mut report = Report::default();
    for (operation, body, expected) in cases {
        report.check(body, &root(&context, operation, body)?, expected);
    }
    report.finish()
}

fn run_payload(service: &ServiceIr, excluded: &[u32], cases: &[Case]) -> TestResult<()> {
    let context = DecodeContext::new(service, excluding(excluded)?);
    let mut report = Report::default();
    for (member, body, expected) in cases {
        report.check(body, &payload(&context, "Holder", member, body)?, expected);
    }
    report.finish()
}

#[test]
fn rest_xml_decodes_every_shape_kind() -> TestResult<()> {
    let service = model::service("example", RuntimeProtocol::RestXml, true)?;
    run(&service, &[], bodies::SCALAR_CASES)?;
    run(&service, &[], bodies::COLLECTION_CASES)?;
    run(&service, &[], bodies::STRUCTURE_CASES)?;
    run(&service, &[], bodies::UNION_CASES)
}

#[test]
fn rest_xml_reports_reference_error_texts() -> TestResult<()> {
    let service = model::service("example", RuntimeProtocol::RestXml, true)?;
    run(&service, &[], bodies::ERROR_CASES)
}

#[test]
fn exclusions_skip_members_at_every_depth() -> TestResult<()> {
    let service = model::service("example", RuntimeProtocol::RestXml, true)?;
    run(
        &service,
        &[212, 202, 101, 111, 102, 207],
        bodies::EXCLUSION_CASES,
    )?;
    run_payload(
        &service,
        &[301],
        &[("Body", "<Leaf><Name>n</Name></Leaf>", "NONE")],
    )
}

#[test]
fn nesting_is_bounded_by_the_record_depth_limit() -> TestResult<()> {
    let service = model::service("example", RuntimeProtocol::RestXml, true)?;
    let context = DecodeContext::new(&service, MemberExclusions::default());
    let chain = |links: usize| {
        format!(
            "<Result><Node>{}<Label>x</Label>{}</Node></Result>",
            "<Next>".repeat(links),
            "</Next>".repeat(links)
        )
    };
    let deepest = format!(
        "{{Node={}{{Label=\"x\"}}{}}}",
        "{Next=".repeat(32),
        "}".repeat(32)
    );
    let mut report = Report::default();
    report.check(
        "32 links",
        &root(&context, "Everything", &chain(32))?,
        &deepest,
    );
    report.check(
        "33 links",
        &root(&context, "Everything", &chain(33))?,
        "ERR output nesting exceeds record depth limit",
    );
    report.finish()
}

#[test]
fn query_protocols_unwrap_their_response_elements() -> TestResult<()> {
    let query = model::service("example", RuntimeProtocol::AwsQuery, true)?;
    run(&query, &[], bodies::AWS_QUERY_CASES)?;
    let ec2 = model::service("example", RuntimeProtocol::Ec2Query, true)?;
    run(&ec2, &[], bodies::EC2_QUERY_CASES)
}

#[test]
fn rest_xml_roots_follow_the_generated_deserializers() -> TestResult<()> {
    let service = model::service("example", RuntimeProtocol::RestXml, true)?;
    run(&service, &[], bodies::ROOT_CASES)?;
    let s3 = model::service("s3", RuntimeProtocol::RestXml, true)?;
    run(&s3, &[], bodies::S3_ROOT_CASES)?;
    let json = model::service("example", RuntimeProtocol::RestJson1, true)?;
    run(&json, &[], bodies::FOREIGN_CASES)
}

#[test]
fn payload_members_decode_the_document_element() -> TestResult<()> {
    let service = model::service("example", RuntimeProtocol::RestXml, true)?;
    run_payload(&service, &[], bodies::PAYLOAD_CASES)
}

#[test]
fn schema_xml_duplicate_member_names_select_the_first_modeled_member() -> TestResult<()> {
    let mut service = model::service("example", RuntimeProtocol::RestXml, false)?;
    let scalars = service
        .shapes
        .iter_mut()
        .find(|shape| shape.name.as_ref() == "Scalars")
        .ok_or("Scalars absent")?;
    let flag = scalars
        .members
        .iter_mut()
        .find(|member| member.name.as_ref() == "Flag")
        .ok_or("Flag absent")?;
    flag.xml_name = Some("Text".into());
    let mut names = scalars
        .members
        .iter()
        .enumerate()
        .map(|(position, member)| Ok((member.xml_name().to_owned(), u32::try_from(position)?)))
        .collect::<TestResult<Vec<_>>>()?;
    names.sort_unstable();
    scalars.by_xml_name = names
        .into_iter()
        .map(|(_, position)| position)
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let context = DecodeContext::new(&service, MemberExclusions::default());
    let mut report = Report::default();
    report.check(
        "duplicate XML member name",
        &root(
            &context,
            "Everything",
            "<Result><Scalars><Text>word</Text></Scalars></Result>",
        )?,
        "{Scalars={Text=\"word\"}}",
    );
    report.finish()
}

#[test]
fn cloudfront_follows_the_schema_deserializer() -> TestResult<()> {
    let service = model::service("example", RuntimeProtocol::RestXml, false)?;
    run(&service, &[], bodies::SCHEMA_CASES)?;
    run_payload(&service, &[], bodies::SCHEMA_PAYLOAD_CASES)
}

fn services() -> TestResult<Services<'static>> {
    static CATALOG: LazyLock<std::io::Result<Vec<u8>>> = LazyLock::new(|| {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
        )
    });
    let bytes = CATALOG.as_ref().map_err(std::io::Error::to_string)?;
    Ok(Services::new(Catalog::open(bytes)?)?)
}

fn real_context<'a>(
    services: &'a Services<'_>,
    service: &str,
    excluded: &[(&str, &str)],
) -> TestResult<DecodeContext<'a>> {
    let resolved_service = services.get(service)?;
    let mut fields = Vec::new();
    for (shape, member) in excluded {
        let (_, resolved_member) = find_shape(resolved_service, shape)?
            .member_by_name(member)
            .ok_or_else(|| format!("member {member} absent"))?;
        fields.push(resolved_member.field);
    }
    Ok(DecodeContext::new(
        resolved_service,
        MemberExclusions::new(fields)?,
    ))
}

#[test]
fn real_query_response_bodies_decode() -> TestResult<()> {
    let services = services()?;
    let mut report = Report::default();
    for (service, operation, body, expected) in bodies::REAL_CASES {
        let context = real_context(&services, service, &[])?;
        report.check(operation, &root(&context, operation, body)?, expected);
    }
    let excluded = [
        ("DescribeInstancesResult", "NextToken"),
        ("Instance", "Tags"),
    ];
    let context = real_context(&services, "ec2", &excluded)?;
    let expected = bodies::EC2_INSTANCES
        .replace(bodies::EC2_NEXT_TOKEN, "")
        .replace(bodies::EC2_TAGS, "");
    report.check(
        "DescribeInstances with exclusions",
        &root(&context, "DescribeInstances", bodies::EC2_INSTANCES_BODY)?,
        &expected,
    );
    report.finish()
}

#[test]
fn real_cloudfront_payload_decodes() -> TestResult<()> {
    let services = services()?;
    let context = real_context(&services, "cloudfront", &[])?;
    let actual = payload(
        &context,
        "ListDistributionsResult",
        "DistributionList",
        bodies::CLOUDFRONT_BODY,
    )?;
    let mut report = Report::default();
    for fragment in bodies::CLOUDFRONT_FRAGMENTS {
        report.contains("ListDistributions", &actual, fragment);
    }
    if actual.contains("Origins=") {
        return Err("absent nested Origins should not produce a distribution origin".into());
    }
    let empty = payload(&context, "ListDistributionsResult", "DistributionList", "")?;
    report.check("empty payload", &empty, "NONE");
    report.finish()
}

#[test]
fn header_timestamp_lists_use_the_format_of_their_element() -> TestResult<()> {
    for legacy in [true, false] {
        let service = model::service("example", RuntimeProtocol::RestXml, legacy)?;
        let context = DecodeContext::new(&service, MemberExclusions::default());
        let operation = service.operation("Headers").ok_or("Headers absent")?;
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-stamps",
            HeaderValue::from_static("1714557600,1714557601"),
        );
        let response = rest::Response {
            status: 200,
            headers: &headers,
            body: &[],
        };
        let fields = rest::decode_root(&context, operation, &response)?;
        let stamps = [1_714_557_600, 1_714_557_601]
            .into_iter()
            .map(|seconds| Time::new(seconds, 0).map(Value::Time))
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(
            fields.get(&Key::Field(FieldId::new(312)?)),
            Some(&Value::List(stamps)),
            "legacy={legacy}"
        );
    }
    Ok(())
}
