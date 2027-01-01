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

use inventory_assessment::evidence::view::AssessmentView;
use inventory_assessment::report::delivery::bounds::{
    BoundedReport, BoundsError, OutputLimits, RenderError, prepare_view_summary, render_bounded,
};
use proptest::prelude::*;

fn empty_view() -> AssessmentView<'static> {
    inventory_assessment::evidence::view::ViewBuilder::new().finish()
}

fn view_renderer<'a>(
    view: &AssessmentView<'a>,
    output: &mut BoundedReport,
) -> Result<(), BoundsError> {
    output.reserve_file()?;
    output.write_chunk(b"report sections=")?;
    output.write_chunk(if view.sections().is_empty() {
        b"0"
    } else {
        b"1+"
    })?;
    output.finish_file()
}

#[test]
fn bounded_consumer_approves_report_chunks_at_both_exact_limits() {
    let view = empty_view();
    let result = render_bounded(&view, OutputLimits::new(17, 1), view_renderer);
    let prepared = result.as_ref().ok();
    assert_eq!(
        prepared.map(|report| (
            report.plan().expected_bytes(),
            report.plan().file_count(),
            report.file(0),
        )),
        Some((17, 1, Some(b"report sections=0".as_slice())))
    );
    assert_eq!(
        result.map(|report| (report.plan().expected_bytes(), report.plan().file_count())),
        Ok((17, 1))
    );
}

#[test]
fn bounded_consumer_rejects_oversize_after_valid_plan_without_stale_content() {
    let view = empty_view();
    let accepted = render_bounded(&view, OutputLimits::new(17, 1), view_renderer);
    assert!(accepted.is_ok());
    let rejected = render_bounded(&view, OutputLimits::new(16, 1), view_renderer);
    assert_eq!(
        rejected,
        Err(RenderError::Bounds(BoundsError::ByteLimitExceeded {
            actual: 17,
            limit: 16,
        }))
    );
    let recovered = render_bounded(&view, OutputLimits::new(17, 1), view_renderer);
    let recovered_ref = recovered.as_ref().ok();
    assert_eq!(
        recovered_ref.map(|report| (
            report.plan().expected_bytes(),
            report.plan().file_count(),
            report.file(0),
        )),
        Some((17, 1, Some(b"report sections=0".as_slice())))
    );
}

#[test]
fn renderer_cannot_suppress_recorded_bounds_failure() {
    fn ignore_chunk_error(
        _view: &AssessmentView<'_>,
        output: &mut BoundedReport,
    ) -> Result<(), &'static str> {
        output.reserve_file().map_err(|_| "reserve")?;
        assert_eq!(
            output.write_chunk(b"four"),
            Err(BoundsError::ByteLimitExceeded {
                actual: 4,
                limit: 3,
            })
        );
        Ok(())
    }

    let view = empty_view();
    assert_eq!(
        render_bounded(&view, OutputLimits::new(3, 1), ignore_chunk_error),
        Err(RenderError::Bounds(BoundsError::ByteLimitExceeded {
            actual: 4,
            limit: 3,
        }))
    );
}

#[test]
fn renderer_errors_are_preserved_without_bounds_failure() {
    fn named_error(
        _view: &AssessmentView<'_>,
        _output: &mut BoundedReport,
    ) -> Result<(), &'static str> {
        Err("renderer failure")
    }

    let view = empty_view();
    assert_eq!(
        render_bounded(&view, OutputLimits::new(3, 1), named_error),
        Err(RenderError::Renderer("renderer failure"))
    );
}

