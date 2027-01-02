use super::*;
use inventory_assessment::query::q08;
use inventory_core::{
    inventory::{AccountId, Kind, Region, ResourceId, ScopeOutcome},
    record::ContentHash,
};
use inventory_read::{
    Cursor, ResourceHeader,
    model::{ScopeFreshness, ScopeIssueCounts, ScopeOutcomeCounts},
};
use proptest::prelude::*;
use std::sync::Arc;

fn sample_key(id: &str) -> Result<ResourceKey, anyhow::Error> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse(id)?,
    })
}

fn sample_node(id: &str) -> GraphNode {
    GraphNode {
        account: "123456789012".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::Instance".to_owned(),
        id: id.to_owned(),
    }
}

fn sample_edge(from: &str, to: &str, relation: &str, provenance: &str) -> GraphEdge {
    GraphEdge {
        from: sample_node(from),
        to: sample_node(to),
        relation: relation.to_owned(),
        provenance: provenance.to_owned(),
    }
}

fn sample_cursor(key: &ResourceKey) -> anyhow::Result<Cursor> {
    let payload = json!({
        "version": 1,
        "query": "0".repeat(64),
        "contract": "1".repeat(64),
        "snapshot": null,
        "after": {
            "account": key.account.as_str(),
            "region": key.region.as_str(),
            "kind": key.kind.as_str(),
            "id": key.id.as_str(),
        },
    });
    let bytes = serde_json::to_vec(&payload)?;
    let mut hash = Sha256::new();
    hash.update(b"inventory-read/cursor/v1\0");
    hash.update(&bytes);
    let token = format!("ir1.{}.{}", hex(&bytes), hex(&hash.finalize()));
    Ok(Cursor::parse(&token)?)
}

fn sample_scope(sweep_id: &str) -> ScopeFreshness {
    ScopeFreshness {
        account: "123456789012".to_owned(),
        region: "us-east-1".to_owned(),
        service: "ec2".to_owned(),
        operation: "describe_instances".to_owned(),
        has_parent: false,
        sweep_id: sweep_id.to_owned(),
        outcome: ScopeOutcome::Complete,
        issue: None,
        failure_reason: None,
        provider_code: None,
        observed_at_ms: 1_700_000_000_000,
        last_complete_at_ms: Some(1_700_000_000_000),
        age_ms: 500,
        complete_age_ms: Some(500),
    }
}

#[test]
fn error_and_unavailable_helpers_match_contract() {
    assert_eq!(cancelled_error().to_string(), "Request cancelled");
    assert_eq!(
        missing_database_env("MY_DB_URL").to_string(),
        "set MY_DB_URL to a local PostgreSQL reader URL"
    );
    assert_eq!(
        refused_message(Reason::DatabaseRequired).to_string(),
        "query refused: database_required"
    );
    assert_eq!(
        refused_message(Reason::InvalidFilter).to_string(),
        "query refused: invalid_filter"
    );
    assert_eq!(
        unavailable_as_of(),
        json!({
            "status": "unavailable",
            "reason": "no verified historical inventory snapshot is available",
            "as_of": {"kind": "unavailable"},
            "evidence_ids": [],
        })
    );
}

#[test]
fn scalar_json_maps_every_variant() {
    assert_eq!(scalar_json(&q03::Scalar::Null), Value::Null);
    assert_eq!(scalar_json(&q03::Scalar::Boolean(true)), json!(true));
    assert_eq!(scalar_json(&q03::Scalar::Integer(-7)), json!(-7));
    assert_eq!(
        scalar_json(&q03::Scalar::Text(Arc::from("hello"))),
        json!("hello")
    );
    assert_eq!(
        scalar_json(&q03::Scalar::TimestampMillis(1_700_000_000_000)),
        json!(1_700_000_000_000_i64)
    );
}

