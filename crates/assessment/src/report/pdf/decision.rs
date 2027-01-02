use crate::evidence::status::SectionStatus;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub enum DocumentStatusCode {
    NoData,
    EmptySelection,
    EmptyResult,
    Complete,
    Partial,
    Failed,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub(crate) enum ReportInputDecision {
    Ready,
    PresentationMismatch,
    ActionPlanMismatch,
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn limits_valid_spec(bytes: usize, pages: usize, findings: usize) -> bool {
        1024 <= bytes <= 2 * 1024 * 1024 && 1 <= pages <= 64 && 1 <= findings <= 128
    }

    pub open spec fn page_count_fits_spec(count: usize, limit: usize) -> bool {
        count <= limit && limit <= 64
    }

    pub open spec fn field_fits_spec(length: usize, limit: usize) -> bool {
        length <= limit
    }

    pub open spec fn xref_size_fits_spec(size: usize, bytes: usize) -> bool {
        2 <= size && size <= bytes && size <= 132
    }

    pub open spec fn pdf_structure_is_present_spec(
        has_header: bool,
        has_cross_reference: bool,
        has_trailer: bool,
        has_end_marker: bool,
    ) -> bool {
        has_header && has_cross_reference && has_trailer && has_end_marker
    }

    pub open spec fn section_is_unavailable_spec(status: SectionStatus) -> bool {
        crate::evidence::status::section_is_unavailable(status)
    }

    pub open spec fn section_is_complete_spec(
        status: SectionStatus,
        coverage_complete: bool,
        has_unknowns: bool,
    ) -> bool {
        crate::evidence::status::section_is_complete(status)
            && coverage_complete
            && !has_unknowns
    }

    pub open spec fn model_status_spec(
        rejected_evidence: bool,
        has_data: bool,
        has_sections: bool,
        has_unavailable_section: bool,
        all_sections_complete: bool,
        rows: usize,
    ) -> DocumentStatusCode {
        if rejected_evidence { DocumentStatusCode::Failed }
        else if !has_data { DocumentStatusCode::NoData }
        else if !has_sections { DocumentStatusCode::EmptySelection }
        else if has_unavailable_section { DocumentStatusCode::Failed }
        else if !all_sections_complete { DocumentStatusCode::Partial }
        else if rows == 0 { DocumentStatusCode::EmptyResult }
        else { DocumentStatusCode::Complete }
    }

    pub(crate) open spec fn model_report_input_decision_spec(
        presentation_matches_view: bool,
        action_plan_matches_view: bool,
    ) -> ReportInputDecision {
        if !presentation_matches_view { ReportInputDecision::PresentationMismatch }
        else if !action_plan_matches_view { ReportInputDecision::ActionPlanMismatch }
        else { ReportInputDecision::Ready }
    }
}

#[cfg_attr(flux, flux::sig(fn(bytes: usize, pages: usize, findings: usize) -> bool[
    1024 <= bytes && bytes <= 2 * 1024 * 1024 && 1 <= pages && pages <= 64 && 1 <= findings && findings <= 128
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == limits_valid_spec(bytes, pages, findings)))]
pub(crate) fn limits_valid(bytes: usize, pages: usize, findings: usize) -> bool {
    matches!(bytes, 1024..=2_097_152) && matches!(pages, 1..=64) && matches!(findings, 1..=128)
}

#[cfg_attr(flux, flux::sig(fn(count: usize, limit: usize) -> bool[count <= limit && limit <= 64]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == page_count_fits_spec(count, limit)))]
pub(crate) fn page_count_fits(count: usize, limit: usize) -> bool {
    count <= limit && limit <= 64
}

#[cfg_attr(flux, flux::sig(fn(
    presentation_matches_view: bool,
    action_plan_matches_view: bool,
) -> ReportInputDecision[
    if !presentation_matches_view { ReportInputDecision::PresentationMismatch }
    else if !action_plan_matches_view { ReportInputDecision::ActionPlanMismatch }
    else { ReportInputDecision::Ready }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == model_report_input_decision_spec(
    presentation_matches_view, action_plan_matches_view,
)))]
pub(crate) fn report_input_decision(
    presentation_matches_view: bool,
    action_plan_matches_view: bool,
) -> ReportInputDecision {
    if !presentation_matches_view {
        ReportInputDecision::PresentationMismatch
    } else if !action_plan_matches_view {
        ReportInputDecision::ActionPlanMismatch
    } else {
        ReportInputDecision::Ready
    }
}