#[test]
fn public_api_and_production_consumer_share_exact_chunk_contract() {
    let content = [b"abc".as_slice(), b"de".as_slice()];
    let exact = inventory_assessment::report::delivery::bounds::plan_delivery(
        &content,
        OutputLimits::new(5, 2),
    );
    let plan = exact.as_ref().ok();
    assert_eq!(
        plan.map(|item_plan| (item_plan.expected_bytes(), item_plan.file_count())),
        Some((5, 2))
    );
    assert_eq!(
        exact.map(|item_plan| (item_plan.expected_bytes(), item_plan.file_count())),
        Ok((5, 2))
    );
    let over = inventory_assessment::report::delivery::bounds::plan_delivery(
        &content,
        OutputLimits::new(4, 2),
    );
    assert_eq!(
        over,
        Err(BoundsError::ByteLimitExceeded {
            actual: 5,
            limit: 4,
        })
    );
    let too_many = inventory_assessment::report::delivery::bounds::plan_delivery(
        &content,
        OutputLimits::new(5, 1),
    );
    assert_eq!(
        too_many,
        Err(BoundsError::FileLimitExceeded {
            actual: 2,
            limit: 1,
        })
    );
}

#[test]
fn file_count_is_admitted_before_opening_second_file() {
    let mut output = BoundedReport::new(OutputLimits::new(8, 1));
    assert_eq!(output.reserve_file(), Ok(()));
    assert_eq!(output.write_chunk(b"ok"), Ok(()));
    assert_eq!(output.finish_file(), Ok(()));
    assert_eq!(
        output.reserve_file(),
        Err(BoundsError::FileLimitExceeded {
            actual: 2,
            limit: 1,
        })
    );
    assert_eq!(
        output.finish(),
        Err(BoundsError::FileLimitExceeded {
            actual: 2,
            limit: 1,
        })
    );
}

#[test]
fn public_summary_caller_preserves_unknown_empty_view_without_false_green() {
    let view = empty_view();
    let result = prepare_view_summary(&view, OutputLimits::new(256, 1));
    let prepared = result.as_ref().ok();
    assert_eq!(
        prepared.and_then(|report| report.file(0)),
        Some(
            b"Assessment summary\nSections: 0\nStatus: unknown (no sections reported)\n".as_slice()
        )
    );
    assert_eq!(
        prepared.map(|report| (report.plan().expected_bytes(), report.plan().file_count())),
        Some((70, 1))
    );
}

#[test]
fn public_summary_rejects_file_limit_after_a_valid_result() {
    let view = empty_view();
    let accepted = prepare_view_summary(&view, OutputLimits::new(70, 1));
    let previous = accepted.as_ref().ok();
    let expected =
        b"Assessment summary\nSections: 0\nStatus: unknown (no sections reported)\n".as_slice();
    assert_eq!(previous.and_then(|report| report.file(0)), Some(expected));
    assert_eq!(
        prepare_view_summary(&view, OutputLimits::new(70, 0)),
        Err(BoundsError::FileLimitExceeded {
            actual: 1,
            limit: 0
        })
    );
    assert_eq!(previous.and_then(|report| report.file(0)), Some(expected));
    assert_eq!(
        prepare_view_summary(&view, OutputLimits::new(70, 1))
            .as_ref()
            .ok()
            .and_then(|report| report.file(0)),
        Some(expected)
    );
}

#[test]
fn public_summary_write_failure_keeps_previous_report_and_recovers() {
    let view = empty_view();
    let accepted = prepare_view_summary(&view, OutputLimits::new(70, 1));
    let previous = accepted.as_ref().ok();
    let expected =
        b"Assessment summary\nSections: 0\nStatus: unknown (no sections reported)\n".as_slice();
    assert_eq!(previous.and_then(|report| report.file(0)), Some(expected));

    let rejected = prepare_view_summary(&view, OutputLimits::new(69, 1));
    assert_eq!(
        rejected,
        Err(BoundsError::ByteLimitExceeded {
            actual: 70,
            limit: 69
        })
    );
    assert_eq!(previous.and_then(|report| report.file(0)), Some(expected));

    let recovered = prepare_view_summary(&view, OutputLimits::new(70, 1));
    assert_eq!(
        recovered.as_ref().ok().and_then(|report| report.file(0)),
        Some(expected)
    );
}