#[test]
fn outcome_json_renders_all_query_outcome_variants() -> anyhow::Result<()> {
    let catalog = q08::LocalQueryCatalog::bundled()?;
    let id = q08::parse_query_id("Q1")?;
    let query = catalog.resolve(id)?;
    let columns = vec![
        q03::ColumnSchema::new("id", q03::ScalarType::Text, false),
        q03::ColumnSchema::new("count", q03::ScalarType::Integer, false),
    ];
    let provenance = q03::QueryProvenance::new("rev-1", 42, [0xab; 32]);

    let complete = outcome_json(
        &query,
        q03::QueryOutcome::Complete {
            columns: columns.clone(),
            rows: vec![
                q03::EvalRow(vec![
                    q03::Scalar::Text(Arc::from("i-1")),
                    q03::Scalar::Integer(2),
                ]),
                q03::EvalRow(vec![q03::Scalar::Null, q03::Scalar::Integer(3)]),
            ],
            provenance: provenance.clone(),
        },
    )?;
    anyhow::ensure!(complete.get("status") == Some(&json!("complete")));
    anyhow::ensure!(complete.get("columns") == Some(&json!(["id", "count"])));
    anyhow::ensure!(complete.get("evidence_ids") == Some(&json!(["i-1"])));
    anyhow::ensure!(complete.get("truncation_reason").is_none());
    anyhow::ensure!(
        complete.pointer("/provenance/catalog_digest") == Some(&json!("ab".repeat(32)))
    );

    let truncated = outcome_json(
        &query,
        q03::QueryOutcome::Truncated {
            columns,
            rows: vec![q03::EvalRow(vec![
                q03::Scalar::Text(Arc::from("i-2")),
                q03::Scalar::Integer(1),
            ])],
            reason: q03::TruncationReason::RowLimit,
            provenance,
        },
    )?;
    anyhow::ensure!(truncated.get("status") == Some(&json!("truncated")));
    anyhow::ensure!(truncated.get("truncation_reason") == Some(&json!("RowLimit")));
    anyhow::ensure!(truncated.get("evidence_ids") == Some(&json!(["i-2"])));

    let cancelled = outcome_json(&query, q03::QueryOutcome::Cancelled)?;
    anyhow::ensure!(cancelled == json!({"status": "cancelled", "evidence_ids": []}));

    let rejected = outcome_json(
        &query,
        q03::QueryOutcome::Rejected(q03::QueryReject::InvalidBudget),
    )?;
    anyhow::ensure!(
        rejected == json!({"status": "rejected", "reason": "InvalidBudget", "evidence_ids": []})
    );

    let unavailable = outcome_json(
        &query,
        q03::QueryOutcome::Unavailable(q03::AsOfError::NoRevisionAtOrBefore),
    )?;
    anyhow::ensure!(
        unavailable
            == json!({
                "status": "unavailable",
                "reason": "NoRevisionAtOrBefore",
                "evidence_ids": [],
            })
    );
    Ok(())
}

#[test]
fn search_response_sets_status_and_evidence_ids() -> anyhow::Result<()> {
    let key = sample_key("i-100")?;
    let row = ResourceHeader {
        key: key.clone(),
        name: Some("web-1".to_owned()),
        content_hash: ContentHash::from_bytes([0x22; 32]),
        first_seen_ms: 10,
        last_changed_ms: 20,
    };
    let complete = search_response(
        "digest-1",
        HeaderPage {
            rows: vec![row.clone()],
            next: None,
            retained_bytes: 128,
            contract: "contract-1".to_owned(),
        },
    );
    anyhow::ensure!(complete.get("status") == Some(&json!("complete")));
    anyhow::ensure!(complete.get("evidence_ids") == Some(&json!(["i-100"])));
    anyhow::ensure!(complete.get("query_digest") == Some(&json!("digest-1")));
    anyhow::ensure!(complete.get("contract") == Some(&json!("contract-1")));
    anyhow::ensure!(complete.get("next") == Some(&Value::Null));

    let cursor = sample_cursor(&key)?;
    let truncated = search_response(
        "digest-1",
        HeaderPage {
            rows: vec![row],
            next: Some(cursor.clone()),
            retained_bytes: 128,
            contract: "contract-1".to_owned(),
        },
    );
    anyhow::ensure!(truncated.get("status") == Some(&json!("truncated")));
    anyhow::ensure!(truncated.get("next") == Some(&json!(cursor.as_str())));
    Ok(())
}

#[test]
fn history_response_sets_status_from_matching_and_returned_scopes() -> anyhow::Result<()> {
    let complete_report = ScopeFreshnessReport {
        now_ms: 1_700_000_000_500,
        scopes: vec![sample_scope("sweep-1"), sample_scope("sweep-2")],
        total_scopes: 10,
        matching_scopes: 2,
        issue_counts: ScopeIssueCounts::default(),
        counts: ScopeOutcomeCounts {
            complete: 2,
            ..ScopeOutcomeCounts::default()
        },
    };
    let complete = history_response(complete_report).map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(complete.get("status") == Some(&json!("complete")));
    anyhow::ensure!(complete.get("evidence_ids") == Some(&json!(["sweep-1", "sweep-2"])));
    anyhow::ensure!(complete.pointer("/history/total_scopes") == Some(&json!(10)));

    let truncated_report = ScopeFreshnessReport {
        now_ms: 1_700_000_000_500,
        scopes: vec![sample_scope("sweep-1")],
        total_scopes: 10,
        matching_scopes: 3,
        counts: ScopeOutcomeCounts::default(),
        issue_counts: ScopeIssueCounts::default(),
    };
    let truncated = history_response(truncated_report).map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(truncated.get("status") == Some(&json!("truncated")));
    anyhow::ensure!(truncated.get("evidence_ids") == Some(&json!(["sweep-1"])));
    Ok(())
}

