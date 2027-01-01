use super::{fields, rows, text};
use crate::GraphError;
use redis::Value;

fn rejected<T>(result: Result<T, GraphError>) {
    assert!(matches!(result, Err(GraphError::Response)));
}

#[test]
fn fields_match_only_the_exact_declared_count() -> Result<(), GraphError> {
    assert!(fields(&Value::Array(vec![]), 0)?.is_empty());
    let pair = Value::Array(vec![Value::Int(8), Value::Nil]);
    assert_eq!(fields(&pair, 2)?, &[Value::Int(8), Value::Nil]);
    rejected(fields(&Value::Array(vec![Value::Nil]), 2));
    rejected(fields(&pair, 1));
    rejected(fields(&Value::Array(vec![Value::Nil]), 0));
    rejected(fields(&Value::Int(0), 0));
    Ok(())
}

#[test]
fn text_limits_both_string_encodings_by_utf8_bytes() -> Result<(), GraphError> {
    for payload in [String::new(), "a".repeat(4096), "é".repeat(2048)] {
        let bulk = Value::BulkString(payload.as_bytes().to_vec());
        let simple = Value::SimpleString(payload.clone());
        assert_eq!(text(Some(&bulk))?, payload.as_str());
        assert_eq!(text(Some(&simple))?, payload.as_str());
    }
    for oversized in ["a".repeat(4097), format!("{}x", "é".repeat(2048))] {
        rejected(text(Some(&Value::BulkString(
            oversized.as_bytes().to_vec(),
        ))));
        rejected(text(Some(&Value::SimpleString(oversized))));
    }
    rejected(text(Some(&Value::BulkString(vec![0xc3]))));
    rejected(text(None));
    rejected(text(Some(&Value::Int(7))));
    Ok(())
}

#[test]
fn rows_limit_only_the_second_array_and_preserve_order() -> Result<(), GraphError> {
    let empty = Value::Array(vec![Value::Array(vec![]), Value::Array(vec![])]);
    assert!(rows(&empty, 0)?.is_empty());
    let pair = Value::Array(vec![
        Value::Array(vec![]),
        Value::Array(vec![Value::Int(7), Value::Nil]),
    ]);
    assert_eq!(rows(&pair, 2)?, &[Value::Int(7), Value::Nil]);
    rejected(rows(&pair, 1));
    let with_stats = Value::Array(vec![
        Value::Array(vec![Value::Int(4)]),
        Value::Array(vec![Value::Int(9)]),
        Value::Array(vec![Value::Int(3)]),
    ]);
    assert_eq!(rows(&with_stats, 1)?, &[Value::Int(9)]);
    rejected(rows(&Value::Array(vec![Value::Array(vec![])]), 1));
    rejected(rows(
        &Value::Array(vec![Value::Array(vec![]), Value::Nil]),
        1,
    ));
    rejected(rows(&Value::Int(0), 1));
    Ok(())
}
