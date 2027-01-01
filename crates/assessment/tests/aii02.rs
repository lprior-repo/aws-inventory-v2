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

use inventory_assessment::evidence::fact::{CoverageClass, ReasonCode};
use inventory_assessment::iac::cloudformation_coverage::{
    CoverageState, MAX_STACK_LIST_PAGES, MAX_STACK_LIST_RECORDS, PaginationOutcome,
    StackListCaptureFailure, StackListEvidence, StackListSourceError, capture_stack_list,
    classify_stack_coverage,
};
use inventory_assessment::iac::cloudformation_stack::{StackParseError, StackRecord, parse_stack};
use inventory_core::inventory::Region;
use proptest::prelude::*;
use serde_json::json;
use std::error::Error;

fn stack(region: &Region, name: &str) -> Result<StackRecord, StackParseError> {
    let value = json!({
        "StackId": format!(
            "arn:aws:cloudformation:{}:123456789012:stack/{name}/unique-id",
            region.as_str()
        ),
        "StackStatus": "CREATE_COMPLETE",
    });
    parse_stack(&value, region.clone())
}

fn regional() -> Result<Region, inventory_core::inventory::InventoryError> {
    Region::parse("us-east-1")
}

fn succeeded<'a>(
    pagination: PaginationOutcome,
    pages: u32,
    stacks: &'a [StackRecord],
) -> StackListEvidence<'a> {
    StackListEvidence::Succeeded {
        pagination,
        pages,
        stacks,
    }
}

fn aws_page(region: &Region, names: &[&str], next_token: Option<&str>) -> serde_json::Value {
    let summaries = names
        .iter()
        .map(|name| {
            json!({
                "StackId": format!(
                    "arn:aws:cloudformation:{}:123456789012:stack/{name}/unique-id",
                    region.as_str()
                ),
                "StackStatus": "CREATE_COMPLETE",
            })
        })
        .collect::<Vec<_>>();
    match next_token {
        Some(token) => json!({ "StackSummaries": summaries, "NextToken": token }),
        None => json!({ "StackSummaries": summaries }),
    }
}

#[test]
fn exhausted_stack_listing_is_complete_and_repeatable_for_its_region() -> Result<(), Box<dyn Error>>
{
    let region = regional()?;
    let records = [stack(&region, "web")?, stack(&region, "database")?];
    let evidence = succeeded(PaginationOutcome::Exhausted, 2, &records);

    let first = classify_stack_coverage(&region, evidence);
    let repeated = classify_stack_coverage(&region, evidence);

    assert_eq!(first.state(), CoverageState::Complete);
    assert_eq!(first.coverage_class(), CoverageClass::Fresh);
    assert_eq!(first.reason_code(), ReasonCode::None);
    assert_eq!(first.region(), &region);
    assert_eq!(repeated, first);
    Ok(())
}

#[test]
fn empty_exhausted_listing_is_complete_but_an_empty_page_alone_is_not() -> Result<(), Box<dyn Error>>
{
    let region = regional()?;
    let no_records = [];
    let complete = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Exhausted, 1, &no_records),
    );
    let unknown = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Unknown, 1, &no_records),
    );
    let truncated = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Truncated, 1, &no_records),
    );

    assert_eq!(complete.state(), CoverageState::Complete);
    assert_eq!(unknown.state(), CoverageState::Failed);
    assert_eq!(unknown.coverage_class(), CoverageClass::Partial);
    assert_eq!(unknown.reason_code(), ReasonCode::PartialCoverage);
    assert_eq!(truncated.state(), CoverageState::Failed);
    assert_eq!(truncated.coverage_class(), CoverageClass::Partial);
    assert_eq!(truncated.reason_code(), ReasonCode::PartialCoverage);
    Ok(())
}