#[cfg_attr(flux, flux::sig(fn(length: usize, limit: usize) -> bool[length <= limit]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == field_fits_spec(length, limit)))]
pub(crate) fn field_fits(length: usize, limit: usize) -> bool {
    length <= limit
}

#[cfg_attr(flux, flux::sig(fn(size: usize, bytes: usize) -> bool[2 <= size && size <= bytes && size <= 132]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(fits => ensures fits == xref_size_fits_spec(size, bytes)))]
pub(crate) fn xref_size_fits(size: usize, bytes: usize) -> bool {
    2 <= size && size <= bytes && size <= 132
}

#[cfg_attr(flux, flux::sig(fn(
    header: bool, cross_reference: bool, trailer: bool, end_marker: bool,
) -> bool[header && cross_reference && trailer && end_marker]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == pdf_structure_is_present_spec(header, cross_reference, trailer, end_marker)))]
pub(crate) fn pdf_structure_is_present(
    header: bool,
    cross_reference: bool,
    trailer: bool,
    end_marker: bool,
) -> bool {
    header && cross_reference && trailer && end_marker
}

#[cfg_attr(flux, flux::sig(fn(status: SectionStatus) -> bool[status == SectionStatus::Unavailable]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(value => ensures value == section_is_unavailable_spec(status)))]
pub(crate) fn section_is_unavailable(status: SectionStatus) -> bool {
    crate::evidence::status::section_is_unavailable_runtime(status)
}

#[cfg_attr(flux, flux::sig(fn(status: SectionStatus, coverage_complete: bool, has_unknowns: bool) -> bool[
    status == SectionStatus::Complete && coverage_complete && !has_unknowns
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(value => ensures value == section_is_complete_spec(status, coverage_complete, has_unknowns)))]
pub(crate) fn section_is_complete(
    status: SectionStatus,
    coverage_complete: bool,
    has_unknowns: bool,
) -> bool {
    crate::evidence::status::section_is_complete_runtime(status)
        && coverage_complete
        && !has_unknowns
}

#[cfg_attr(flux, flux::sig(fn(
    rejected_evidence: bool,
    has_data: bool,
    has_sections: bool,
    has_unavailable_section: bool,
    all_sections_complete: bool,
    rows: usize,
) -> DocumentStatusCode[
    if rejected_evidence { DocumentStatusCode::Failed }
    else if !has_data { DocumentStatusCode::NoData }
    else if !has_sections { DocumentStatusCode::EmptySelection }
    else if has_unavailable_section { DocumentStatusCode::Failed }
    else if !all_sections_complete { DocumentStatusCode::Partial }
    else if rows == 0 { DocumentStatusCode::EmptyResult }
    else { DocumentStatusCode::Complete }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(code => ensures code == model_status_spec(
    rejected_evidence, has_data, has_sections, has_unavailable_section, all_sections_complete, rows,
)))]
pub(crate) fn document_status_from_facts(
    rejected_evidence: bool,
    has_data: bool,
    has_sections: bool,
    has_unavailable_section: bool,
    all_sections_complete: bool,
    rows: usize,
) -> DocumentStatusCode {
    match (
        rejected_evidence,
        has_data,
        has_sections,
        has_unavailable_section,
        all_sections_complete,
        rows == 0,
    ) {
        (true, ..) => DocumentStatusCode::Failed,
        (_, false, ..) => DocumentStatusCode::NoData,
        (_, _, false, ..) => DocumentStatusCode::EmptySelection,
        (_, _, _, true, ..) => DocumentStatusCode::Failed,
        (_, _, _, _, false, _) => DocumentStatusCode::Partial,
        (_, _, _, _, _, true) => DocumentStatusCode::EmptyResult,
        _ => DocumentStatusCode::Complete,
    }
}
