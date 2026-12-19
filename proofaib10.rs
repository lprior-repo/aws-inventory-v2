#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/query/library/decision.rs"]
mod decision;

extern crate self as inventory_core;

pub mod inventory {
    pub struct AccountId {
        name: &'static str,
    }

        impl AccountId {
            pub const fn new(name: &'static str) -> Self {
                Self { name }
            }

            pub fn as_str(&self) -> &str {
                self.name
            }
        }

    pub struct Region {
        name: &'static str,
    }

    impl Region {
        pub const fn new(name: &'static str) -> Self {
            Self { name }
        }

        pub fn as_str(&self) -> &str {
            self.name
        }
    }

    pub struct Kind {
        name: &'static str,
    }

    impl Kind {
        pub const fn new(name: &'static str) -> Self {
            Self { name }
        }

        pub fn as_str(&self) -> &str {
            self.name
        }
    }
}

mod projection {
    use super::decision;
    use super::inventory::{AccountId, Kind, Region};

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Subject {
        Clusters,
    }

    impl Subject {
        pub const fn pack_number(self) -> u8 {
            10
        }

        pub const fn catalog_kind(self) -> &'static str {
            "AWS::EKS::Cluster"
        }
    }

    #[derive(Clone, PartialEq, Eq)]
    pub struct CoverageFailure;

    #[derive(Clone, PartialEq, Eq)]
    pub enum ScopeStatus {
        Complete,
        Unknown(CoverageFailure),
    }

    pub struct ScopeCoverage {
        account: AccountId,
        region: Region,
        kind: Kind,
        status: ScopeStatus,
    }

    impl ScopeCoverage {
        pub const fn new(
            account: &'static str,
            region: &'static str,
            kind: &'static str,
            status: ScopeStatus,
        ) -> Self {
            Self {
                account: AccountId::new(account),
                region: Region::new(region),
                kind: Kind::new(kind),
                status,
            }
        }

        pub const fn account(&self) -> &AccountId {
            &self.account
        }

        pub const fn region(&self) -> &Region {
            &self.region
        }

        pub const fn kind(&self) -> &Kind {
            &self.kind
        }

        pub const fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    pub struct CoverageReport {
        scopes: Vec<ScopeCoverage>,
    }

    impl CoverageReport {
        pub fn new(scopes: Vec<ScopeCoverage>) -> Self {
            Self { scopes }
        }

        pub fn scopes(&self) -> &[ScopeCoverage] {
            &self.scopes
        }

        pub fn is_complete_for(
            &self,
            subject: Subject,
            account: Option<&str>,
            region: Option<&str>,
        ) -> bool {
            decision::coverage_complete_by_scopes(self, subject, account, region)
        }
    }
}

use crate::decision::{coverage_complete, identity_repeat_is_consistent, subject_kind_matches};
use crate::projection::{CoverageFailure, CoverageReport, ScopeCoverage, ScopeStatus, Subject};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub account: &'static str,
    pub region: &'static str,
    pub id: &'static str,
    pub state: &'static str,
    pub state_observed: bool,
    pub detail_reason: &'static str,
}

impl Row {
    pub const fn new(
        account: &'static str,
        region: &'static str,
        id: &'static str,
        state: &'static str,
        state_observed: bool,
        detail_reason: &'static str,
    ) -> Self {
        Self {
            account,
            region,
            id,
            state,
            state_observed,
            detail_reason,
        }
    }
}

pub const ACCOUNT_A: &str = "111111111111";
pub const ACCOUNT_B: &str = "222222222222";
pub const ACCOUNT_UNMATCHED: &str = "333333333333";
pub const REGION_EAST: &str = "us-east-1";
pub const REGION_WEST: &str = "us-west-2";
pub const CLUSTER_KIND: &str = "AWS::EKS::Cluster";
pub const ECS_KIND: &str = "AWS::ECS::Cluster";
pub const DETAIL_TRUNCATED: &str = "truncated";
pub const DETAIL_DECODE_FAILED: &str = "decode_failed";
pub const DETAIL_COMPLETE: &str = "";