#[test]
fn request_failure_and_truncation_after_success_are_failed() -> Result<(), Box<dyn Error>> {
    let region = regional()?;
    let records = [stack(&region, "web")?];
    let valid_before_failure = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Exhausted, 1, &records),
    );
    let failed = classify_stack_coverage(&region, StackListEvidence::Failed);

    assert_eq!(valid_before_failure.state(), CoverageState::Complete);
    assert_eq!(failed.state(), CoverageState::Failed);
    assert_eq!(failed.coverage_class(), CoverageClass::Unreadable);
    assert_eq!(failed.reason_code(), ReasonCode::SourceUnreadable);
    assert_eq!(failed.region(), &region);
    assert_ne!(failed, valid_before_failure);

    let valid_before_truncation = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Exhausted, 1, &records),
    );
    let truncated = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Truncated, 1, &records),
    );
    assert_eq!(valid_before_truncation.state(), CoverageState::Complete);
    assert_eq!(truncated.state(), CoverageState::Failed);
    assert_eq!(truncated.coverage_class(), CoverageClass::Partial);
    assert_eq!(truncated.reason_code(), ReasonCode::PartialCoverage);
    assert_eq!(truncated.region(), &region);
    assert_ne!(truncated, valid_before_truncation);
    Ok(())
}

#[test]
fn aws_pages_follow_next_token_and_publish_only_after_exhaustion() -> Result<(), Box<dyn Error>> {
    let region = regional()?;
    let first_page = aws_page(&region, &["web", "api"], Some("next-page"));
    let final_page = aws_page(&region, &["database"], None);
    let mut requested_tokens = Vec::new();
    let publication = capture_stack_list(&region, |token| {
        requested_tokens.push(token.map(str::to_owned));
        Ok::<_, StackListSourceError<&str>>(match token {
            None => first_page.clone(),
            Some("next-page") => final_page.clone(),
            Some(_) => return Err(StackListSourceError::Interrupted),
        })
    });

    assert_eq!(publication.coverage().state(), CoverageState::Complete);
    assert_eq!(publication.records().count(), 3);
    assert_eq!(
        publication
            .records()
            .map(|record| record.stack_id().as_str())
            .collect::<Vec<_>>(),
        [
            "arn:aws:cloudformation:us-east-1:123456789012:stack/web/unique-id",
            "arn:aws:cloudformation:us-east-1:123456789012:stack/api/unique-id",
            "arn:aws:cloudformation:us-east-1:123456789012:stack/database/unique-id",
        ]
    );
    assert_eq!(requested_tokens, [None, Some("next-page".to_owned())]);

    let mut null_terminal = final_page;
    null_terminal["NextToken"] = serde_json::Value::Null;
    let repeated = capture_stack_list(&region, |token| {
        Ok::<_, StackListSourceError<&str>>(match token {
            None => first_page.clone(),
            Some("next-page") => null_terminal.clone(),
            Some(_) => return Err(StackListSourceError::Interrupted),
        })
    });
    assert_eq!(repeated.coverage(), publication.coverage());
    assert!(repeated.records().eq(publication.records()));
    Ok(())
}

