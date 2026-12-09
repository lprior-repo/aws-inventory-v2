use super::*;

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

#[test]
fn exact_shape_relation_receipts() -> TestResult {
    let (names, offsets) = registry()?;
    let mut count = 0;
    for (kind_tag, kind_code) in [("list", 16), ("map", 17), ("other", 14)] {
        for relations in
            (0..4).flat_map(|a| (0..4).flat_map(move |b| (0..4).map(move |c| [a, b, c])))
        {
            for bads in 0..8 {
                let mut shape = map([
                    (CatalogKey::Name, Value::Text("BoundedShape".into())),
                    (CatalogKey::Kind, Value::Int(kind_code)),
                ])?;
                for (key, link) in REL.into_iter().zip(relations) {
                    let field = match link {
                        0 => continue,
                        1 => Value::Int(-1),
                        2 => Value::Bool(true),
                        _ => Value::Int(1),
                    };
                    set(&mut shape, key, field)?;
                }
                for ((wire, field), bit) in WIRE.into_iter().zip(BAD).zip([1, 2, 4]) {
                    if bads & bit != 0 {
                        set(&mut shape, wire, map([(field, Value::Bool(true))])?)?;
                    }
                }
                let record = Record::encode(&service_with_shapes(vec![shape])?)?;
                let indexed =
                    Service::open(record.as_bytes(), &names, &offsets).map_err(|e| e.to_string());
                let scanned = Service::open_scanned(record.as_bytes(), &names, &offsets)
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
                let [a, b, c] = relations;
                println!("REL|{kind_tag}|{a}|{b}|{c}|{bads}|{result}");
                count += 1;
            }
        }
    }
    assert_eq!(count, 1536);
    Ok(())
}
