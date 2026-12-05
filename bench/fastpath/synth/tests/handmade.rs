//! Hand-written models for the constructs the real table does not reach: flattened XML lists
//! and maps, header and status bindings, `jsonName`, intEnum, XML payload roots, no-output
//! operations, and operations the synthesizer must refuse.

use serde_json::{Value, json};
use synth::{Expected, Model, SynthParams, expected_rows, expected_token, respond};

/// awsQuery and XML documents use the endpoint prefix and the service version for their namespace.
const NS: &str = "https://svc.amazonaws.com/doc/2020-01-01/";

fn model_for(protocol: &str, shapes: Value) -> Model {
    let mut all = shapes.as_object().cloned().unwrap_or_default();
    all.insert(
        "test#Svc".into(),
        json!({
            "type": "service",
            "version": "2020-01-01",
            "operations": [],
            "traits": {
                protocol: {},
                "aws.api#service": {"sdkId": "Svc", "endpointPrefix": "svc"},
                "aws.auth#sigv4": {"name": "svc"},
                "smithy.api#xmlNamespace": {"uri": NS}
            }
        }),
    );
    Model::from_root(&json!({"smithy": "2.0", "shapes": all})).expect("hand-written model loads")
}

const ATTR_MAP: &str = "test#AttrMap";

/// awsQuery service: a paginated op with a flattened list and a flattened map, a plain map,
/// an op without output, and an op with an XML attribute.
fn query_model() -> Model {
    model_for(
        "aws.protocols#awsQuery",
        json!({
            "test#GetThings": {
                "type": "operation",
                "output": {"target": "test#GetThingsResult"},
                "traits": {"smithy.api#paginated": {"inputToken": "Marker", "outputToken": "Next", "items": "Urls"}}
            },
            "test#GetThingsResult": {
                "type": "structure",
                "members": {
                    "Urls": {"target": "test#UrlList", "traits": {"smithy.api#xmlFlattened": {}, "smithy.api#xmlName": "Url"}},
                    "Attrs": {"target": ATTR_MAP},
                    "Flat": {"target": ATTR_MAP, "traits": {"smithy.api#xmlFlattened": {}, "smithy.api#xmlName": "Flat"}},
                    "Stamp": {"target": "smithy.api#Timestamp", "traits": {"smithy.api#required": {}}},
                    "Next": {"target": "smithy.api#String"}
                }
            },
            "test#UrlList": {"type": "list", "member": {"target": "smithy.api#String"}},
            ATTR_MAP: {
                "type": "map",
                "key": {"target": "smithy.api#String"},
                "value": {"target": "smithy.api#String"}
            },
            "test#Ping": {"type": "operation"},
            "test#Attr": {
                "type": "operation",
                "output": {"target": "test#AttrOutput"}
            },
            "test#AttrOutput": {
                "type": "structure",
                "members": {"Id": {"target": "smithy.api#String", "traits": {"smithy.api#xmlAttribute": {}}}}
            }
        }),
    )
}

/// restJson1 service whose output binds members to headers and status, and renames one.
fn rest_json_model() -> Model {
    model_for(
        "aws.protocols#restJson1",
        json!({
            "test#Probe": {
                "type": "operation",
                "output": {"target": "test#ProbeOutput"},
                "traits": {"smithy.api#http": {"method": "GET", "uri": "/probe/{Id}", "code": 200}}
            },
            "test#ProbeOutput": {
                "type": "structure",
                "members": {
                    "Etag": {"target": "smithy.api#String", "traits": {"smithy.api#httpHeader": "ETag", "smithy.api#required": {}}},
                    "Modified": {"target": "smithy.api#Timestamp", "traits": {"smithy.api#httpHeader": "Last-Modified", "smithy.api#timestampFormat": "date-time", "smithy.api#required": {}}},
                    "Code": {"target": "smithy.api#Integer", "traits": {"smithy.api#httpResponseCode": {}, "smithy.api#required": {}}},
                    "Level": {"target": "test#Level", "traits": {"smithy.api#required": {}}},
                    "Name": {"target": "smithy.api#String", "traits": {"smithy.api#jsonName": "display_name", "smithy.api#required": {}}},
                    "Extra": {"target": "test#Extra", "traits": {"smithy.api#httpPrefixHeaders": "X-Extra-"}}
                }
            },
            "test#Level": {
                "type": "intEnum",
                "members": {
                    "LOW": {"target": "smithy.api#Unit", "traits": {"smithy.api#enumValue": 1}},
                    "HIGH": {"target": "smithy.api#Unit", "traits": {"smithy.api#enumValue": 2}}
                }
            },
            "test#Extra": {"type": "map", "key": {"target": "smithy.api#String"}, "value": {"target": "smithy.api#String"}}
        }),
    )
}