#[test]
fn capture_enforces_cumulative_record_limits_and_discards_a_malformed_second_page()
-> Result<(), Box<dyn Error>> {
    let region = regional()?;
    assert_eq!(MAX_STACK_LIST_RECORDS, 100_000);
    assert_eq!(MAX_STACK_LIST_PAGES, 10_000);
    for (limit, malformed_at) in [
        (100_000u32, None),
        (100_001, None),
        (100_001, Some(100_000)),
        (100_001, Some(99_999)),
    ] {
        let mut sent = 0;
        let mut calls = 0;
        let result = capture_stack_list::<(), _>(&region, |_| {
            calls += 1;
            if malformed_at == Some(sent) {
                return Ok(if sent == 99_999 {
                    json!({"StackSummaries":[{}, {}]})
                } else {
                    json!({"StackSummaries":[{}]})
                });
            }
            let end = malformed_at.unwrap_or(limit).min(sent + 1000);
            let summaries = (sent..end)
                .map(|id| json!({
                    "StackId": format!("arn:aws:cloudformation:us-east-1:123456789012:stack/web/id-{id}"),
                    "StackStatus": "CREATE_COMPLETE"
                }))
                .collect::<Vec<_>>();
            sent = end;
            let mut page = serde_json::Map::new();
            page.insert("StackSummaries".into(), serde_json::Value::Array(summaries));
            if sent < limit {
                page.insert("NextToken".into(), sent.to_string().into());
            }
            Ok(page.into())
        });
        assert_eq!(calls, limit.div_ceil(1000));
        if limit == MAX_STACK_LIST_RECORDS {
            assert!(result.failure().is_none());
            assert_eq!(result.coverage().state(), CoverageState::Complete);
            assert_eq!(result.records().count(), usize::try_from(limit)?);
        } else {
            assert!(matches!(
                result.failure(),
                Some(StackListCaptureFailure::RecordLimit)
            ));
            assert_eq!(result.coverage().state(), CoverageState::Failed);
            assert_eq!(result.records().next(), None);
        }
    }
    let mut calls = 0;
    let result = capture_stack_list::<(), _>(&region, |token| {
        calls += 1;
        Ok(match token {
            None => aws_page(&region, &["web"], Some("next")),
            Some(_) => json!({"StackSummaries":[{"StackStatus":"CREATE_COMPLETE"}]}),
        })
    });
    assert_eq!(calls, 2);
    assert!(matches!(
        result.failure(),
        Some(StackListCaptureFailure::InvalidResponse(
            StackParseError::MissingStackId
        ))
    ));
    assert_eq!(result.coverage().state(), CoverageState::Failed);
    assert_eq!(result.coverage().coverage_class(), CoverageClass::Partial);
    assert_eq!(result.coverage().reason_code(), ReasonCode::PartialCoverage);
    assert_eq!(result.records().next(), None);
    Ok(())
}

#[test]
fn capture_requires_exhaustion_at_the_page_cap() -> Result<(), Box<dyn Error>> {
    let region = regional()?;
    for exhausted in [true, false] {
        let mut calls = 0;
        let result = capture_stack_list::<(), _>(&region, |_| {
            calls += 1;
            let token = (calls < MAX_STACK_LIST_PAGES || !exhausted).then(|| calls.to_string());
            Ok(aws_page(
                &region,
                if calls == 1 { &["web"] } else { &[] },
                token.as_deref(),
            ))
        });
        assert_eq!(calls, MAX_STACK_LIST_PAGES);
        if exhausted {
            assert!(result.failure().is_none());
            assert_eq!(result.coverage().state(), CoverageState::Complete);
            assert_eq!(result.records().count(), 1);
        } else {
            assert!(matches!(
                result.failure(),
                Some(StackListCaptureFailure::PageLimit)
            ));
            assert_eq!(result.coverage().state(), CoverageState::Failed);
            assert_eq!(result.records().next(), None);
        }
    }
    Ok(())
}

#[test]
fn empty_aws_page_with_next_token_is_not_published_as_exhausted() -> Result<(), Box<dyn Error>> {
    let region = regional()?;
    let empty_page = aws_page(&region, &[], Some("next-page"));
    let final_page = aws_page(&region, &[], None);
    let mut requests = 0;
    let publication = capture_stack_list(&region, |token| {
        requests += 1;
        Ok::<_, StackListSourceError<&str>>(match token {
            None => empty_page.clone(),
            Some("next-page") => final_page.clone(),
            Some(_) => return Err(StackListSourceError::Interrupted),
        })
    });

    assert_eq!(requests, 2);
    assert_eq!(publication.coverage().state(), CoverageState::Complete);
    assert_eq!(publication.records().count(), 0);
    Ok(())
}

