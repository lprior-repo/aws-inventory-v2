use super::*;
use std::io::Write as _;

const REL: [CatalogKey; 3] = [
    CatalogKey::Element,
    CatalogKey::MapKey,
    CatalogKey::MapValue,
];
const WIRE: [CatalogKey; 3] = [
    CatalogKey::ElementWire,
    CatalogKey::MapKeyWire,
    CatalogKey::MapValueWire,
];
const BAD: [CatalogKey; 3] = [
    CatalogKey::JsonName,
    CatalogKey::MemberXmlName,
    CatalogKey::TimestampFormat,
];

struct RelationCase {
    kind_tag: &'static str,
    kind_code: i64,
    relations: [i32; 3],
    bads: i32,
}

struct Registry<'a> {
    names: &'a [u8],
    offsets: &'a [u8],
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn relation_receipt(case: &RelationCase, registry: &Registry<'_>, count: &mut usize) -> TestResult {
    let mut shape = map([
        (CatalogKey::Name, Value::Text("BoundedShape".into())),
        (CatalogKey::Kind, Value::Int(case.kind_code)),
    ])?;
    for (key, link) in REL.into_iter().zip(case.relations) {
        let field = match link {
            0 => continue,
            1 => Value::Int(-1),
            2 => Value::Bool(true),
            _ => Value::Int(1),
        };
        set(&mut shape, key, field)?;
    }
    for ((wire, field), bit) in WIRE.into_iter().zip(BAD).zip([1, 2, 4]) {
        if case.bads & bit != 0 {
            set(&mut shape, wire, map([(field, Value::Bool(true))])?)?;
        }
    }
    let record = Record::encode(&service_with_shapes(vec![shape])?)?;
    let indexed = Service::open(record.as_bytes(), registry.names, registry.offsets)
        .map_err(|e| e.to_string());
    let scanned = Service::open_scanned(record.as_bytes(), registry.names, registry.offsets)
        .map_err(|e| e.to_string());
    assert_eq!(indexed.as_ref().map(|_| ()), scanned.as_ref().map(|_| ()));
    let result = match indexed.as_ref().map_err(String::as_str) {
        Ok(_) => "ok",
        Err("invalid catalog reference or code") => "ref",
        Err("invalid catalog field Element") => "element",
        Err("invalid catalog field MapKey") => "key",
        Err("invalid catalog field MapValue") => "value",
        Err("invalid catalog field JsonName") => "wireelement",
        Err("invalid catalog field MemberXmlName") => "wirekey",
        Err("invalid catalog field TimestampFormat") => "wirevalue",
        Err(other) => return Err(format!("unmapped error: {other}").into()),
    };
    let [a, b, c] = case.relations;
    emit(format_args!(
        "REL|{}|{a}|{b}|{c}|{}|{result}",
        case.kind_tag, case.bads
    ));
    *count += 1;
    Ok(())
}

fn relation_bad_cases(
    case: &RelationCase,
    registry: &Registry<'_>,
    count: &mut usize,
) -> TestResult {
    for bads in 0..8 {
        relation_receipt(
            &RelationCase {
                bads,
                kind_tag: case.kind_tag,
                kind_code: case.kind_code,
                relations: case.relations,
            },
            registry,
            count,
        )?;
    }
    Ok(())
}

struct LinkCase {
    kind_tag: &'static str,
    kind_code: i64,
    a: i32,
    b: i32,
}

fn relation_link_pair(case: LinkCase, registry: &Registry<'_>, count: &mut usize) -> TestResult {
    for c in 0..4 {
        relation_bad_cases(
            &RelationCase {
                kind_tag: case.kind_tag,
                kind_code: case.kind_code,
                relations: [case.a, case.b, c],
                bads: 0,
            },
            registry,
            count,
        )?;
    }
    Ok(())
}

fn relation_link_cases(
    kind_tag: &'static str,
    kind_code: i64,
    registry: &Registry<'_>,
    count: &mut usize,
) -> TestResult {
    for a in 0..4 {
        for b in 0..4 {
            relation_link_pair(
                LinkCase {
                    kind_tag,
                    kind_code,
                    a,
                    b,
                },
                registry,
                count,
            )?;
        }
    }
    Ok(())
}

#[test]
fn exact_shape_relation_receipts() -> TestResult {
    let (names, offsets) = registry()?;
    let registry = Registry {
        names: &names,
        offsets: &offsets,
    };
    let mut count = 0;
    for (kind_tag, kind_code) in [("list", 16), ("map", 17), ("other", 14)] {
        relation_link_cases(kind_tag, kind_code, &registry, &mut count)?;
    }
    assert_eq!(count, 1536);
    Ok(())
}
