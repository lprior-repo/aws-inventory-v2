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

use super::support::{compiled, filter_input, filters, invoke_input};
use crate::sdk_test_support::TestResult;
use inventory_core::record::Value;

#[test]
fn given_mixed_database_engines_when_query_filters_signed_then_each_request_selects_only_its_own_engine()
-> TestResult {
    let rows = [("n", "neptune"), ("d", "docdb"), ("r", "aurora-mysql")];
    for (engine, expected) in ["neptune", "docdb", "aurora-mysql"]
        .into_iter()
        .zip(["n", "d", "r"])
    {
        let input = invoke_input(&compiled("aws.protocols#awsJson1_0", filters(engine)?)?)?;
        assert_eq!(
            filter_input(&input, "Name")?,
            &Value::Text("engine".to_owned())
        );
        let Value::List(selected) = filter_input(&input, "Values")? else {
            return Err("Values list absent".into());
        };
        let [Value::Text(text_selected)] = selected.as_slice() else {
            return Err("engine value absent".into());
        };
        assert_eq!(text_selected, engine);
        let observed = rows
            .iter()
            .filter(|(_, row_engine)| *row_engine == text_selected.as_str())
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        assert_eq!(observed, vec![expected]);
        let other_engine = if engine == "neptune" {
            "docdb"
        } else {
            "neptune"
        };
        let other = invoke_input(&compiled(
            "aws.protocols#awsJson1_0",
            filters(other_engine)?,
        )?)?;
        assert_ne!(input, other);
    }
    Ok(())
}