const ROW_A1: Row = Row::new(
    ACCOUNT_A,
    REGION_EAST,
    "cluster-a1",
    "ACTIVE",
    true,
    DETAIL_COMPLETE,
);
const ROW_A2: Row = Row::new(
    ACCOUNT_A,
    REGION_EAST,
    "cluster-a2",
    "CREATING",
    true,
    DETAIL_TRUNCATED,
);
const ROW_B1: Row = Row::new(
    ACCOUNT_B,
    REGION_WEST,
    "cluster-b1",
    "ACTIVE",
    true,
    DETAIL_COMPLETE,
);
const ROW_B2: Row = Row::new(
    ACCOUNT_B,
    REGION_WEST,
    "cluster-b2",
    "FAILED",
    true,
    DETAIL_DECODE_FAILED,
);

pub fn fixture_rows() -> Vec<Row> {
    vec![ROW_A1, ROW_A2, ROW_B1, ROW_B2]
}

pub fn repeated_fixture_rows() -> Vec<Row> {
    vec![ROW_A1, ROW_A2, ROW_B1, ROW_B2, ROW_A1]
}

pub fn complete_report() -> CoverageReport {
    CoverageReport::new(vec![
        ScopeCoverage::new(ACCOUNT_A, REGION_EAST, CLUSTER_KIND, ScopeStatus::Complete),
        ScopeCoverage::new(ACCOUNT_B, REGION_WEST, CLUSTER_KIND, ScopeStatus::Complete),
    ])
}

