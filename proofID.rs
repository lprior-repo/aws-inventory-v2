#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/prices/p08/decision.rs"]
mod p08_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn capacity_dimensions_do_not_alias_requests() {
        let concurrency = p08_decision::indexed_unit_spec("Concurrency");
        let cache = p08_decision::indexed_unit_spec("Cache");
        let inference = p08_decision::indexed_unit_spec("Inference");
        let database = p08_decision::indexed_unit_spec("DatabaseThroughput");
        let requests = p08_decision::indexed_unit_spec("Requests");
        let unknown = p08_decision::indexed_unit_spec("Quantum");
        let concurrency_dimension = p08_decision::capacity_dimension_spec(concurrency);
        let cache_dimension = p08_decision::capacity_dimension_spec(cache);
        let inference_dimension = p08_decision::capacity_dimension_spec(inference);
        let database_dimension = p08_decision::capacity_dimension_spec(database);
        let request_dimension = p08_decision::capacity_dimension_spec(requests);
        let unknown_dimension = p08_decision::capacity_dimension_spec(unknown);
        assert(concurrency_dimension == Some(p08_decision::CapacityDimension::Concurrency));
        assert(cache_dimension == Some(p08_decision::CapacityDimension::Cache));
        assert(inference_dimension == Some(p08_decision::CapacityDimension::Inference));
        assert(database_dimension == Some(p08_decision::CapacityDimension::DatabaseThroughput));
        assert(request_dimension == None);
        assert(unknown_dimension == None);
    }

    fn capacity_factor_one_hour_doubles_exactly(units: i128)
        requires 0 <= units && units <= i128::MAX / 7_200,
    {
        let one = p08_decision::capacity_quantity_spec(units, 3_600, 1, 1);
        let two = p08_decision::capacity_quantity_spec(units * 2, 3_600, 1, 1);
        assert(one == Ok(units));
        assert(two == Ok(units * 2));
    }

    fn capacity_rejects_nonpositive_conversion_factors(units: i128)
        requires units >= 0,
    {
        let zero_numerator = p08_decision::capacity_quantity_spec(units, 3_600, 0, 1);
        let zero_denominator = p08_decision::capacity_quantity_spec(units, 3_600, 1, 0);
        assert(zero_numerator == Err(p08_decision::ConversionError::InvalidFactor));
        assert(zero_denominator == Err(p08_decision::ConversionError::InvalidFactor));
    }

    fn capacity_exact_fractional_time_conserves(units: i128)
        requires 0 <= units && units <= i128::MAX / 3_600,
    {
        let half_hour = p08_decision::capacity_quantity_spec(units, 1_800, 2, 1);
        let full_hour = p08_decision::capacity_quantity_spec(units, 3_600, 1, 1);
        assert(half_hour == Ok(units));
        assert(full_hour == Ok(units));
    }

    fn capacity_exact_one_second_boundary_is_preserved() {
        let quantity = p08_decision::capacity_quantity_spec(10_000_000_000, 1, 3_600, 1);
        assert(quantity == Ok(10_000_000_000));
    }

    fn capacity_rejects_inexact_thresholds() {
        let small = p08_decision::capacity_quantity_spec(1, 1, 1, 1);
        let boundary = p08_decision::capacity_quantity_spec(10_000_000_000, 1, 1, 1);
        assert(small == Err(p08_decision::ConversionError::Inexact));
        assert(boundary == Err(p08_decision::ConversionError::Inexact));
    }

    fn capacity_half_hour_with_double_conversion_is_exact() {
        let quantity = p08_decision::capacity_quantity_spec(10_000_000_000, 1_800, 2, 1);
        assert(quantity == Ok(10_000_000_000));
    }

    fn executable_conversion_matches_spec(units: i128)
        requires 0 <= units && units <= i128::MAX / 3_600,
    {
        let actual = p08_decision::capacity_quantity(units, 3_600, 1, 1);
        assert(actual == p08_decision::capacity_quantity_spec(units, 3_600, 1, 1));
    }
}

#[path = "crates/assessment/src/report/pdf/decision.rs"]
mod pdf_decision;

#[cfg(inventory_verus)]
use evidence::status::SectionStatus;