#[test]
fn zero_byte_report_and_positive_over_zero_are_distinct() {
    assert_eq!(
        inventory_assessment::report::delivery::bounds::plan_delivery(
            &[],
            OutputLimits::new(1_099_511_627_777, 0),
        ),
        Err(BoundsError::InvalidLimits)
    );
    let one_empty_file = [b"".as_slice()];
    assert_eq!(
        inventory_assessment::report::delivery::bounds::plan_delivery(
            &one_empty_file,
            OutputLimits::new(0, 0),
        ),
        Err(BoundsError::FileLimitExceeded {
            actual: 1,
            limit: 0,
        })
    );
    let no_files = [];
    assert_eq!(
        inventory_assessment::report::delivery::bounds::plan_delivery(
            &no_files,
            OutputLimits::new(0, 0),
        )
        .map(|plan| (plan.expected_bytes(), plan.file_count())),
        Ok((0, 0))
    );
    let one_positive_file = [b"x".as_slice()];
    assert_eq!(
        inventory_assessment::report::delivery::bounds::plan_delivery(
            &one_positive_file,
            OutputLimits::new(0, 1),
        ),
        Err(BoundsError::ByteLimitExceeded {
            actual: 1,
            limit: 0
        })
    );
    let mut empty = BoundedReport::new(OutputLimits::new(0, 1));
    assert_eq!(empty.reserve_file(), Ok(()));
    assert_eq!(empty.finish_file(), Ok(()));
    assert_eq!(
        empty
            .finish()
            .map(|report| (report.plan().expected_bytes(), report.plan().file_count())),
        Ok((0, 1))
    );

    let mut positive = BoundedReport::new(OutputLimits::new(0, 1));
    assert_eq!(positive.reserve_file(), Ok(()));
    assert_eq!(
        positive.write_chunk(b"x"),
        Err(BoundsError::ByteLimitExceeded {
            actual: 1,
            limit: 0,
        })
    );
}

proptest! {
    #[test]
    fn chunk_admission_preserves_exact_prefix_and_never_exceeds_limit(
        limit in 0usize..=128,
        used in 0usize..=128,
        incoming in 0usize..=128,
    ) {
        let max_bytes = match u128::try_from(limit) {
            Ok(max_bytes) => max_bytes,
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        };
        let mut output = BoundedReport::new(OutputLimits::new(max_bytes, 1));
        prop_assert_eq!(output.reserve_file(), Ok(()));
        let initial = vec![0xA5; used.min(limit)];
        prop_assert_eq!(output.write_chunk(&initial), Ok(()));
        let chunk = vec![0x5A; incoming];
        let result = output.write_chunk(&chunk);
        let expected_total = used.min(limit).checked_add(incoming);
        let expected_bytes = match expected_total.and_then(|total| u128::try_from(total).ok()) {
            Some(total) => total,
            None => return Err(TestCaseError::fail("bounded test sizes overflow")),
        };
        let expected_fits = expected_total.is_some_and(|total| total <= limit);
        prop_assert_eq!(result.is_ok(), expected_fits);
        if expected_fits {
            prop_assert_eq!(output.finish_file(), Ok(()));
            let report = match output.finish() {
                Ok(report) => report,
                Err(error) => return Err(TestCaseError::fail(format!("finish failed: {error}"))),
            };
            let mut expected_output = initial;
            expected_output.extend_from_slice(&chunk);
            prop_assert_eq!(report.file(0), Some(expected_output.as_slice()));
            prop_assert_eq!(report.plan().expected_bytes(), expected_bytes);
            prop_assert!(report.plan().expected_bytes() <= max_bytes);
        } else {
            let is_byte_limit = matches!(result, Err(BoundsError::ByteLimitExceeded { .. }));
            prop_assert!(is_byte_limit, "over-limit chunks return a typed byte-limit error");
            prop_assert_eq!(output.finish(), Err(BoundsError::ByteLimitExceeded {
                actual: expected_bytes,
                limit: max_bytes,
            }));
        }
    }
}