/// restXml service: payload roots, a raw payload, and an op without output.
fn rest_xml_model() -> Model {
    model_for(
        "aws.protocols#restXml",
        json!({
            "test#Export": {
                "type": "operation",
                "output": {"target": "test#ExportOutput"},
                "traits": {"smithy.api#http": {"method": "GET", "uri": "/export", "code": 200}}
            },
            "test#ExportOutput": {
                "type": "structure",
                "members": {"Report": {"target": "test#ReportDoc", "traits": {"smithy.api#httpPayload": {}}}}
            },
            "test#ExportNamed": {
                "type": "operation",
                "output": {"target": "test#NamedOutput"}
            },
            "test#NamedOutput": {
                "type": "structure",
                "members": {"Report": {"target": "test#ReportDoc", "traits": {"smithy.api#httpPayload": {}, "smithy.api#xmlName": "Doc"}}}
            },
            "test#ReportDoc": {
                "type": "structure",
                "traits": {"smithy.api#xmlName": "ReportDocument"},
                "members": {
                    "Title": {"target": "smithy.api#String", "traits": {"smithy.api#required": {}}},
                    "Rows": {"target": "test#RowList"}
                }
            },
            "test#RowList": {"type": "list", "member": {"target": "smithy.api#String", "traits": {"smithy.api#xmlName": "Row"}}},
            "test#Raw": {
                "type": "operation",
                "output": {"target": "test#RawOutput"}
            },
            "test#RawOutput": {
                "type": "structure",
                "members": {"Data": {"target": "smithy.api#Blob", "traits": {"smithy.api#httpPayload": {}}}}
            },
            "test#Ping": {"type": "operation"}
        }),
    )
}

fn text(row: &[(String, Expected)], column: &str) -> Option<String> {
    row.iter()
        .find(|(c, _)| c == column)
        .and_then(|(_, v)| match v {
            Expected::Text(s) => Some(s.clone()),
            _ => None,
        })
}

fn column<'a>(row: &'a [(String, Expected)], name: &str) -> &'a Expected {
    &row.iter()
        .find(|(c, _)| c == name)
        .expect("column present")
        .1
}

fn xml_texts(body: &[u8], element: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(std::str::from_utf8(body).unwrap()).unwrap();
    doc.descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == element)
        .map(|n| n.text().unwrap_or("").to_owned())
        .collect()
}

fn params(items: usize, seed: u64, items_path_override: Option<&str>) -> SynthParams<'_> {
    SynthParams {
        items,
        page: 0,
        pages: 2,
        seed,
        items_path_override,
    }
}

#[test]
fn flattened_list_and_map_round_trip() {
    let model = query_model();
    let mut saw_entries = 0;
    for seed in 1..=5 {
        let resp = respond(&model, "GetThings", &params(17, seed, None)).unwrap();
        let body = String::from_utf8(resp.body.clone()).unwrap();
        assert!(
            body.starts_with(&format!(
                "<GetThingsResponse xmlns=\"{NS}\"><GetThingsResult>"
            )),
            "{body}"
        );
        // Flattened: each item is a direct <Url> child, with no <Urls> wrapper.
        assert!(!body.contains("<Urls>"), "{body}");
        let rows = expected_rows(&model, "GetThings", &resp, None).unwrap();
        let got: Vec<String> = rows
            .iter()
            .map(|r| text(r, "value").expect("scalar item"))
            .collect();
        assert_eq!(got, xml_texts(&resp.body, "Url"), "seed {seed}");
        assert_eq!(
            expected_token(&model, "GetThings", &resp).unwrap(),
            resp.next_token
        );
        if body.contains("<entry>") {
            saw_entries += 1;
            assert!(body.contains("<Attrs><entry><key>"), "{body}");
        }
    }
    assert!(saw_entries > 0, "no seed produced map entries");
}