#[cfg(inventory_verus)]
verus! {
    fn valid_limits_are_accepted(bytes: usize, pages: usize, findings: usize) -> (valid: bool)
        requires 1024 <= bytes <= 2 * 1024 * 1024, 1 <= pages <= 64, 1 <= findings <= 128,
        ensures valid == pdf_decision::limits_valid_spec(bytes, pages, findings),
    {
        pdf_decision::limits_valid(bytes, pages, findings)
    }

    fn oversized_page_count_is_rejected(count: usize, limit: usize) -> (rejected: bool)
        requires count > limit, limit <= 64,
        ensures rejected == !pdf_decision::page_count_fits_spec(count, limit),
    {
        !pdf_decision::page_count_fits(count, limit)
    }

    fn oversized_field_is_rejected(length: usize, limit: usize) -> (rejected: bool)
        requires length > limit,
        ensures rejected == !pdf_decision::field_fits_spec(length, limit),
    {
        !pdf_decision::field_fits(length, limit)
    }

    fn invalid_xref_size_is_rejected(size: usize, bytes: usize) -> (rejected: bool)
        requires size < 2 || size > bytes || size > 132,
        ensures rejected == !pdf_decision::xref_size_fits_spec(size, bytes),
    {
        !pdf_decision::xref_size_fits(size, bytes)
    }

    fn missing_pdf_structure_is_rejected(
        header: bool,
        cross_reference: bool,
        trailer: bool,
        end_marker: bool,
    ) -> (rejected: bool)
        requires !header || !cross_reference || !trailer || !end_marker,
        ensures rejected == !pdf_decision::pdf_structure_is_present_spec(header, cross_reference, trailer, end_marker),
    {
        !pdf_decision::pdf_structure_is_present(header, cross_reference, trailer, end_marker)
    }

    fn lifecycle_failure_preserves_complete_status() -> (code: pdf_decision::DocumentStatusCode)
        ensures code == pdf_decision::DocumentStatusCode::Complete,
    {
        pdf_decision::document_status_from_facts(false, true, true, false, true, 1)
    }

    fn rejected_evidence_maps_to_failed_status(rows: usize) -> (code: pdf_decision::DocumentStatusCode)
        ensures code == pdf_decision::DocumentStatusCode::Failed,
    {
        pdf_decision::document_status_from_facts(true, true, true, false, true, rows)
    }

    fn rejected_evidence_precedes_empty_selection(rows: usize) -> (code: pdf_decision::DocumentStatusCode)
        ensures code == pdf_decision::DocumentStatusCode::Failed,
    {
        pdf_decision::document_status_from_facts(true, false, false, false, false, rows)
    }

    fn production_partial_status_is_partial(rows: usize) -> (code: pdf_decision::DocumentStatusCode)
        ensures code == pdf_decision::DocumentStatusCode::Partial,
    {
        pdf_decision::document_status_from_facts(false, true, true, false, false, rows)
    }

    fn action_plan_mismatch_is_rejected_by_production_decision() -> (decision: pdf_decision::ReportInputDecision)
        ensures decision == pdf_decision::ReportInputDecision::ActionPlanMismatch,
    {
        pdf_decision::report_input_decision(true, false)
    }

    fn presentation_mismatch_precedes_stale_action_plan() -> (decision: pdf_decision::ReportInputDecision)
        ensures decision == pdf_decision::ReportInputDecision::PresentationMismatch,
    {
        pdf_decision::report_input_decision(false, false)
    }

    fn matching_report_inputs_are_accepted() -> (decision: pdf_decision::ReportInputDecision)
        ensures decision == pdf_decision::ReportInputDecision::Ready,
    {
        pdf_decision::report_input_decision(true, true)
    }

    fn production_empty_selection_status_is_distinct() -> (code: pdf_decision::DocumentStatusCode)
        ensures code == pdf_decision::DocumentStatusCode::EmptySelection,
    {
        pdf_decision::document_status_from_facts(false, true, false, false, false, 0)
    }

    fn production_empty_result_status_is_distinct() -> (code: pdf_decision::DocumentStatusCode)
        ensures code == pdf_decision::DocumentStatusCode::EmptyResult,
    {
        pdf_decision::document_status_from_facts(false, true, true, false, true, 0)
    }

    fn truly_empty_assessment_has_distinct_no_data_status() -> (code: pdf_decision::DocumentStatusCode)
        ensures code == pdf_decision::DocumentStatusCode::NoData,
    {
        pdf_decision::document_status_from_facts(false, false, false, false, false, 0)
    }

    fn empty_template_over_nonempty_data_remains_empty_selection() -> (code: pdf_decision::DocumentStatusCode)
        ensures code == pdf_decision::DocumentStatusCode::EmptySelection,
    {
        pdf_decision::document_status_from_facts(false, true, false, false, false, 0)
    }


    fn production_section_completeness_matches_the_report_fact(
        status: SectionStatus,
        coverage_complete: bool,
        has_unknowns: bool,
    ) -> (value: bool)
        ensures value == pdf_decision::section_is_complete_spec(status, coverage_complete, has_unknowns),
    {
        pdf_decision::section_is_complete(status, coverage_complete, has_unknowns)
    }

    fn unavailable_selection_is_classified_from_real_status(status: SectionStatus) -> (unavailable: bool)
        ensures unavailable == pdf_decision::section_is_unavailable_spec(status),
    {
        pdf_decision::section_is_unavailable(status)
    }

    fn unavailable_section_is_not_complete(coverage_complete: bool, has_unknowns: bool) -> (complete: bool)
        ensures !complete,
    {
        pdf_decision::section_is_complete(
            SectionStatus::Unavailable, coverage_complete, has_unknowns,
        )
    }

    fn complete_result_requires_selected_complete_rows(rows: usize) -> (code: pdf_decision::DocumentStatusCode)
        requires rows > 0,
        ensures code == pdf_decision::DocumentStatusCode::Complete,
    {
        pdf_decision::document_status_from_facts(false, true, true, false, true, rows)
    }

    fn main() {
    }
}
#[path = "crates/assessment/src/maps/aggregation/decision.rs"]
mod aggregation_decision;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_production_threshold_boundaries() -> bool {
    aggregation_decision::verify_threshold_boundaries()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
fn verify_production_grouping_boundaries() -> bool {
    aggregation_decision::verify_grouping_boundaries()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_production_membership_conservation() -> bool {
    let Some(at) = aggregation_decision::production_projection_step(7, 14, 8, 0, false) else {
        return false;
    };
    let Some(below) = aggregation_decision::production_projection_step(3, 11, 8, 0, false) else {
        return false;
    };
    aggregation_decision::production_partition_conserves_members(at, 8)
        && aggregation_decision::production_partition_conserves_members(below, 8)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_production_projection_kernel() -> bool {
    let Some(below) = aggregation_decision::production_projection_step(11, 18, 8, 13, true) else {
        return false;
    };
    let Some(at) = aggregation_decision::production_projection_step(11, 19, 8, 13, false) else {
        return false;
    };
    below.scope_start == 11
        && below.scope_end == 18
        && below.source_start == 11
        && below.source_end == 12
        && below.next_cursor == 12
        && !below.aggregate
        && below.unresolved_summary == 0
        && below.incomplete_coverage
        && at.scope_start == 11
        && at.scope_end == 19
        && at.source_start == 11
        && at.source_end == 19
        && at.next_cursor == 19
        && at.aggregate
        && at.unresolved_summary == 13
        && !at.incomplete_coverage
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_below_threshold_preserves_source_and_unresolved_disposition() -> bool {
    let Some(step) = aggregation_decision::production_projection_step(0, 3, 4, 2, true) else {
        return false;
    };
    !step.aggregate
        && step.scope_start == 0
        && step.scope_end == 3
        && step.source_start == 0
        && step.source_end == 1
        && step.next_cursor == 1
        && step.unresolved_summary == 0
        && step.incomplete_coverage
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_production_projection_cases() -> bool {
    let Some(below) = aggregation_decision::production_projection_step(0, 319, 320, 7, true) else {
        return false;
    };
    let Some(at) = aggregation_decision::production_projection_step(0, 320, 320, 7, true) else {
        return false;
    };
    let Some(above) = aggregation_decision::production_projection_step(0, 321, 320, 7, false)
    else {
        return false;
    };
    below.source_start == 0
        && below.source_end == 1
        && below.next_cursor == 1
        && below.scope_start == 0
        && below.scope_end == 319
        && !below.aggregate
        && below.unresolved_summary == 0
        && below.incomplete_coverage
        && at.source_start == 0
        && at.source_end == 320
        && at.next_cursor == 320
        && at.aggregate
        && at.unresolved_summary == 7
        && at.incomplete_coverage
        && above.source_start == 0
        && above.source_end == 321
        && above.next_cursor == 321
        && above.aggregate
        && above.unresolved_summary == 7
        && !above.incomplete_coverage
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_flux_threshold_boundaries() -> bool {
    aggregation_decision::verify_threshold_boundaries()
        && aggregation_decision::verify_grouping_boundaries()
        && verify_production_projection_kernel()
        && verify_production_projection_cases()
}