#[test]
fn path_rendering_and_error_checks() -> anyhow::Result<()> {
    let node = sample_node("i-1");
    anyhow::ensure!(same_node_path_response(&node, false) == empty_path_response("not_found"));
    let same = same_node_path_response(&node, true);
    anyhow::ensure!(same.get("status") == Some(&json!("complete")));
    anyhow::ensure!(same.get("nodes") == Some(&json!([node])));
    anyhow::ensure!(same.get("path") == Some(&json!([])));

    let k0 = sample_key("i-0")?;
    let k1 = sample_key("i-1")?;
    let link = sample_edge("i-0", "i-1", "uses", "model");
    let steps = vec![
        PathStep {
            key: k0.clone(),
            parent: None,
            depth: 0,
        },
        PathStep {
            key: k1.clone(),
            parent: Some((0, 0)),
            depth: 1,
        },
    ];
    let rendered = render_path(&steps, std::slice::from_ref(&link), 1, false)
        .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(rendered.get("status") == Some(&json!("complete")));
    anyhow::ensure!(rendered.get("evidence_ids") == Some(&json!([edge_identity(&link)])));
    anyhow::ensure!(rendered.get("nodes") == Some(&json!([node_json(&k0), node_json(&k1)])));

    let incomplete = render_path(&steps, std::slice::from_ref(&link), 1, true)
        .map_err(|error| anyhow::anyhow!(error))?;
    anyhow::ensure!(incomplete.get("status") == Some(&json!("path_found_incomplete_frontier")));

    anyhow::ensure!(
        render_path(&steps, std::slice::from_ref(&link), 9, false)
            .unwrap_err()
            .to_string()
            == "path predecessor is invalid"
    );
    anyhow::ensure!(
        render_path(&steps, &[], 1, false).unwrap_err().to_string() == "path edge is invalid"
    );

    let cyclic = vec![
        PathStep {
            key: k0,
            parent: Some((1, 0)),
            depth: 0,
        },
        PathStep {
            key: k1,
            parent: Some((0, 0)),
            depth: 1,
        },
    ];
    anyhow::ensure!(
        render_path(&cyclic, &[link], 1, false)
            .unwrap_err()
            .to_string()
            == "path predecessor is invalid"
    );
    Ok(())
}

#[test]
fn edge_identity_is_deterministic_prefixed_and_sensitive_to_every_component() {
    let base = sample_edge("i-1", "i-2", "uses", "model");
    let id = edge_identity(&base);
    assert!(id.starts_with("local-edge:"));
    let digest = id.strip_prefix("local-edge:").unwrap_or_default();
    assert_eq!(digest.len(), 64);
    assert!(
        digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
    assert_eq!(id, edge_identity(&base));

    let different_relation = sample_edge("i-1", "i-2", "owns", "model");
    let different_provenance = sample_edge("i-1", "i-2", "uses", "inferred");
    let reversed = sample_edge("i-2", "i-1", "uses", "model");
    assert_ne!(id, edge_identity(&different_relation));
    assert_ne!(id, edge_identity(&different_provenance));
    assert_ne!(id, edge_identity(&reversed));
}

proptest! {
    #[test]
    fn hex_encodes_lowercase_and_doubles_length(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        let encoded = hex(&bytes);
        prop_assert_eq!(encoded.len(), bytes.len().saturating_mul(2));
        prop_assert!(encoded.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
    }

    #[test]
    fn edge_identity_delimits_adjacent_components(
        left in "[a-z]{1,8}",
        mid in "[a-z]{1,4}",
        right in "[a-z]{1,8}",
    ) {
        let edge_a = sample_edge("i-1", "i-2", &format!("{left}{mid}"), &right);
        let edge_b = sample_edge("i-1", "i-2", &left, &format!("{mid}{right}"));
        prop_assert_ne!(edge_identity(&edge_a), edge_identity(&edge_b));
    }

    #[test]
    fn history_response_truncation_tracks_matching_over_returned(
        returned_count in 0usize..=6,
        matching_scopes in 0u64..=10,
    ) {
        let scopes = (0..returned_count)
            .map(|idx| sample_scope(&format!("sweep-{idx}")))
            .collect::<Vec<_>>();
        let report = ScopeFreshnessReport {
            now_ms: 1_700_000_000_000,
            scopes,
            total_scopes: matching_scopes.max(u64::try_from(returned_count).unwrap_or(u64::MAX)),
            matching_scopes,
            counts: ScopeOutcomeCounts::default(),
            issue_counts: ScopeIssueCounts::default(),
        };
        let rendered = history_response(report);
        prop_assert!(rendered.is_ok());
        if let Ok(value) = rendered {
            let expected = if matching_scopes > u64::try_from(returned_count).unwrap_or(u64::MAX) {
                "truncated"
            } else {
                "complete"
            };
            prop_assert_eq!(value.get("status"), Some(&json!(expected)));
            let evidence_len = value
                .get("evidence_ids")
                .and_then(Value::as_array)
                .map(Vec::len);
            prop_assert_eq!(evidence_len, Some(returned_count));
        }
    }
}