#[test]
fn flattened_map_entries_are_read_back_per_element() {
    let model = query_model();
    let mut checked = 0;
    for seed in 1..=20 {
        let resp = respond(&model, "GetThings", &params(0, seed, Some(""))).unwrap();
        let body = String::from_utf8(resp.body.clone()).unwrap();
        let flat_elements = body.matches("<Flat><key>").count();
        let rows = expected_rows(&model, "GetThings", &resp, Some("")).unwrap();
        match column(&rows[0], "flat") {
            Expected::Json(Value::Object(entries)) => {
                assert_eq!(entries.len(), flat_elements, "seed {seed}: {body}");
                if !entries.is_empty() {
                    checked += 1;
                }
            }
            Expected::Null => assert_eq!(flat_elements, 0),
            other => panic!("flat column: {other:?}"),
        }
    }
    assert!(checked > 0, "no seed in 1..=20 produced flattened entries");
}

#[test]
fn header_status_intenum_and_json_name_bindings() {
    let model = rest_json_model();
    for seed in 1..=5 {
        let resp = respond(&model, "Probe", &params(0, seed, Some(""))).unwrap();
        let header = |name: &str| {
            resp.headers
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        };
        let etag = header("ETag").expect("ETag header");
        let modified = header("Last-Modified").expect("Last-Modified header");
        assert!(
            modified.ends_with('Z') && modified.contains('T'),
            "date-time header: {modified}"
        );
        assert!((100..=599).contains(&resp.status), "status {}", resp.status);
        for (_, value) in &resp.headers {
            assert!(
                value.bytes().all(|b| (0x20..=0x7e).contains(&b)),
                "non-ASCII header value {value:?}"
            );
        }
        let body: Value = serde_json::from_slice(&resp.body).unwrap();
        assert!(
            body.get("display_name").is_some(),
            "jsonName not used: {body}"
        );
        assert!(
            body.get("Name").is_none() && body.get("Etag").is_none() && body.get("Code").is_none()
        );

        let rows = expected_rows(&model, "Probe", &resp, Some("")).unwrap();
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(text(row, "etag"), Some(etag));
        assert_eq!(column(row, "code"), &Expected::Int(i64::from(resp.status)));
        assert!(matches!(
            column(row, "modified"),
            Expected::TimestampMicrosUnix(_)
        ));
        assert!(
            matches!(column(row, "level"), Expected::Int(1 | 2)),
            "intEnum value {:?}",
            column(row, "level")
        );
        assert!(text(row, "name").is_some());
    }
}

#[test]
fn xml_payload_root_follows_the_smithy_rule() {
    let model = rest_xml_model();
    // Target shape xmlName is the root when the member has none.
    let resp = respond(&model, "Export", &params(3, 4, Some(""))).unwrap();
    let body = String::from_utf8(resp.body.clone()).unwrap();
    assert!(
        body.contains(&format!("<ReportDocument xmlns=\"{NS}\">")),
        "{body}"
    );
    assert!(!body.contains("<Report>"), "{body}");
    let rows = expected_rows(&model, "Export", &resp, Some("")).unwrap();
    assert_eq!(
        text(&rows[0], "title"),
        xml_texts(&resp.body, "Title").first().cloned()
    );
    match column(&rows[0], "rows") {
        Expected::Json(Value::Array(items)) => {
            let got: Vec<String> = items
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            assert_eq!(got, xml_texts(&resp.body, "Row"));
        }
        other => panic!("rows column: {other:?}"),
    }
    // The member's xmlName wins over the target's.
    let named = respond(&model, "ExportNamed", &params(0, 4, Some(""))).unwrap();
    let named_body = String::from_utf8(named.body).unwrap();
    assert!(
        named_body.contains(&format!("<Doc xmlns=\"{NS}\">")),
        "{named_body}"
    );
}

#[test]
fn no_output_operations_send_the_protocol_empty_form() {
    let query = query_model();
    let resp = respond(&query, "Ping", &params(0, 1, None)).unwrap();
    let body = String::from_utf8(resp.body.clone()).unwrap();
    assert!(
        body.starts_with("<PingResponse") && !body.contains("PingResult"),
        "{body}"
    );
    assert_eq!(
        expected_rows(&query, "Ping", &resp, None).unwrap(),
        vec![Vec::new()]
    );

    let rest = rest_xml_model();
    let resp = respond(&rest, "Ping", &params(0, 1, None)).unwrap();
    assert!(
        resp.body.is_empty(),
        "restXml with no output has an empty body"
    );
    assert_eq!(
        expected_rows(&rest, "Ping", &resp, None).unwrap(),
        vec![Vec::new()]
    );
}