pub fn damaged_report() -> CoverageReport {
    CoverageReport::new(vec![
        ScopeCoverage::new(
            ACCOUNT_A,
            REGION_EAST,
            CLUSTER_KIND,
            ScopeStatus::Unknown(CoverageFailure),
        ),
        ScopeCoverage::new(ACCOUNT_B, REGION_WEST, CLUSTER_KIND, ScopeStatus::Complete),
    ])
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
spec fn row_eq(a: Row, b: Row) -> bool {
    a.account@ == b.account@
        && a.region@ == b.region@
        && a.id@ == b.id@
        && a.state_observed == b.state_observed
        && a.state@ == b.state@
        && a.detail_reason@ == b.detail_reason@
}

pub fn count_account(rows: &Vec<Row>, account: &str) -> (result: u64)
    ensures result == prefix_account_count(rows@, account@, rows@.len() as nat) as u64,
{
    let mut count = 0u64;
    let mut index = 0usize;
    loop
        invariant index <= rows.len() && count == prefix_account_count(rows@, account@, index as nat) as u64
        decreases rows.len() - index
    {
        if index < rows.len() {
            if rows[index].account@ == account {
                count = count + 1;
            }
            index = index + 1;
        }
    }
    count
}

pub fn count_region(rows: &Vec<Row>, region: &str) -> (result: u64)
    ensures result == prefix_region_count(rows@, region@, rows@.len() as nat) as u64,
{
    let mut count = 0u64;
    let mut index = 0usize;
    loop
        invariant index <= rows.len() && count == prefix_region_count(rows@, region@, index as nat) as u64
        decreases rows.len() - index
    {
        if index < rows.len() {
            if rows[index].region@ == region {
                count = count + 1;
            }
            index = index + 1;
        }
    }
    count
}

pub fn count_state(rows: &Vec<Row>, account: &str, region: &str, state: &str) -> (result: u64)
    ensures result == prefix_state_count(rows@, account@, region@, state@, rows@.len() as nat) as u64,
{
    let mut count = 0u64;
    let mut index = 0usize;
    loop
        invariant index <= rows.len() && count == prefix_state_count(rows@, account@, region@, state@, index as nat) as u64
        decreases rows.len() - index
    {
        if index < rows.len() {
            let row = rows[index];
            if row.account@ == account && row.region@ == region && row.state_observed && row.state@ == state
            {
                count = count + 1;
            }
            index = index + 1;
        }
    }
    count
}

pub fn count_missing_details(rows: &Vec<Row>, account: &str) -> (result: u64)
    ensures result == prefix_missing_count(rows@, account@, rows@.len() as nat) as u64,
{
    let mut count = 0u64;
    let mut index = 0usize;
    loop
        invariant index <= rows.len() && count == prefix_missing_count(rows@, account@, index as nat) as u64
        decreases rows.len() - index
    {
        if index < rows.len() {
            if rows[index].account@ == account && rows[index].detail_reason != DETAIL_COMPLETE {
                count = count + 1;
            }
            index = index + 1;
        }
    }
    count
}



spec fn prefix_account_count(rows: Seq<Row>, account: Seq<char>, up_to: nat) -> nat
    decreases up_to,
{
    if up_to == 0 {
        0
    } else if rows.index(up_to - 1).account@ == account {
        prefix_account_count(rows, account, (up_to - 1) as nat) + 1
    } else {
        prefix_account_count(rows, account, (up_to - 1) as nat)
    }
}

spec fn prefix_region_count(rows: Seq<Row>, region: Seq<char>, up_to: nat) -> nat
    decreases up_to,
{
    if up_to == 0 {
        0
    } else if rows.index(up_to - 1).region@ == region {
        prefix_region_count(rows, region, (up_to - 1) as nat) + 1
    } else {
        prefix_region_count(rows, region, (up_to - 1) as nat)
    }
}

spec fn prefix_state_count(rows: Seq<Row>, account: Seq<char>, region: Seq<char>, state: Seq<char>, up_to: nat) -> nat
    decreases up_to,
{
    if up_to == 0 {
        0
    } else if rows.index(up_to - 1).account@ == account
        && rows.index(up_to - 1).region@ == region
        && rows.index(up_to - 1).state_observed
        && rows.index(up_to - 1).state@ == state
    {
        prefix_state_count(rows, account, region, state, (up_to - 1) as nat) + 1
    } else {
        prefix_state_count(rows, account, region, state, (up_to - 1) as nat)
    }
}

spec fn prefix_missing_count(rows: Seq<Row>, account: Seq<char>, up_to: nat) -> nat
    decreases up_to,
{
    if up_to == 0 {
        0
    } else if rows.index(up_to - 1).account@ == account
        && !rows.index(up_to - 1).detail_reason@ == DETAIL_COMPLETE@
    {
        prefix_missing_count(rows, account, (up_to - 1) as nat) + 1
    } else {
        prefix_missing_count(rows, account, (up_to - 1) as nat)
    }
}

spec fn identity_seen_before(rows: Seq<Row>, account: Seq<char>, region: Seq<char>, id: Seq<char>, up_to: nat) -> bool
    decreases up_to,
{
    up_to > 0
        && ((rows.index(up_to - 1).account@ == account
            && rows.index(up_to - 1).region@ == region
            && rows.index(up_to - 1).id@ == id)
            || identity_seen_before(rows, account, region, id, (up_to - 1) as nat))
}

spec fn unique_account_prefix(rows: Seq<Row>, account: Seq<char>, up_to: nat) -> nat
    decreases up_to,
{
    if up_to == 0 {
        0
    } else {
        let row = rows.index(up_to - 1);
        if row.account@ == account
            && !identity_seen_before(rows, account, row.region@, row.id@, (up_to - 1) as nat)
        {
            unique_account_prefix(rows, account, (up_to - 1) as nat) + 1
        } else {
            unique_account_prefix(rows, account, (up_to - 1) as nat)
        }
    }
}

proof fn cluster_pack_ids_are_distinct_and_pack_bound() {
    let pack = Subject::Clusters.pack_number();
    assert(pack == 10);
    assert(pack * 10 + 1 == 101);
    assert(pack * 10 + 2 == 102);
    assert(pack * 10 + 3 == 103);
    assert(pack * 10 + 4 == 104);
    assert(pack * 10 + 5 == 105);
    assert(101 != 102 && 102 != 103 && 103 != 104 && 104 != 105);
    assert(Subject::Clusters.catalog_kind()@ == CLUSTER_KIND@);
    assert(subject_kind_matches(Subject::Clusters, &crate::inventory::Kind::new(CLUSTER_KIND)));
    assert(!subject_kind_matches(Subject::Clusters, &crate::inventory::Kind::new(ECS_KIND)));
}

proof fn complete_fixture_admits_every_question_per_account() {
    let report = complete_report();
    assert(coverage_complete(&report, Subject::Clusters, None, None));
    assert(coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_A), None));
    assert(coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_B), None));
    assert(coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_A), Some(REGION_EAST)));
    assert(coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_B), Some(REGION_WEST)));
    assert(!coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_UNMATCHED), None));
    assert(!coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_A), Some(REGION_WEST)));
    assert(!coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_B), Some(REGION_EAST)));
}