#[test]
fn repeated_cursors_stop_before_refetch_and_discard_all_staged_rows() -> Result<(), Box<dyn Error>>
{
    let region = regional()?;
    let good = capture_stack_list(&region, |_| {
        Ok::<_, StackListSourceError<()>>(aws_page(&region, &["good"], None))
    });
    assert_eq!(good.coverage().state(), CoverageState::Complete);
    for sequence in [&["A", "A"][..], &["A", "B", "A"]] {
        let mut tokens = sequence.iter().copied();
        let mut requests = Vec::new();
        let result = capture_stack_list(&region, |token| {
            requests.push(token.map(str::to_owned));
            Ok::<_, StackListSourceError<()>>(aws_page(&region, &["web"], tokens.next()))
        });
        assert_eq!(requests.len(), sequence.len());
        assert_eq!(
            requests
                .iter()
                .map(Option::as_deref)
                .skip(1)
                .collect::<Vec<_>>(),
            sequence
                .iter()
                .copied()
                .take(sequence.len().saturating_sub(1))
                .map(Some)
                .collect::<Vec<_>>()
        );
        assert_eq!(result.coverage().state(), CoverageState::Failed);
        assert_eq!(result.coverage().coverage_class(), CoverageClass::Partial);
        assert_eq!(result.coverage().reason_code(), ReasonCode::PartialCoverage);
        assert!(matches!(
            result.failure(),
            Some(StackListCaptureFailure::RepeatedToken)
        ));
        assert_eq!(result.records().count(), 0);
    }
    let mut requests = Vec::new();
    let recovered = capture_stack_list::<(), _>(&region, |token| {
        requests.push(token.map(str::to_owned));
        Ok(match token {
            None => aws_page(&region, &[], Some("A")),
            Some("A") => aws_page(&region, &["first"], Some("B")),
            Some("B") => aws_page(&region, &["last"], None),
            _ => return Err(StackListSourceError::Interrupted),
        })
    });
    assert_eq!(requests, [None, Some("A".into()), Some("B".into())]);
    assert!(recovered.failure().is_none());
    assert_eq!(recovered.coverage().state(), CoverageState::Complete);
    assert!(
        recovered
            .records()
            .eq([stack(&region, "first")?, stack(&region, "last")?].iter())
    );
    assert_eq!(good.records().count(), 1);
    Ok(())
}

#[test]
fn request_failure_or_interruption_discards_staged_aws_rows() -> Result<(), Box<dyn Error>> {
    let region = regional()?;
    let first_page = aws_page(&region, &["web"], Some("next-page"));
    let final_page = aws_page(&region, &["database"], None);
    let successful = capture_stack_list(&region, |token| {
        Ok::<_, StackListSourceError<&str>>(match token {
            None => first_page.clone(),
            Some("next-page") => final_page.clone(),
            Some(_) => return Err(StackListSourceError::Interrupted),
        })
    });
    assert_eq!(successful.coverage().state(), CoverageState::Complete);
    assert_eq!(successful.records().count(), 2);

    let completed = capture_stack_list(&region, |token| match token {
        None => Ok::<_, StackListSourceError<&str>>(first_page.clone()),
        Some("next-page") => Err(StackListSourceError::Request("service unavailable")),
        Some(_) => Err(StackListSourceError::Interrupted),
    });

    assert_eq!(completed.coverage().state(), CoverageState::Failed);
    assert_eq!(
        completed.coverage().coverage_class(),
        CoverageClass::Unreadable
    );
    assert_eq!(
        completed.coverage().reason_code(),
        ReasonCode::SourceUnreadable
    );
    assert_eq!(completed.records().count(), 0);
    assert!(matches!(
        completed.failure(),
        Some(StackListCaptureFailure::Request("service unavailable"))
    ));
    assert_eq!(successful.coverage().state(), CoverageState::Complete);
    assert_eq!(successful.records().count(), 2);

    let interrupted = capture_stack_list(&region, |token| match token {
        None => Ok::<_, StackListSourceError<&str>>(first_page.clone()),
        Some("next-page") => Err(StackListSourceError::Interrupted),
        Some(_) => Err(StackListSourceError::Request("unexpected token")),
    });
    assert_eq!(interrupted.coverage().state(), CoverageState::Failed);
    assert_eq!(
        interrupted.coverage().coverage_class(),
        CoverageClass::Partial
    );
    assert_eq!(
        interrupted.coverage().reason_code(),
        ReasonCode::PartialCoverage
    );
    assert_eq!(interrupted.records().count(), 0);
    assert!(matches!(
        interrupted.failure(),
        Some(StackListCaptureFailure::Interrupted)
    ));
    Ok(())
}

#[test]
fn absent_request_maps_to_unobserved_not_a_negative_result() -> Result<(), Box<dyn Error>> {
    let region = regional()?;
    let result = classify_stack_coverage(&region, StackListEvidence::NotRequested);

    assert_eq!(result.state(), CoverageState::Unobserved);
    assert_eq!(result.coverage_class(), CoverageClass::NoCoverage);
    assert_eq!(result.reason_code(), ReasonCode::FieldAbsent);
    Ok(())
}