#[test]
fn unsupported_constructs_fail_instead_of_guessing() {
    let rest = rest_xml_model();
    let raw = respond(&rest, "Raw", &params(0, 1, Some("")));
    assert!(
        matches!(raw, Err(synth::Error::Unsupported(_))),
        "raw payload: {raw:?}"
    );

    let query = query_model();
    let attr = respond(&query, "Attr", &params(0, 1, Some("")));
    assert!(
        matches!(attr, Err(synth::Error::Unsupported(_))),
        "xmlAttribute: {attr:?}"
    );
    let resp = synth::Response {
        status: 200,
        headers: Vec::new(),
        body: b"<AttrResponse/>".to_vec(),
        next_token: None,
    };
    assert!(matches!(
        expected_rows(&query, "Attr", &resp, Some("")),
        Err(synth::Error::Unsupported(_))
    ));
}

#[test]
fn respond_enforces_item_and_page_caps() {
    let model = query_model();
    let too_many_items = SynthParams {
        items: 100_001,
        page: 0,
        pages: 1,
        seed: 1,
        items_path_override: None,
    };
    assert!(respond(&model, "GetThings", &too_many_items).is_err());
    let too_many_pages = SynthParams {
        items: 1,
        page: 0,
        pages: 10_001,
        seed: 1,
        items_path_override: None,
    };
    assert!(respond(&model, "GetThings", &too_many_pages).is_err());
    let bad_page = SynthParams {
        items: 1,
        page: 2,
        pages: 2,
        seed: 1,
        items_path_override: None,
    };
    assert!(respond(&model, "GetThings", &bad_page).is_err());
}

#[test]
fn oracle_rejects_a_map_entry_without_a_value() {
    let model = query_model();
    let body = "<GetThingsResponse><GetThingsResult><Attrs><entry><key>a</key></entry></Attrs>\
                <Stamp>2021-01-01T00:00:00Z</Stamp></GetThingsResult></GetThingsResponse>";
    let resp = synth::Response {
        status: 200,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
        next_token: None,
    };
    assert!(matches!(
        expected_rows(&model, "GetThings", &resp, Some("")),
        Err(synth::Error::Wire(_))
    ));
}

/// awsQuery service whose paginated items are things with an identifier member.
fn thing_model() -> Model {
    model_for(
        "aws.protocols#awsQuery",
        json!({
            "test#ListThings": {
                "type": "operation",
                "output": {"target": "test#ListThingsResult"},
                "traits": {"smithy.api#paginated": {"inputToken": "Marker", "outputToken": "Next", "items": "Things"}}
            },
            "test#ListThingsResult": {
                "type": "structure",
                "members": {"Things": {"target": "test#ThingList"}, "Next": {"target": "smithy.api#String"}}
            },
            "test#ThingList": {"type": "list", "member": {"target": "test#Thing"}},
            "test#Thing": {
                "type": "structure",
                "members": {"ThingId": {"target": "smithy.api#String"}, "Name": {"target": "smithy.api#String"}}
            }
        }),
    )
}

#[test]
fn item_ids_replace_the_identifier_of_each_item_and_nothing_else() {
    let model = thing_model();
    let ids = vec![
        "vol-0a1".to_owned(),
        "vol-1b2".to_owned(),
        "vol-0c3&x".to_owned(),
    ];
    let resp = synth::respond_with_ids(&model, "ListThings", &params(3, 7, None), "ThingId", &ids)
        .expect("responds");
    let body = String::from_utf8(resp.body).expect("utf-8");
    for id in ["vol-0a1", "vol-1b2", "vol-0c3&amp;x"] {
        assert_eq!(
            body.matches(&format!("<ThingId>{id}</ThingId>")).count(),
            1,
            "{id} in {body}"
        );
    }
    assert_eq!(body.matches("<ThingId>").count(), 3, "{body}");
    assert!(
        resp.next_token.is_some(),
        "a token still follows while pages remain"
    );
}

#[test]
fn item_ids_must_match_the_item_count() {
    let model = thing_model();
    let ids = vec!["vol-0a1".to_owned()];
    assert!(
        synth::respond_with_ids(&model, "ListThings", &params(3, 7, None), "ThingId", &ids)
            .is_err()
    );
}