proof fn removed_coverage_rejects_without_zero_or_cross_account() {
    let report = damaged_report();
    assert(!coverage_complete(&report, Subject::Clusters, None, None));
    assert(!coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_A), None));
    assert(!coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_A), Some(REGION_EAST)));
    assert(coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_B), None));
    assert(coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_B), Some(REGION_WEST)));
    assert(!coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_A), Some(REGION_WEST)));
    assert(!coverage_complete(&report, Subject::Clusters, Some(ACCOUNT_B), Some(REGION_EAST)));
    assert(!subject_kind_matches(Subject::Clusters, &crate::inventory::Kind::new(ECS_KIND)));
    assert(identity_repeat_is_consistent(true, true));
    assert(!identity_repeat_is_consistent(true, false));
    assert(identity_repeat_is_consistent(false, false));
}

proof fn fixture_rows_are_exact() {
    let rows = fixture_rows();
    assert(rows@.len() == 4);
    assert(row_eq(rows@.index(0), ROW_A1));
    assert(row_eq(rows@.index(1), ROW_A2));
    assert(row_eq(rows@.index(2), ROW_B1));
    assert(row_eq(rows@.index(3), ROW_B2));
    assert(rows@.index(1).id@ != rows@.index(0).id@);
    assert(rows@.index(3).id@ != rows@.index(2).id@);
}

proof fn per_question_answers_match_literal_expectations() {
    let rows = fixture_rows();
    assert(count_account(&rows, ACCOUNT_A) == 2);
    assert(count_account(&rows, ACCOUNT_B) == 2);
    assert(count_account(&rows, ACCOUNT_UNMATCHED) == 0);
    assert(count_region(&rows, REGION_EAST) == 2);
    assert(count_region(&rows, REGION_WEST) == 2);
    assert(count_state(&rows, ACCOUNT_A, REGION_EAST, "ACTIVE") == 1);
    assert(count_state(&rows, ACCOUNT_A, REGION_EAST, "CREATING") == 1);
    assert(count_state(&rows, ACCOUNT_B, REGION_WEST, "ACTIVE") == 1);
    assert(count_state(&rows, ACCOUNT_B, REGION_WEST, "FAILED") == 1);
    assert(count_state(&rows, ACCOUNT_A, REGION_WEST, "ACTIVE") == 0);
    assert(count_state(&rows, ACCOUNT_B, REGION_EAST, "FAILED") == 0);
    assert(count_missing_details(&rows, ACCOUNT_A) == 1);
    assert(count_missing_details(&rows, ACCOUNT_B) == 1);
    assert(count_missing_details(&rows, ACCOUNT_UNMATCHED) == 0);
    assert(rows@.index(1).detail_reason@ == DETAIL_TRUNCATED@);
    assert(rows@.index(3).detail_reason@ == DETAIL_DECODE_FAILED@);
    assert(rows@.index(0).detail_reason@ == DETAIL_COMPLETE@ && rows@.index(2).detail_reason@ == DETAIL_COMPLETE@);
}

proof fn repeated_identity_deduplicates_without_aggregate_drift() {
    let original = fixture_rows();
    let repeated = repeated_fixture_rows();
    assert(repeated@.len() == 5);
    assert(row_eq(repeated@.index(4), repeated@.index(0)));
    assert(count_account(&repeated, ACCOUNT_A) == 3);
    assert(unique_account_prefix(repeated@, ACCOUNT_A@, 5) == 2);
    assert(unique_account_prefix(original@, ACCOUNT_A@, 4) == 2);
    assert(unique_account_prefix(repeated@, ACCOUNT_A@, 5) == unique_account_prefix(original@, ACCOUNT_A@, 4));
    assert(!identity_seen_before(original@, ACCOUNT_A@, REGION_EAST@, "cluster-a1"@, 1));
    assert(identity_seen_before(repeated@, ACCOUNT_A@, REGION_EAST@, "cluster-a1"@, 5));
    assert(identity_repeat_is_consistent(true, true));
    assert(!identity_repeat_is_consistent(true, false));
}

}

fn main() {}