#[test]
fn unsupported_region_cannot_publish_empty_coverage_or_start_a_fetch() -> Result<(), Box<dyn Error>>
{
    let region = Region::parse("us-west-99")?;
    let classified =
        classify_stack_coverage(&region, succeeded(PaginationOutcome::Exhausted, 1, &[]));
    assert_eq!(classified.state(), CoverageState::Failed);
    assert_eq!(classified.reason_code(), ReasonCode::PartialCoverage);
    let mut fetched = false;
    let result = capture_stack_list::<(), _>(&region, |_| {
        fetched = true;
        Ok(json!({"StackSummaries": []}))
    });
    assert!(!fetched);
    assert!(matches!(
        result.failure(),
        Some(StackListCaptureFailure::InvalidRegion)
    ));
    assert_eq!(result.coverage(), &classified);
    assert_eq!(result.records().next(), None);
    Ok(())
}

#[test]
fn mixed_region_and_invalid_page_counts_fail_closed() -> Result<(), Box<dyn Error>> {
    let region = regional()?;
    let other_region = Region::parse("us-west-2")?;
    let mixed = [stack(&region, "east")?, stack(&other_region, "west")?];
    let reversed = [stack(&other_region, "west")?, stack(&region, "east")?];
    let empty = [];
    let global = Region::Global;
    let global_result =
        classify_stack_coverage(&global, succeeded(PaginationOutcome::Exhausted, 1, &empty));
    assert_eq!(global_result.state(), CoverageState::Failed);
    assert_eq!(global_result.coverage_class(), CoverageClass::Partial);
    assert_eq!(global_result.reason_code(), ReasonCode::PartialCoverage);

    for evidence in [
        succeeded(PaginationOutcome::Exhausted, 0, &empty),
        succeeded(
            PaginationOutcome::Exhausted,
            MAX_STACK_LIST_PAGES + 1,
            &empty,
        ),
        succeeded(PaginationOutcome::Unknown, 1, &empty),
        succeeded(PaginationOutcome::Exhausted, 1, &mixed),
        succeeded(PaginationOutcome::Exhausted, 1, &reversed),
    ] {
        let result = classify_stack_coverage(&region, evidence);
        assert_eq!(result.state(), CoverageState::Failed);
        assert_eq!(result.coverage_class(), CoverageClass::Partial);
        assert_eq!(result.reason_code(), ReasonCode::PartialCoverage);
    }
    Ok(())
}

#[test]
fn exact_page_and_record_limits_are_admitted_and_adjacent_values_rejected()
-> Result<(), Box<dyn Error>> {
    let region = regional()?;
    let no_records = [];
    let at_page_limit = classify_stack_coverage(
        &region,
        succeeded(
            PaginationOutcome::Exhausted,
            MAX_STACK_LIST_PAGES,
            &no_records,
        ),
    );
    let above_page_limit = classify_stack_coverage(
        &region,
        succeeded(
            PaginationOutcome::Exhausted,
            MAX_STACK_LIST_PAGES + 1,
            &no_records,
        ),
    );
    let below_page_limit = classify_stack_coverage(
        &region,
        succeeded(
            PaginationOutcome::Exhausted,
            MAX_STACK_LIST_PAGES.saturating_sub(1),
            &no_records,
        ),
    );
    assert_eq!(at_page_limit.state(), CoverageState::Complete);
    assert_eq!(below_page_limit.state(), CoverageState::Complete);
    assert_eq!(above_page_limit.state(), CoverageState::Failed);

    let record = stack(&region, "single")?;
    let record_limit = usize::try_from(MAX_STACK_LIST_RECORDS)?;
    let below_record_limit = record_limit - 1;
    let above_record_limit = usize::try_from(MAX_STACK_LIST_RECORDS + 1)?;
    let mut records = vec![record; above_record_limit];
    let above_record_limit_result = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Exhausted, 100, &records),
    );
    assert_eq!(above_record_limit_result.state(), CoverageState::Failed);
    assert_eq!(
        above_record_limit_result.coverage_class(),
        CoverageClass::Partial
    );
    assert_eq!(
        above_record_limit_result.reason_code(),
        ReasonCode::PartialCoverage
    );

    records.truncate(record_limit);
    for (size, expected) in [
        (18_724, CoverageState::Complete),
        (18_725, CoverageState::Failed),
        (100_000, CoverageState::Failed),
    ] {
        let rows = records.get(..size).ok_or("missing page boundary fixture")?;
        let summary =
            classify_stack_coverage(&region, succeeded(PaginationOutcome::Exhausted, 1, rows));
        assert_eq!(summary.state(), expected);
    }
    let at_record_limit = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Exhausted, 100, &records),
    );
    assert_eq!(at_record_limit.state(), CoverageState::Complete);

    records.truncate(below_record_limit);
    assert_eq!(records.len(), below_record_limit);
    let below_record_limit_result = classify_stack_coverage(
        &region,
        succeeded(PaginationOutcome::Exhausted, 100, &records),
    );
    assert_eq!(below_record_limit_result.state(), CoverageState::Complete);
    Ok(())
}

