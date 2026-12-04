//! Hand-written models for the constructs the real table does not reach: flattened XML lists,
//! map entries, header and status bindings, `jsonName`, and XML payload roots.

use serde_json::{Value, json};
use synth::{Expected, Model, SynthParams, expected_rows, expected_token, respond};

/// awsQuery documents use the endpoint prefix and the service version for their namespace.
const NS_QUERY: &str = "https://svc.amazonaws.com/doc/2020-01-01/";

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
                "smithy.api#xmlNamespace": {"uri": NS_QUERY}
            }
        }),
    );
    Model::from_root(&json!({"smithy": "2.0", "shapes": all})).expect("hand-written model loads")
}

/// awsQuery service with a paginated op whose items are a flattened list of strings.
fn query_model() -> Model {
    model_for(
        "aws.protocols#awsQuery",
        json!({
            "test#GetThings": {
                "type": "operation",
                "output": {"target": "test#GetThingsResult"},
                "traits": {
                    "smithy.api#paginated": {"inputToken": "Marker", "outputToken": "Next", "items": "Urls"}
                }
            },
            "test#GetThingsResult": {
                "type": "structure",
                "members": {
                    "Urls": {"target": "test#UrlList", "traits": {"smithy.api#xmlFlattened": {}, "smithy.api#xmlName": "Url"}},
                    "Attrs": {"target": "test#AttrMap"},
                    "Stamp": {"target": "smithy.api#Timestamp", "traits": {"smithy.api#required": {}}},
                    "Next": {"target": "smithy.api#String"}
                }
            },
            "test#UrlList": {"type": "list", "member": {"target": "smithy.api#String"}},
            "test#AttrMap": {
                "type": "map",
                "key": {"target": "smithy.api#String"},
                "value": {"target": "smithy.api#String"}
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
                    "Modified": {"target": "smithy.api#Timestamp", "traits": {"smithy.api#httpHeader": "Last-Modified", "smithy.api#required": {}}},
                    "Code": {"target": "smithy.api#Integer", "traits": {"smithy.api#httpResponseCode": {}, "smithy.api#required": {}}},
                    "Name": {"target": "smithy.api#String", "traits": {"smithy.api#jsonName": "display_name", "smithy.api#required": {}}}
                }
            }
        }),
    )
}

/// restXml service whose output is a payload structure with a list.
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
                "members": {
                    "Report": {"target": "test#ReportDoc", "traits": {"smithy.api#httpPayload": {}}}
                }
            },
            "test#ReportDoc": {
                "type": "structure",
                "traits": {"smithy.api#xmlName": "ReportDoc"},
                "members": {
                    "Title": {"target": "smithy.api#String", "traits": {"smithy.api#required": {}}},
                    "Rows": {"target": "test#RowList"}
                }
            },
            "test#RowList": {"type": "list", "member": {"target": "smithy.api#String", "traits": {"smithy.api#xmlName": "Row"}}}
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

fn xml_texts(body: &[u8], element: &str) -> Vec<String> {
    let doc = roxmltree::Document::parse(std::str::from_utf8(body).unwrap()).unwrap();
    doc.descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == element)
        .map(|n| n.text().unwrap_or("").to_owned())
        .collect()
}

#[test]
fn flattened_list_and_map_round_trip() {
    let model = query_model();
    let mut saw_entries = 0;
    for seed in 1..=5 {
        let p = SynthParams {
            items: 17,
            page: 0,
            pages: 2,
            seed,
            items_path_override: None,
        };
        let resp = respond(&model, "GetThings", &p).unwrap();
        let body = String::from_utf8(resp.body.clone()).unwrap();
        assert!(body.starts_with("<GetThingsResponse xmlns=\"https://svc.amazonaws.com/doc/2020-01-01/\"><GetThingsResult>"), "{body}");
        // Flattened: each item is a direct <Url> child, with no <Urls> wrapper.
        assert!(!body.contains("<Urls>"), "{body}");
        let urls = xml_texts(&resp.body, "Url");
        let rows = expected_rows(&model, "GetThings", &resp, None).unwrap();
        assert_eq!(rows.len(), 17);
        let got: Vec<String> = rows
            .iter()
            .map(|r| text(r, "value").expect("scalar item"))
            .collect();
        assert_eq!(got, urls, "seed {seed}");
        // Map entries are optional in count (0..=2 here), so only check their shape when present.
        if body.contains("<entry>") {
            assert!(
                body.contains("<Attrs><entry><key>"),
                "map entries not under Attrs: {body}"
            );
            saw_entries += 1;
        }
        assert_eq!(
            expected_token(&model, "GetThings", &resp)
                .unwrap()
                .as_deref(),
            resp.next_token.as_deref()
        );
    }
    assert!(saw_entries > 0, "no seed produced map entries");
}

#[test]
fn header_status_and_json_name_bindings() {
    let model = rest_json_model();
    for seed in 1..=5 {
        let p = SynthParams {
            items: 0,
            page: 0,
            pages: 1,
            seed,
            items_path_override: Some(""),
        };
        let resp = respond(&model, "Probe", &p).unwrap();
        let header = |name: &str| {
            resp.headers
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        };
        let etag = header("ETag").expect("ETag header");
        let modified = header("Last-Modified").expect("Last-Modified header");
        assert!(modified.ends_with(" GMT"), "{modified}");
        assert!((100..=599).contains(&resp.status), "status {}", resp.status);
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
        assert_eq!(
            row.iter()
                .find(|(c, _)| c == "code")
                .map(|(_, v)| v.clone()),
            Some(Expected::Int(i64::from(resp.status)))
        );
        assert!(matches!(
            row.iter().find(|(c, _)| c == "modified").map(|(_, v)| v),
            Some(Expected::TimestampMicrosUnix(_))
        ));
        assert!(text(row, "name").is_some());
    }
}

#[test]
fn xml_payload_is_the_root_element() {
    let model = rest_xml_model();
    let p = SynthParams {
        items: 3,
        page: 0,
        pages: 1,
        seed: 4,
        items_path_override: Some(""),
    };
    let resp = respond(&model, "Export", &p).unwrap();
    let body = String::from_utf8(resp.body.clone()).unwrap();
    assert!(
        body.contains(&format!("<ReportDoc xmlns=\"{NS_QUERY}\">")),
        "{body}"
    );
    assert!(!body.contains("<Report>"), "{body}");
    let rows = expected_rows(&model, "Export", &resp, Some("")).unwrap();
    assert_eq!(
        text(&rows[0], "title"),
        xml_texts(&resp.body, "Title").first().cloned()
    );
    let row_values = xml_texts(&resp.body, "Row");
    match rows[0].iter().find(|(c, _)| c == "rows").map(|(_, v)| v) {
        Some(Expected::Json(Value::Array(items))) => {
            let got: Vec<String> = items
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            assert_eq!(got, row_values);
        }
        other => panic!("rows column: {other:?}"),
    }
}
