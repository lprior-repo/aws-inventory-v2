#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/snapshot/s12/decision.rs"]
mod decision;

use vstd::prelude::*;

verus! {

use decision::{PublishDecision, Refusal, Section, SectionOutcome, SnapshotSections};

fn reopen_mismatch_keeps_previous_file()
{
    let sections = SnapshotSections {
        inventory_keys: SectionOutcome::Verified { sql_rows: 4, reopened_rows: 3 },
        tag_coverage: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        authority: SectionOutcome::Verified { sql_rows: 2, reopened_rows: 2 },
        scope: SectionOutcome::Verified { sql_rows: 1, reopened_rows: 1 },
        edge: SectionOutcome::Verified { sql_rows: 5, reopened_rows: 5 },
        retirement: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        durability: SectionOutcome::Verified { sql_rows: 1, reopened_rows: 1 },
    };
    let decision = decision::decide_publication(&sections);
    assert(decision is KeepPreviousFile);
}

fn section_failure_keeps_previous_file()
{
    let sections = SnapshotSections {
        inventory_keys: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        tag_coverage: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        authority: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        scope: SectionOutcome::Failed,
        edge: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        retirement: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        durability: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
    };
    let decision = decision::decide_publication(&sections);
    assert(decision is KeepPreviousFile);
}

fn all_equal_publishes_the_file()
{
    let sections = SnapshotSections {
        inventory_keys: SectionOutcome::Verified { sql_rows: 3, reopened_rows: 3 },
        tag_coverage: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        authority: SectionOutcome::Verified { sql_rows: 2, reopened_rows: 2 },
        scope: SectionOutcome::Verified { sql_rows: 1, reopened_rows: 1 },
        edge: SectionOutcome::Verified { sql_rows: 5, reopened_rows: 5 },
        retirement: SectionOutcome::Verified { sql_rows: 0, reopened_rows: 0 },
        durability: SectionOutcome::Verified { sql_rows: 1, reopened_rows: 1 },
    };
    let decision = decision::decide_publication(&sections);
    assert(decision is ReplaceFile);
}

}

