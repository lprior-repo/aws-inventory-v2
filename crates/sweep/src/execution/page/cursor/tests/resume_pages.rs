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

use super::*;

fn page_response(first: &str, second: &str) -> Result<Record, SweepError> {
    record([
        (11, Value::Text(first.to_owned())),
        (12, Value::Text(second.to_owned())),
        (14, Value::Bool(true)),
    ])
}

#[test]
fn given_two_saved_pages_when_scan_stops_between_them_then_resume_continues_from_second_page_only()
    -> TestResult {
    let plan = plan()?;
    let first_response = page_response("page-one-name", "page-one-next")?;
    let second_response = page_response("page-two-name", "page-two-next")?;
    let first = Cursor::default()
        .next(&plan, &first_response, &http::HeaderMap::new(), 10)?
        .ok_or("expected first continuation")?;
    let first_restored = restored(&first)?;
    assert_eq!(first_restored.pages, 1);
    assert!(!first_restored.partial);
    let first_input = input::merge_input(&empty_record()?, &first_restored.request_fields(&plan)?)?;
    assert_eq!(
        first_input.as_bytes(),
        record([
            (1, Value::Text("page-one-name".to_owned())),
            (2, Value::Text("page-one-next".to_owned())),
        ])?
        .as_bytes()
    );
    let second = first_restored
        .next(&plan, &second_response, &http::HeaderMap::new(), 10)?
        .ok_or("expected second continuation")?;
    let second_restored = restored(&second)?;
    assert_eq!(second_restored.pages, 2);
    assert!(!second_restored.partial);
    let second_input = input::merge_input(&empty_record()?, &second_restored.request_fields(&plan)?)?;
    assert_eq!(
        second_input.as_bytes(),
        record([
            (1, Value::Text("page-two-name".to_owned())),
            (2, Value::Text("page-two-next".to_owned())),
        ])?
        .as_bytes()
    );
    assert_ne!(first.continuation_digest, second.continuation_digest);
    assert_eq!(
        second.continuation_digest,
        Some(token_digest(&second_input)?)
    );
    assert_ne!(first.cursor.as_bytes(), second.cursor.as_bytes());
    Ok(())
}
