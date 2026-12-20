//! AIR16 shared PDF decision assertions, included by both proof roots
//! (`proofID.rs` and `assessment_air16_pdf.rs`) via `#[path]`.
//!
//! The verus! block below is moved verbatim from proofID.rs (the PDF
//! section, proofID.rs lines 88–233) — no copied or weakened assertions.
//! Each root supplies its own `pdf_decision` module (the real production
//! `crates/assessment/src/report/pdf/decision.rs` by #[path]) and its own
//! `evidence::status` visibility before including this module.

#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
use crate::pdf_decision;

#[cfg(inventory_verus)]
use crate::evidence::status::SectionStatus;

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
