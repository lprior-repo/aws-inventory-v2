use super::*;
use inventory_assessment::query::library::inventory_snapshot_schema;
use proptest::prelude::*;
use serde_json::json;

#[test]
fn string_arg_returns_owned_strings_only() {
    let args = json!({
        "present": "value",
        "empty": "",
        "null": null,
        "number": 42,
        "flag": true,
        "nested": {"a": "b"},
    });
    assert_eq!(string_arg(&args, "present"), Some("value".to_owned()));
    assert_eq!(string_arg(&args, "empty"), Some(String::new()));
    assert_eq!(string_arg(&args, "null"), None);
    assert_eq!(string_arg(&args, "number"), None);
    assert_eq!(string_arg(&args, "flag"), None);
    assert_eq!(string_arg(&args, "nested"), None);
    assert_eq!(string_arg(&args, "missing"), None);
    assert_eq!(string_arg(&json!(["a"]), "0"), None);
}

#[test]
fn has_as_of_ms_detects_presence_even_when_null() {
    assert!(!has_as_of_ms(&json!({})));
    assert!(!has_as_of_ms(&json!("as_of_ms")));
    assert!(has_as_of_ms(&json!({"as_of_ms": 0})));
    assert!(has_as_of_ms(&json!({"as_of_ms": null})));
}

#[test]
fn query_id_requires_text() {
    assert_eq!(query_id(&json!({"query_id": "Q1"})).ok(), Some("Q1"));
    assert_eq!(
        query_id(&json!({})).unwrap_err().to_string(),
        "query_id is required"
    );
    assert_eq!(
        query_id(&json!({"query_id": 1})).unwrap_err().to_string(),
        "query_id is required"
    );
    assert_eq!(
        query_id(&json!({"query_id": null}))
            .unwrap_err()
            .to_string(),
        "query_id is required"
    );
}

#[test]
fn non_empty_env_filters_empty_and_missing() {
    assert_eq!(
        non_empty_env(Ok("postgres://localhost/inv".to_owned())),
        Some("postgres://localhost/inv".to_owned())
    );
    assert_eq!(non_empty_env(Ok(String::new())), None);
    assert_eq!(non_empty_env(Err(std::env::VarError::NotPresent)), None);
}

#[test]
fn resolve_library_target_distinguishes_library_bundled_and_unknown() -> anyhow::Result<()> {
    let catalog = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    anyhow::ensure!(resolve_library_target("Q11", &catalog, &library).is_some());
    anyhow::ensure!(resolve_library_target("Q205", &catalog, &library).is_some());
    anyhow::ensure!(resolve_library_target("Q1", &catalog, &library).is_none());
    anyhow::ensure!(resolve_library_target("Q2", &catalog, &library).is_none());
    anyhow::ensure!(resolve_library_target("Q16", &catalog, &library).is_none());
    anyhow::ensure!(resolve_library_target("ailib01.identifiers", &catalog, &library).is_none());
    Ok(())
}

#[test]
fn parse_library_request_validates_database_and_filters() -> anyhow::Result<()> {
    let catalog = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let (subject, question) = resolve_library_target("Q11", &catalog, &library)
        .ok_or_else(|| anyhow::anyhow!("Q11 should resolve to a library target"))?;

    anyhow::ensure!(
        parse_library_request(subject, question, false, &json!({}))
            == Err(Reason::DatabaseRequired)
    );
    anyhow::ensure!(
        parse_library_request(
            subject,
            question,
            true,
            &json!({"account_id": "", "region": "us-east-1"})
        ) == Err(Reason::InvalidFilter)
    );
    anyhow::ensure!(
        parse_library_request(
            subject,
            question,
            true,
            &json!({"account_id": "123456789012", "region": "BAD_REGION"})
        ) == Err(Reason::InvalidFilter)
    );

    let request = parse_library_request(
        subject,
        question,
        true,
        &json!({"account_id": "123456789012", "region": "us-east-1"}),
    )
    .map_err(|reason| anyhow::anyhow!("unexpected refusal: {}", reason.as_str()))?;
    anyhow::ensure!(request.subject == subject);
    anyhow::ensure!(request.question == question);
    anyhow::ensure!(
        request.account.as_ref().map(|account| account.as_str()) == Some("123456789012")
    );
    anyhow::ensure!(request.region.as_ref().map(|region| region.as_str()) == Some("us-east-1"));
    Ok(())
}

#[test]
fn parse_search_spec_extracts_filters_and_tag_spec() {
    assert_eq!(parse_search_spec(&json!({})), QuerySpec::default());

    let no_tag_key = parse_search_spec(&json!({"tag_value": "prod"}));
    assert_eq!(no_tag_key.tag, None);

    let key_only = parse_search_spec(&json!({"tag_key": "env"}));
    assert_eq!(
        key_only.tag,
        Some(TagSpec {
            key: "env".to_owned(),
            value: None,
        })
    );

    let full = parse_search_spec(&json!({
        "account": "123456789012",
        "region": "us-west-2",
        "kind": "AWS::EC2::Instance",
        "text": "web",
        "tag_key": "env",
        "tag_value": "prod",
    }));
    assert_eq!(full.account.as_deref(), Some("123456789012"));
    assert_eq!(full.region.as_deref(), Some("us-west-2"));
    assert_eq!(full.kind.as_deref(), Some("AWS::EC2::Instance"));
    assert_eq!(full.text.as_deref(), Some("web"));
    assert_eq!(
        full.tag,
        Some(TagSpec {
            key: "env".to_owned(),
            value: Some("prod".to_owned()),
        })
    );
}

