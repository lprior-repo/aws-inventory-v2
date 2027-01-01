#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    InventoryKeys,
    TagCoverage,
    Authority,
    Scope,
    Edge,
    Retirement,
    Durability,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionOutcome {
    Verified { sql_rows: u64, reopened_rows: u64 },
    Failed,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishDecision {
    ReplaceFile,
    KeepPreviousFile(Refusal),
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result is None == outcome_equal(*outcome),))]
fn refusal(section: Section, outcome: &SectionOutcome) -> Option<Refusal> {
    match *outcome {
        SectionOutcome::Failed => Some(Refusal::SectionFailed(section)),
        SectionOutcome::Unknown => Some(Refusal::SectionUnverified(section)),
        SectionOutcome::Verified {
            sql_rows,
            reopened_rows,
        } => {
            if sql_rows == reopened_rows {
                None
            } else {
                Some(Refusal::ReopenMismatch {
                    section,
                    sql_rows,
                    reopened_rows,
                })
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures (result is ReplaceFile) == all_verified_equal(*sections),))]
#[must_use]
pub fn decide_publication(sections: &SnapshotSections) -> PublishDecision {
    if let Some(found) = refusal(Section::InventoryKeys, &sections.inventory_keys) {
        return PublishDecision::KeepPreviousFile(found);
    }
    if let Some(found) = refusal(Section::TagCoverage, &sections.tag_coverage) {
        return PublishDecision::KeepPreviousFile(found);
    }
    if let Some(found) = refusal(Section::Authority, &sections.authority) {
        return PublishDecision::KeepPreviousFile(found);
    }
    if let Some(found) = refusal(Section::Scope, &sections.scope) {
        return PublishDecision::KeepPreviousFile(found);
    }
    if let Some(found) = refusal(Section::Edge, &sections.edge) {
        return PublishDecision::KeepPreviousFile(found);
    }
    if let Some(found) = refusal(Section::Retirement, &sections.retirement) {
        return PublishDecision::KeepPreviousFile(found);
    }
    match refusal(Section::Durability, &sections.durability) {
        Some(found) => PublishDecision::KeepPreviousFile(found),
        None => PublishDecision::ReplaceFile,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn outcome_equal(outcome: SectionOutcome) -> bool {
        match outcome {
            SectionOutcome::Verified { sql_rows, reopened_rows } => sql_rows == reopened_rows,
            _ => false,
        }
    }

    pub open spec fn all_verified_equal(sections: SnapshotSections) -> bool {
        outcome_equal(sections.inventory_keys)
            && outcome_equal(sections.tag_coverage)
            && outcome_equal(sections.authority)
            && outcome_equal(sections.scope)
            && outcome_equal(sections.edge)
            && outcome_equal(sections.retirement)
            && outcome_equal(sections.durability)
    }
}