proptest! {
    #[test]
    fn only_successful_exhausted_bounded_region_consistent_lists_are_complete(
        pages in prop_oneof![
            Just(0u32),
            Just(1),
            Just(MAX_STACK_LIST_PAGES),
            Just(MAX_STACK_LIST_PAGES.saturating_add(1)),
            2u32..MAX_STACK_LIST_PAGES,
        ],
        records in 0usize..=16,
        in_region in any::<bool>(),
    ) {
        let region = match Region::parse("us-east-1") {
            Ok(region) => region,
            Err(error) => return Err(TestCaseError::fail(format!("valid region fixture failed: {error}"))),
        };
        let other_region = match Region::parse("us-west-2") {
            Ok(resolved_region) => resolved_region,
            Err(error) => return Err(TestCaseError::fail(format!("valid region fixture failed: {error}"))),
        };
        let stack_results = (0..records).map(|index| {
            if in_region {
                stack(&region, &format!("stack{index}"))
            } else {
                stack(&other_region, &format!("stack{index}"))
            }
        });
        let stacks: Vec<_> = match stack_results.collect::<Result<_, _>>() {
            Ok(stacks) => stacks,
            Err(error) => return Err(TestCaseError::fail(format!("valid stack fixture failed: {error}"))),
        };
        let accepted = classify_stack_coverage(
            &region,
            succeeded(PaginationOutcome::Exhausted, pages, &stacks),
        );
        let repeated = classify_stack_coverage(
            &region,
            succeeded(PaginationOutcome::Exhausted, pages, &stacks),
        );
        let rejected = classify_stack_coverage(
            &region,
            succeeded(PaginationOutcome::Truncated, pages, &stacks),
        );
        let unknown = classify_stack_coverage(
            &region,
            succeeded(PaginationOutcome::Unknown, pages, &stacks),
        );
        let expected_complete = pages > 0
            && pages <= MAX_STACK_LIST_PAGES
            && (records == 0 || in_region);
        let (expected_state, expected_class, expected_reason) = if expected_complete {
            (CoverageState::Complete, CoverageClass::Fresh, ReasonCode::None)
        } else {
            (CoverageState::Failed, CoverageClass::Partial, ReasonCode::PartialCoverage)
        };
        prop_assert_eq!(accepted.state(), expected_state);
        prop_assert_eq!(accepted.coverage_class(), expected_class);
        prop_assert_eq!(accepted.reason_code(), expected_reason);
        prop_assert_eq!(repeated, accepted);
        prop_assert_eq!(rejected.state(), CoverageState::Failed);
        prop_assert_eq!(rejected.coverage_class(), CoverageClass::Partial);
        prop_assert_eq!(rejected.reason_code(), ReasonCode::PartialCoverage);
        prop_assert_eq!(unknown.state(), CoverageState::Failed);
        prop_assert_eq!(unknown.coverage_class(), CoverageClass::Partial);
        prop_assert_eq!(unknown.reason_code(), ReasonCode::PartialCoverage);
    }
}
