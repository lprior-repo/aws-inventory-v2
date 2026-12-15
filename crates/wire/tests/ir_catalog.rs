use inventory_core::catalog::Catalog;
use inventory_core::catalog::runtime::RuntimeProtocol;
use inventory_wire::{Binding, Services, ShapeKind, UriSegment};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn catalog() -> TestResult<Catalog<'static>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    let bytes: &'static [u8] = Box::leak(std::fs::read(path)?.into_boxed_slice());
    Ok(Catalog::open(bytes)?)
}

#[test]
fn every_catalog_service_compiles_and_resolves_its_references() -> TestResult<()> {
    let catalog = catalog()?;
    let services = Services::new(catalog)?;
    let mut compiled = 0_usize;
    for service in catalog.services()? {
        let name = service?.name()?;
        let ir = services.get(name)?;
        for operation in &ir.operations {
            ir.shape(operation.input)?;
            ir.shape(operation.output)?;
            for error in &operation.errors {
                ir.shape(*error)?;
            }
            let input = ir.shape(operation.input)?;
            for segment in &operation.uri.segments {
                if let UriSegment::Label { member, .. } = segment {
                    let member = input.member(*member).ok_or("label member absent")?;
                    assert_eq!(member.binding, Binding::Label, "{name}.{}", operation.name);
                }
            }
        }
        for shape in &ir.shapes {
            for member in &shape.members {
                ir.shape(member.target)?;
                let (_, found) = shape.member_by_field(member.field).ok_or("field index")?;
                assert_eq!(found.name, member.name);
                let (_, found) = shape.member_by_name(&member.name).ok_or("name index")?;
                assert_eq!(found.field, member.field);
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
    assert_eq!(compiled, services.len());
    assert!(compiled > 300, "catalog holds {compiled} services");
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
        assert_eq!(services.get(service)?.protocol, protocol, "{service}");
    }
    let lambda = services.get("lambda")?;
    let operation = lambda.operation("GetFunction").ok_or("GetFunction absent")?;
    assert_eq!(operation.method, http::Method::GET);
    assert_eq!(operation.success_code, 200);
    let input = lambda.shape(operation.input)?;
    let rendered = operation
        .uri
        .segments
        .iter()
        .map(|segment| match segment {
            UriSegment::Literal(text) => Ok(text.to_string()),
            UriSegment::Label { member, greedy } => input
                .member(*member)
                .map(|member| format!("<{}{}>", member.name, if *greedy { "+" } else { "" }))
                .ok_or("label member absent"),
        })
        .collect::<Result<String, _>>()?;
    assert_eq!(rendered, "/2015-03-31/functions/<FunctionName>");
    let (_, qualifier) = input.member_by_name("Qualifier").ok_or("Qualifier absent")?;
    assert_eq!(qualifier.binding, Binding::Query("Qualifier".into()));
    let dynamodb = services.get("dynamodb")?;
    assert_eq!(dynamodb.target_prefix.as_ref(), "DynamoDB_20120810");
    assert!(services.get("absent-service").is_err());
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
        assert!(matches!(dialect, "legacy" | "schema"), "{line}");
        assert!(services.contains(service), "{service}");
        assert_eq!(services.get(service)?.legacy, dialect == "legacy", "{service}");
        rows = rows.checked_add(1).ok_or("count overflow")?;
    }
    assert!(rows > 300, "dialect table holds {rows} services");
    assert!(services.get("s3")?.legacy);
    assert!(!services.get("lambda")?.legacy);
    assert!(!services.get("cloudfront")?.legacy);
    Ok(())
}
