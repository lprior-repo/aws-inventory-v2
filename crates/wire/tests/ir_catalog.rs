#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_core::catalog::Catalog;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_wire::{Binding, Services, ShapeKind, UriSegment};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn ensure(condition: bool, label: &str) -> TestResult<()> {
    if condition {
        Ok(())
    } else {
        Err(format!("check failed: {label}").into())
    }
}

fn same<T: PartialEq + std::fmt::Debug>(left: &T, right: &T, label: &str) -> TestResult<()> {
    if left == right {
        Ok(())
    } else {
        Err(format!("{label}: {left:?} != {right:?}").into())
    }
}

fn catalog() -> TestResult<Catalog<'static>> {
    static BYTES: std::sync::LazyLock<std::io::Result<Vec<u8>>> = std::sync::LazyLock::new(|| {
        std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
        )
    });
    let bytes = BYTES.as_ref().map_err(std::io::Error::to_string)?;
    Ok(Catalog::open(bytes)?)
}

#[test]
fn every_catalog_service_compiles_and_resolves_its_references() -> TestResult<()> {
    let catalog = catalog()?;
    let services = Services::new(catalog)?;
    let mut compiled = 0_usize;
    for service in catalog.services()? {
        let resolved_service = service?;
        let name = resolved_service.name()?;
        let ir = services.get(name)?;
        same(&ir.version.as_ref(), &resolved_service.version()?, name)?;
        same(&ir.sdk_id.as_deref(), &resolved_service.sdk_id()?, name)?;
        same(
            &ir.signing_name.as_deref(),
            &resolved_service.signing_name()?,
            name,
        )?;
        same(
            &ir.endpoint_prefix.as_deref(),
            &resolved_service.endpoint_prefix()?,
            name,
        )?;
        same(
            &ir.aws_query_compatible,
            &resolved_service.aws_query_compatible()?,
            name,
        )?;
        for (raw, current_compiled) in resolved_service.shapes()?.zip(&ir.shapes) {
            let resolved_raw = raw?;
            let wire = resolved_raw.wire()?;
            same(
                &current_compiled.xml_name.as_deref(),
                &wire.xml_name()?,
                name,
            )?;
            same(
                &current_compiled.timestamp_format,
                &wire.timestamp_format()?,
                name,
            )?;
            same(
                &current_compiled.media_type.as_deref(),
                &wire.media_type()?,
                name,
            )?;
            same(&current_compiled.streaming, &wire.streaming()?, name)?;
            same(
                &current_compiled.error.as_ref().map(|e| e.kind),
                &resolved_raw.error()?.map(|e| e.kind),
                name,
            )?;
        }
        for operation in &ir.operations {
            ir.shape(operation.input)?;
            ir.shape(operation.output)?;
            for error in &operation.errors {
                ir.shape(*error)?;
            }
            let input = ir.shape(operation.input)?;
            for segment in &operation.uri.segments {
                if let UriSegment::Label { member, .. } = segment {
                    let resolved_member = input.member(*member).ok_or("label member absent")?;
                    same(&resolved_member.binding, &Binding::Label, name)?;
                }
            }
        }
        for shape in &ir.shapes {
            for member in &shape.members {
                ir.shape(member.target)?;
                let (_, found) = shape.member_by_field(member.field).ok_or("field index")?;
                same(&found.name, &member.name, name)?;
                let (_, resolved_found) = shape.member_by_name(&member.name).ok_or("name index")?;
                same(&resolved_found.field, &member.field, name)?;
                let (_, xml) = shape
                    .member_by_xml_name(member.xml_name())
                    .ok_or("XML index")?;
                let (_, json) = shape
                    .member_by_json_name(member.json_name())
                    .ok_or("JSON index")?;
                same(&xml.xml_name(), &member.xml_name(), name)?;
                same(&json.json_name(), &member.json_name(), name)?;
                ensure(
                    xml.field <= member.field && json.field <= member.field,
                    "first matching member",
                )?;
            }
            match &shape.kind {
                ShapeKind::List(list) => {
                    ir.shape(list.element.target)?;
                }
                ShapeKind::Map(map) => {
                    ir.shape(map.key.target)?;
                    ir.shape(map.value.target)?;
                }
                _ => {}
            }
        }
        compiled = compiled.checked_add(1).ok_or("count overflow")?;
    }
    same(&compiled, &services.len(), "compiled services")?;
    ensure(compiled > 300, "catalog holds too few services")?;
    Ok(())
}

#[test]
fn protocol_selection_and_operation_shape_follow_the_runtime_catalog() -> TestResult<()> {
    let services = Services::new(catalog()?)?;
    let expected = [
        ("cloudwatch", RuntimeProtocol::RpcV2Cbor),
        ("dynamodb", RuntimeProtocol::AwsJson10),
        ("ecs", RuntimeProtocol::AwsJson11),
        ("iam", RuntimeProtocol::AwsQuery),
        ("ec2", RuntimeProtocol::Ec2Query),
        ("lambda", RuntimeProtocol::RestJson1),
        ("s3", RuntimeProtocol::RestXml),
    ];
    for (service, protocol) in expected {
        same(&services.get(service)?.protocol, &protocol, service)?;
    }
    let lambda = services.get("lambda")?;
    let operation = lambda
        .operation("GetFunction")
        .ok_or("GetFunction absent")?;
    same(&operation.method, &http::Method::GET, "method")?;
    same(&operation.success_code, &200, "success code")?;
    let input = lambda.shape(operation.input)?;
    let rendered = operation
        .uri
        .segments
        .iter()
        .map(|segment| match segment {
            UriSegment::Literal(text) => Ok(text.to_string()),
            UriSegment::Label { member, greedy } => input
                .member(*member)
                .map(|item_member| {
                    format!("<{}{}>", item_member.name, if *greedy { "+" } else { "" })
                })
                .ok_or("label member absent"),
        })
        .collect::<Result<String, _>>()?;
    same(
        &rendered.as_str(),
        &"/2015-03-31/functions/<FunctionName>",
        "uri",
    )?;
    let (_, qualifier) = input
        .member_by_name("Qualifier")
        .ok_or("Qualifier absent")?;
    same(
        &qualifier.binding,
        &Binding::Query("Qualifier".into()),
        "Qualifier",
    )?;
    let dynamodb = services.get("dynamodb")?;
    same(
        &dynamodb.target_prefix.as_ref(),
        &"DynamoDB_20120810",
        "target prefix",
    )?;
    ensure(
        services.get("absent-service").is_err(),
        "absent service resolved",
    )?;
    Ok(())
}

#[test]
fn serde_dialect_table_names_catalog_services() -> TestResult<()> {
    let services = Services::new(catalog()?)?;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/serde-dialects.tsv");
    let table = std::fs::read_to_string(path)?;
    let mut rows = 0_usize;
    for line in table.lines() {
        let (service, dialect) = line.split_once('\t').ok_or("dialect row without a tab")?;
        ensure(matches!(dialect, "legacy" | "schema"), line)?;
        ensure(services.contains(service), service)?;
        same(
            &services.get(service)?.legacy,
            &(dialect == "legacy"),
            service,
        )?;
        rows = rows.checked_add(1).ok_or("count overflow")?;
    }
    ensure(rows > 300, "dialect table holds too few services")?;
    ensure(services.get("s3")?.legacy, "s3")?;
    ensure(!services.get("lambda")?.legacy, "lambda")?;
    ensure(!services.get("cloudfront")?.legacy, "cloudfront")?;
    Ok(())
}
