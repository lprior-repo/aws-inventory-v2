use crate::evidence::view::{AssessmentView, SectionStatus, SectionView};

use super::template::{SectionId, Template};

mod decision;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SectionSelectionError {
    #[error("report section {section:?} is unavailable in the assessment view")]
    UnavailableSection { section: SectionId },
    #[error("unable to allocate selected report sections")]
    Allocation,
}

#[derive(Debug, PartialEq)]
pub struct ReportSections<'view, 'data> {
    sections: Vec<&'view SectionView<'data>>,
    coverage: SectionCoverageSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionCoverageSummary {
    total_sections: usize,
    complete_sections: usize,
    partial_sections: usize,
    unavailable_sections: usize,
    unknown_sections: usize,
    is_green: bool,
}

impl SectionCoverageSummary {
    fn from_sections(sections: &[&SectionView<'_>]) -> Self {
        let all_green = sections.iter().all(|section| section.is_green());
        Self {
            total_sections: sections.len(),
            complete_sections: sections
                .iter()
                .filter(|section| section.status() == SectionStatus::Complete)
                .count(),
            partial_sections: sections
                .iter()
                .filter(|section| section.status() == SectionStatus::Partial)
                .count(),
            unavailable_sections: sections
                .iter()
                .filter(|section| section.status() == SectionStatus::Unavailable)
                .count(),
            unknown_sections: sections
                .iter()
                .filter(|section| section.status() == SectionStatus::Unknown)
                .count(),
            is_green: decision::presentation_is_green(!sections.is_empty(), all_green),
        }
    }

    pub fn total_sections(&self) -> usize {
        self.total_sections
    }

    pub fn complete_sections(&self) -> usize {
        self.complete_sections
    }

    pub fn partial_sections(&self) -> usize {
        self.partial_sections
    }

    pub fn unavailable_sections(&self) -> usize {
        self.unavailable_sections
    }

    pub fn unknown_sections(&self) -> usize {
        self.unknown_sections
    }

    pub fn is_green(&self) -> bool {
        self.is_green
    }
}

impl<'view, 'data> ReportSections<'view, 'data> {
    pub fn from_template(
        template: &Template,
        view: &'view AssessmentView<'data>,
    ) -> Result<Self, SectionSelectionError> {
        let sections = select_sections(template, view)?;
        let coverage = SectionCoverageSummary::from_sections(&sections);
        Ok(Self { sections, coverage })
    }

    pub fn sections(&self) -> &[&'view SectionView<'data>] {
        &self.sections
    }

    pub fn coverage(&self) -> SectionCoverageSummary {
        self.coverage
    }

    pub fn is_green(&self) -> bool {
        self.coverage.is_green()
    }
}

pub fn select_sections<'view, 'data>(
    template: &Template,
    view: &'view AssessmentView<'data>,
) -> Result<Vec<&'view SectionView<'data>>, SectionSelectionError> {
    let requested = template.sections();
    if requested.is_empty() {
        return Ok(Vec::new());
    }

    let mut selected = Vec::new();
    selected
        .try_reserve_exact(requested.len())
        .map_err(|_| SectionSelectionError::Allocation)?;

    for section_id in requested {
        let section = view.section(section_id.name());
        let selection_code = match section {
            Some(section) => decision::stage_selected(&mut selected, section),
            None => decision::selection_code(false),
        };
        if selection_code == decision::UNAVAILABLE {
            let publish_code = decision::publish_selected(&mut selected, selection_code);
            if publish_code == decision::UNAVAILABLE {
                return Err(SectionSelectionError::UnavailableSection {
                    section: *section_id,
                });
            }
            return Err(SectionSelectionError::Allocation);
        }
    }

    if decision::publish_selected(&mut selected, decision::selection_code(true))
        == decision::SELECTED
    {
        Ok(selected)
    } else {
        Err(SectionSelectionError::Allocation)
    }
}

#[cfg(test)]
mod tests;
