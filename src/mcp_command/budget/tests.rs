use super::*;
use proptest::prelude::*;
use serde_json::json;

fn connection_args(
    connections: u32,
    acquire_timeout_ms: u64,
    statement_timeout_ms: u64,
    snapshot_max_age_ms: u64,
) -> ReadConnectionArgs {
    ReadConnectionArgs {
        database_env: "INVENTORY_READER_DATABASE_URL".to_owned(),
        connections,
        acquire_timeout_ms,
        statement_timeout_ms,
        snapshot_max_age_ms,
    }
}

#[test]
fn remaining_deadline_ms_clamps_to_at_least_one() {
    assert_eq!(
        remaining_deadline_ms(5_000, Duration::from_millis(0)),
        5_000
    );
    assert_eq!(
        remaining_deadline_ms(5_000, Duration::from_millis(1_250)),
        3_750
    );
    assert_eq!(
        remaining_deadline_ms(5_000, Duration::from_millis(4_999)),
        1
    );
    assert_eq!(
        remaining_deadline_ms(5_000, Duration::from_millis(5_000)),
        1
    );
    assert_eq!(
        remaining_deadline_ms(5_000, Duration::from_millis(9_999)),
        1
    );
    assert_eq!(remaining_deadline_ms(0, Duration::from_millis(0)), 1);
    assert_eq!(remaining_deadline_ms(5_000, Duration::MAX), 1);
}

#[test]
fn reader_options_caps_timeouts_to_budget_deadline() {
    let conn = connection_args(4, 5_000, 3_000, 60_000);
    let tight_budget = q09::ToolBudget {
        max_rows: 100,
        max_bytes: 65_536,
        deadline_ms: 2_000,
    };
    let capped = reader_options(&conn, tight_budget);
    assert_eq!(capped.max_connections, 4);
    assert_eq!(capped.acquire_timeout, Duration::from_millis(2_000));
    assert_eq!(capped.statement_timeout, Duration::from_millis(2_000));
    assert_eq!(capped.max_snapshot_age, Duration::from_millis(2_000));

    let wide_budget = q09::ToolBudget {
        max_rows: 100,
        max_bytes: 65_536,
        deadline_ms: 10_000,
    };
    let mixed = reader_options(&conn, wide_budget);
    assert_eq!(mixed.acquire_timeout, Duration::from_millis(5_000));
    assert_eq!(mixed.statement_timeout, Duration::from_millis(3_000));
    assert_eq!(mixed.max_snapshot_age, Duration::from_millis(10_000));
}

#[test]
fn query_budget_copies_limits_and_preserves_defaults() {
    let tool_budget = q09::ToolBudget {
        max_rows: 25,
        max_bytes: 8_192,
        deadline_ms: 4_000,
    };
    let built = query_budget(tool_budget, 1_500);
    let defaults = q03::QueryBudget::default();
    assert_eq!(built.max_rows, 25);
    assert_eq!(built.max_bytes, 8_192);
    assert_eq!(built.elapsed_ms, 1_500);
    assert_eq!(built.max_columns, defaults.max_columns);
    assert_eq!(built.max_cells, defaults.max_cells);
    assert_eq!(built.max_work_rows, defaults.max_work_rows);
}

#[test]
fn search_page_budget_converts_valid_rows_and_rejects_overflow() {
    let ok_budget = q09::ToolBudget {
        max_rows: usize::from(u16::MAX),
        max_bytes: 32_768,
        deadline_ms: 1_000,
    };
    assert_eq!(
        search_page_budget(ok_budget),
        Ok(PageBudget {
            max_rows: u16::MAX,
            max_bytes: 32_768,
        })
    );

    let overflow_budget = q09::ToolBudget {
        max_rows: usize::from(u16::MAX).saturating_add(1),
        max_bytes: 32_768,
        deadline_ms: 1_000,
    };
    assert!(search_page_budget(overflow_budget).is_err());
    assert_eq!(topology_deadline(ok_budget), Duration::from_millis(1_000));
}