#[test]
fn parse_history_query_defaults_to_empty_search() {
    assert_eq!(parse_history_query(&json!({})).search, "");
    assert_eq!(parse_history_query(&json!({"search": 123})).search, "");
    assert_eq!(parse_history_query(&json!({"search": "ec2"})).search, "ec2");
}

#[test]
fn epoch_millis_handles_valid_and_overflow_durations() {
    assert_eq!(epoch_millis(Duration::from_millis(0)), Ok(0));
    assert_eq!(
        epoch_millis(Duration::from_millis(1_700_000_000_123)),
        Ok(1_700_000_000_123)
    );
    assert!(epoch_millis(Duration::MAX).is_err());
}

#[test]
fn parse_node_and_endpoints_validate_shape_and_keys() {
    let valid_from = json!({
        "account": "123456789012",
        "region": "us-east-1",
        "kind": "AWS::EC2::Instance",
        "id": "i-123456",
    });
    let valid_to = json!({
        "account": "123456789012",
        "region": "global",
        "kind": "AWS::IAM::Role",
        "id": "role-a",
    });

    assert_eq!(
        parse_node(&valid_from).ok(),
        Some(GraphNode {
            account: "123456789012".to_owned(),
            region: "us-east-1".to_owned(),
            kind: "AWS::EC2::Instance".to_owned(),
            id: "i-123456".to_owned(),
        })
    );
    assert_eq!(
        parse_node(&json!({"region": "us-east-1", "kind": "AWS::EC2::Instance", "id": "i-1"}))
            .unwrap_err()
            .to_string(),
        "path endpoint field account must be text"
    );
    assert_eq!(
        parse_node(&json!({"account": "123456789012", "kind": "AWS::EC2::Instance", "id": "i-1"}))
            .unwrap_err()
            .to_string(),
        "path endpoint field region must be text"
    );
    assert_eq!(
        parse_node(&json!({"account": "123456789012", "region": "us-east-1", "id": "i-1"}))
            .unwrap_err()
            .to_string(),
        "path endpoint field kind must be text"
    );
    assert_eq!(
        parse_node(
            &json!({"account": "123456789012", "region": "us-east-1", "kind": "AWS::EC2::Instance"})
        )
        .unwrap_err()
        .to_string(),
        "path endpoint field id must be text"
    );
    assert!(
        parse_node(&json!({
            "account": "short",
            "region": "us-east-1",
            "kind": "AWS::EC2::Instance",
            "id": "i-1",
        }))
        .is_err()
    );

    assert_eq!(
        parse_path_endpoints(&json!({"to": valid_to}))
            .unwrap_err()
            .to_string(),
        "from is required"
    );
    assert_eq!(
        parse_path_endpoints(&json!({"from": valid_from}))
            .unwrap_err()
            .to_string(),
        "to is required"
    );
    let parsed = parse_path_endpoints(&json!({"from": valid_from, "to": valid_to}));
    assert!(parsed.is_ok());
}

proptest! {
    #[test]
    fn parse_node_round_trips_valid_resource_identities(
        account in "[0-9]{12}",
        region in prop_oneof![
            Just("global".to_owned()),
            Just("us-east-1".to_owned()),
            Just("eu-west-2".to_owned()),
            Just("ap-southeast-3".to_owned()),
        ],
        service in "[A-Z][A-Za-z0-9]{1,8}",
        resource in "[A-Z][A-Za-z0-9]{1,8}",
        id in "[a-z0-9-]{1,24}",
    ) {
        let kind = format!("AWS::{service}::{resource}");
        let value = json!({
            "account": account,
            "region": region,
            "kind": kind,
            "id": id,
        });
        let node = parse_node(&value);
        prop_assert_eq!(
            node.ok(),
            Some(GraphNode {
                account,
                region,
                kind,
                id,
            })
        );
    }

    #[test]
    fn parse_search_spec_preserves_present_string_arguments(
        account in prop::option::of("[a-z0-9-]{0,16}"),
        region in prop::option::of("[a-z0-9-]{0,16}"),
        kind in prop::option::of("[A-Za-z0-9:]{0,24}"),
        text in prop::option::of("[a-zA-Z0-9 _-]{0,16}"),
        tag_key in prop::option::of("[a-z0-9_-]{0,12}"),
        tag_value in prop::option::of("[a-z0-9_-]{0,12}"),
    ) {
        let mut map = serde_json::Map::new();
        if let Some(ref value) = account {
            map.insert("account".to_owned(), Value::String(value.clone()));
        }
        if let Some(ref value) = region {
            map.insert("region".to_owned(), Value::String(value.clone()));
        }
        if let Some(ref value) = kind {
            map.insert("kind".to_owned(), Value::String(value.clone()));
        }
        if let Some(ref value) = text {
            map.insert("text".to_owned(), Value::String(value.clone()));
        }
        if let Some(ref value) = tag_key {
            map.insert("tag_key".to_owned(), Value::String(value.clone()));
        }
        if let Some(ref value) = tag_value {
            map.insert("tag_value".to_owned(), Value::String(value.clone()));
        }
        let spec = parse_search_spec(&Value::Object(map));
        prop_assert_eq!(spec.account, account);
        prop_assert_eq!(spec.region, region);
        prop_assert_eq!(spec.kind, kind);
        prop_assert_eq!(spec.text, text);
        prop_assert_eq!(spec.tag.is_some(), tag_key.is_some());
        if let Some(tag) = spec.tag {
            prop_assert_eq!(Some(tag.key), tag_key);
            prop_assert_eq!(tag.value, tag_value);
        }
    }
}
