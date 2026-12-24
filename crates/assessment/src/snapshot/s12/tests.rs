use super::{
    PublishDecision, Refusal, Section, SectionOutcome, SnapshotSections, decide_publication,
};

const fn verified(rows: u64) -> SectionOutcome {
    SectionOutcome::Verified {
        sql_rows: rows,
        reopened_rows: rows,
    }
}

const fn all_verified() -> SnapshotSections {
    SnapshotSections {
        inventory_keys: verified(3),
        tag_coverage: verified(0),
        authority: verified(2),
        scope: verified(1),
        edge: verified(5),
        retirement: verified(0),
        durability: verified(1),
    }
}

#[test]
fn all_sections_verified_replaces_the_file() {
    assert_eq!(
        decide_publication(&all_verified()),
        PublishDecision::ReplaceFile
    );
}

#[test]
fn verified_zero_rows_still_publish() {
    let sections = SnapshotSections {
        edge: verified(0),
        retirement: verified(0),
        ..all_verified()
    };
    assert_eq!(decide_publication(&sections), PublishDecision::ReplaceFile);
}

#[test]
fn unknown_section_keeps_previous_file_and_is_not_a_zero() {
    let sections = SnapshotSections {
        edge: SectionOutcome::Unknown,
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::SectionUnverified(Section::Edge))
    );
}

#[test]
fn failed_section_keeps_previous_file() {
    let sections = SnapshotSections {
        durability: SectionOutcome::Failed,
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::SectionFailed(Section::Durability))
    );
}

#[test]
fn reopen_mismatch_keeps_previous_file_with_both_counts() {
    let sections = SnapshotSections {
        inventory_keys: SectionOutcome::Verified {
            sql_rows: 4,
            reopened_rows: 3,
        },
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::ReopenMismatch {
            section: Section::InventoryKeys,
            sql_rows: 4,
            reopened_rows: 3,
        })
    );
}

#[test]
fn earliest_section_in_contract_order_is_reported() {
    let sections = SnapshotSections {
        tag_coverage: SectionOutcome::Failed,
        scope: SectionOutcome::Unknown,
        retirement: SectionOutcome::Failed,
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::SectionFailed(Section::TagCoverage))
    );
}

#[test]
fn failure_wins_over_later_unknown_and_mismatch() {
    let sections = SnapshotSections {
        authority: SectionOutcome::Failed,
        edge: SectionOutcome::Verified {
            sql_rows: 2,
            reopened_rows: 1,
        },
        ..all_verified()
    };
    assert_eq!(
        decide_publication(&sections),
        PublishDecision::KeepPreviousFile(Refusal::SectionFailed(Section::Authority))
    );
}