#[test]
fn fits_and_enforce_result_bytes_match_serialized_length_boundary() -> anyhow::Result<()> {
    let value = json!({"status": "complete", "rows": [["i-1"]]});
    let len =
        serde_json::to_vec(&json!({"content":[{"type":"text","text":value.to_string()}]}))?.len();
    anyhow::ensure!(fits_result_bytes(&value, len)?);
    anyhow::ensure!(!fits_result_bytes(&value, len.saturating_sub(1))?);
    anyhow::ensure!(!fits_result_bytes(&value, 0)?);

    anyhow::ensure!(enforce_result_bytes(value.clone(), len).ok() == Some(value.clone()));
    anyhow::ensure!(
        enforce_result_bytes(value, len.saturating_sub(1))
            .unwrap_err()
            .to_string()
            == "Tool result exceeds its byte budget"
    );
    Ok(())
}

proptest! {
    #[test]
    fn remaining_deadline_is_clamped_and_monotonic(
        deadline_ms in any::<u64>(),
        elapsed_a in any::<u64>(),
        elapsed_b in any::<u64>(),
    ) {
        let low = elapsed_a.min(elapsed_b);
        let high = elapsed_a.max(elapsed_b);
        let rem_low = remaining_deadline_ms(deadline_ms, Duration::from_millis(low));
        let rem_high = remaining_deadline_ms(deadline_ms, Duration::from_millis(high));
        prop_assert!(rem_low >= 1);
        prop_assert!(rem_high >= 1);
        prop_assert!(rem_low <= deadline_ms.max(1));
        prop_assert!(rem_high <= rem_low);
    }

    #[test]
    fn reader_options_never_exceed_connection_or_budget_deadline(
        connections in 1u32..=16,
        acquire_ms in 1u64..=120_000,
        statement_ms in 1u64..=120_000,
        snapshot_ms in 1u64..=3_600_000,
        deadline_ms in 1u64..=120_000,
    ) {
        let conn = connection_args(connections, acquire_ms, statement_ms, snapshot_ms);
        let budget = q09::ToolBudget {
            max_rows: 100,
            max_bytes: 65_536,
            deadline_ms,
        };
        let options = reader_options(&conn, budget);
        let deadline = Duration::from_millis(deadline_ms);
        prop_assert_eq!(options.max_connections, connections);
        prop_assert!(options.acquire_timeout <= deadline);
        prop_assert!(options.acquire_timeout <= Duration::from_millis(acquire_ms));
        prop_assert!(options.statement_timeout <= deadline);
        prop_assert!(options.statement_timeout <= Duration::from_millis(statement_ms));
        prop_assert!(options.max_snapshot_age <= deadline);
        prop_assert!(options.max_snapshot_age <= Duration::from_millis(snapshot_ms));
    }

    #[test]
    fn fits_result_bytes_is_exact_at_serialized_json_length(
        items in proptest::collection::vec("[a-zA-Z0-9 _-]{0,20}", 0..16),
    ) {
        let value = json!({"items": items, "special": "\"\\\n\té"});
        let encoded = serde_json::to_vec(&json!({"content":[{"type":"text","text":value.to_string()}]}));
        prop_assert!(encoded.is_ok());
        if let Ok(bytes) = encoded {
            let len = bytes.len();
            prop_assert_eq!(fits_result_bytes(&value, len).ok(), Some(true));
            prop_assert_eq!(
                fits_result_bytes(&value, len.saturating_sub(1)).ok(),
                Some(false)
            );
            prop_assert_eq!(
                enforce_result_bytes(value.clone(), len).ok(),
                Some(value.clone())
            );
            prop_assert_eq!(
                enforce_result_bytes(value, len.saturating_sub(1))
                    .err()
                    .map(|error| error.to_string()),
                Some("Tool result exceeds its byte budget".to_owned())
            );
        }
    }
}
