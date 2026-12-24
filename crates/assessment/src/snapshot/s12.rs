#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    InventoryKeys,
    TagCoverage,
    Authority,
    Scope,
    Edge,
    Retirement,
    Durability,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionOutcome {
    Verified { sql_rows: u64, reopened_rows: u64 },
    Failed,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotSections {
    pub inventory_keys: SectionOutcome,
    pub tag_coverage: SectionOutcome,
    pub authority: SectionOutcome,
    pub scope: SectionOutcome,
    pub edge: SectionOutcome,
    pub retirement: SectionOutcome,
    pub durability: SectionOutcome,
}

impl SnapshotSections {
    pub fn ordered(&self) -> [(Section, SectionOutcome); 7] {
        [
            (Section::InventoryKeys, self.inventory_keys),
            (Section::TagCoverage, self.tag_coverage),
            (Section::Authority, self.authority),
            (Section::Scope, self.scope),
            (Section::Edge, self.edge),
            (Section::Retirement, self.retirement),
            (Section::Durability, self.durability),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    SectionFailed(Section),
    SectionUnverified(Section),
    ReopenMismatch {
        section: Section,
        sql_rows: u64,
        reopened_rows: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishDecision {
    ReplaceFile,
    KeepPreviousFile(Refusal),
}

pub fn decide_publication(sections: &SnapshotSections) -> PublishDecision {
    match sections
        .ordered()
        .into_iter()
        .find_map(|(section, outcome)| refusal(section, outcome))
    {
        None => PublishDecision::ReplaceFile,
        Some(refusal) => PublishDecision::KeepPreviousFile(refusal),
    }
}

fn refusal(section: Section, outcome: SectionOutcome) -> Option<Refusal> {
    match outcome {
        SectionOutcome::Failed => Some(Refusal::SectionFailed(section)),
        SectionOutcome::Unknown => Some(Refusal::SectionUnverified(section)),
        SectionOutcome::Verified {
            sql_rows,
            reopened_rows,
        } if sql_rows != reopened_rows => Some(Refusal::ReopenMismatch {
            section,
            sql_rows,
            reopened_rows,
        }),
        SectionOutcome::Verified { .. } => None,
    }
}
